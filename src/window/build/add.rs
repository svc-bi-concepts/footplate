//! Insert one station. Only the final flow write can send beads into it.
use super::*;
use crate::api::{Group, Route};

pub(super) const NEW: &str = "New group…";

pub(crate) struct BuildPlus {
    pub(super) depot: String,
    pub(super) flow: String,
    pub(super) flow_type: String,
    pub(super) after: String,
    before: String,
    pub(crate) field: Entity<InputState>,
    pub(super) group: Entity<InputState>,
    worker: String,
    worker_list: Picker,
    people: bool,
    members: Vec<String>,
    like: String,
    templates: Picker,
}

fn worker_choice(g: &Group) -> Option<Choice> {
    let name = &g.name;
    let words = match g.runner.as_str() {
        "herdr" => format!("{name} (AI)"),
        "manual" => format!(
            "{name}: {} (person)",
            if g.members.is_empty() {
                "anyone".into()
            } else {
                g.members.join(", ")
            }
        ),
        "exec" => format!("{name} (script)"),
        _ => return None,
    };
    Some(Choice::new(name.clone(), words, format!("worker {name}")))
}

fn worker_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(p) = &mut this.build_plus {
                p.worker = value;
                cx.notify();
            }
        },
        w,
        cx,
    )
}
fn template_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(p) = &mut this.build_plus {
                p.like = value;
                cx.notify();
            }
        },
        w,
        cx,
    )
}

pub(super) fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(String::new());
    }
    if !name.as_bytes()[0].is_ascii_alphanumeric()
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("A name has letters, digits and dashes only.".into());
    }
    Ok(())
}

/// `group add`'s flags for a new AI group like the herdr group `like`:
/// its kind, model and prompt, one session at a time. Refused where the
/// group has arguments, which `group add` takes on the command line alone
/// and which can hold tokens, and which dropping can change permissions.
pub(super) fn ai_group_options(groups: &[Group], like: &str) -> Result<Vec<String>, String> {
    let template = groups
        .iter()
        .find(|g| g.runner == "herdr" && g.name == like)
        .ok_or("Choose an AI group.")?;
    let args = &template.config.args;
    if !args.is_null() && args.as_str() != Some("") && !args.as_array().is_some_and(Vec::is_empty) {
        return Err("Build can’t safely copy this group’s arguments. Choose another group.".into());
    }
    let c = &template.config;
    let mut options = vec![
        "--runner".into(),
        "herdr".into(),
        "--limit".into(),
        "1".into(),
    ];
    for (key, value) in [
        ("kind", &c.kind),
        ("model", &c.model),
        ("prompt", &c.prompt),
    ] {
        if !value.is_empty() {
            options.extend(["--set".into(), format!("{key}={value}")]);
        }
    }
    Ok(options)
}

/// `group add`'s flags for a new people group of `members`, each a user of
/// the yard.
pub(super) fn people_group_options(
    members: &[String],
    users: &[String],
) -> Result<Vec<String>, String> {
    if members.is_empty() || members.iter().any(|n| !users.contains(n)) {
        return Err("Pick at least one person.".into());
    }
    Ok(vec![
        "--runner".into(),
        "manual".into(),
        "--members".into(),
        members.join(","),
    ])
}

struct Addition {
    edit: model::FlowRestore,
    options: Option<Vec<String>>,
    depots: Vec<String>,
}

impl Addition {
    fn apply(mut self, yardr: &crate::setup::Yardr) -> Result<model::Notice, String> {
        let added = self.edit.added.as_mut().unwrap();
        // Single operator on this Mac: a concurrent group add between
        // the name check and this write could replace that other group.
        if let Some(options) = &self.options {
            yardr.add_group(&added.group, options)?;
        }
        let mut write = || -> Result<(), String> {
            for depot in &self.depots {
                added
                    .route_ids
                    .push(yardr.add_route(&self.edit.stage, depot, &added.group)?);
            }
            yardr.set_flow(&self.edit.flow, &self.edit.after)
        };
        if let Err(why) = write() {
            let made = &self.depots[..added.route_ids.len()];
            let group = &added.group;
            let routes = if made.len() == 1 { "route" } else { "routes" };
            let names = model::build_names(&made.iter().map(String::as_str).collect::<Vec<_>>());
            let stays = match (self.options.is_some(), made.len()) {
                (false, 0) => return Err(why),
                (true, 0) => format!("The group {group} was made and stays."),
                (true, _) => {
                    format!("The group {group} and its {routes} in {names} were made and stay.")
                }
                (false, 1) => format!("The route in {names} was made and stays."),
                (false, _) => format!("The routes in {names} were made and stay."),
            };
            return Err(format!("{}. {stays}", why.trim_end_matches('.')));
        }
        Ok(self.edit.applied())
    }
}

impl BuildPlus {
    fn routes<'a>(
        &'a self,
        m: &'a Model,
        name: &'a str,
        depot: &'a str,
        kind: &'a str,
    ) -> impl Iterator<Item = &'a Route> {
        m.routes().unwrap_or_default().iter().filter(move |r| {
            r.stage == name
                && (r.is_default() || r.depot.as_deref() == Some(depot))
                && r.bead_type
                    .as_deref()
                    .is_none_or(|t| t.is_empty() || t == kind)
        })
    }

    fn chosen(&self, m: &Model, cx: &App) -> String {
        if self.worker == NEW {
            self.group.read(cx).value().to_string()
        } else if self.worker.is_empty() {
            self.routes(
                m,
                &self.field.read(cx).value(),
                &self.depot,
                &self.flow_type,
            )
            .min_by_key(|r| r.is_default())
            .map(|r| r.group.clone())
            .unwrap_or_default()
        } else {
            self.worker.clone()
        }
    }

    fn title(&self) -> String {
        format!("New station between {} and {}", self.after, self.before)
    }

    fn result_line(&self, m: &Model, cx: &App) -> String {
        let name = self.field.read(cx).value();
        let group = self.chosen(m, cx);
        let mut says = format!(
            "Beads that finish {} will go to {}, then to {}.",
            self.after,
            if name.is_empty() { "…" } else { &name },
            self.before
        );
        if !group.is_empty() {
            says.push_str(&format!(" {group} works it."));
        }
        says
    }

    pub(super) fn list_open(&self, cx: &App) -> bool {
        self.worker_list.is_open(cx) || self.templates.is_open(cx)
    }

    fn validate(&self, m: &Model, flow: &LineFlow, cx: &App) -> Result<Vec<String>, String> {
        let name = self.field.read(cx).value().to_string();
        check_name(&name)?;
        if flow.stages.iter().any(|s| s.stage == name) {
            return Err(format!("There is already a station called {name}."));
        }
        if let Some(why) = m.groups_notice().or_else(|| m.routes_notice()) {
            return Err(why.into());
        }
        if m.groups_unserved() || m.routes_unserved() {
            return Err("This yard cannot list groups and routes.".into());
        }
        let groups = m.groups().ok_or("Waiting for groups.")?;
        m.routes().ok_or("Waiting for routes.")?;
        let group = self.chosen(m, cx);
        let new = self.worker == NEW;
        if new {
            check_name(&group)?;
            if groups.iter().any(|g| g.name == group) {
                return Err(format!("There is already a group called {group}."));
            }
        } else if !groups
            .iter()
            .any(|g| g.name == group && worker_choice(g).is_some())
        {
            return Err("Choose who works it.".into());
        }
        // One store flow may serve several bead types in the same depot.
        // Check every binding before creating even the first group or route.
        let ai = groups
            .iter()
            .any(|g| g.name == group && g.runner == "herdr");
        let mut missing = Vec::new();
        let mut current = false;
        for depot in m.depots() {
            let mut needs_route = false;
            for binding in depot
                .flows
                .iter()
                .filter(|f| f.source == "store" && f.name == self.flow)
            {
                current |= depot.name == self.depot && binding.flow_type == self.flow_type;
                let mut covered = false;
                for r in self.routes(m, &name, &depot.name, &binding.flow_type) {
                    if r.group != group {
                        return Err(format!("{name} is already worked by {}.", r.group));
                    }
                    covered |= (!r.is_default() || ai)
                        && r.label.is_none()
                        && r.and_labels.is_empty()
                        && r.bead_priority.is_none()
                        && r.originator.as_deref().is_none_or(|o| o == "any");
                }
                needs_route |= !covered;
            }
            if needs_route {
                missing.push(depot.name.clone());
            }
        }
        if new {
            match self.people {
                true => people_group_options(&self.members, m.user_names())?,
                false => ai_group_options(groups, &self.like)?,
            };
        }
        if !current
            || !flow.stages.windows(2).any(|pair| {
                pair[0].stage == self.after
                    && pair[1].stage == self.before
                    && pair[0].next.contains(&self.before)
            })
        {
            return Err("The flow changed. Open it again.".into());
        }
        Ok(missing)
    }

    // Clone the stages and serialize both versions only on Add.
    fn prepare(&self, m: &Model, flow: &LineFlow, cx: &App) -> Result<Addition, String> {
        let depots = self.validate(m, flow, cx)?;
        let group = self.chosen(m, cx);
        let name = self.field.read(cx).value().to_string();
        let new = self.worker == NEW;
        let options = match (new, self.people) {
            (false, _) => None,
            (true, true) => Some(people_group_options(&self.members, m.user_names())?),
            (true, false) => Some(ai_group_options(
                m.groups().unwrap_or_default(),
                &self.like,
            )?),
        };
        let stages = model::insert_stage(&flow.stages, &self.after, &name, Some(&self.before))
            .ok_or("The flow changed. Open it again.")?;
        let mut message = format!("{name} added between {} and {}", self.after, self.before);
        if new {
            message.push_str(&format!(", worked by {group}"));
        }
        message.push('.');
        Ok(Addition {
            options,
            depots,
            edit: model::FlowRestore {
                depot: self.depot.clone(),
                flow: self.flow.clone(),
                stage: name,
                text: model::line_flow_json(&flow.stages),
                after: model::line_flow_json(&stages),
                added: Some(model::AddedStation {
                    group,
                    route_ids: Vec::new(),
                    message,
                }),
                renamed: None,
                retyped: None,
            },
        })
    }
}

impl Footplate {
    pub(super) fn sync_add(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(p), Some(m)) = (&mut self.build_plus, &self.model) else {
            return;
        };
        let groups = m.groups().unwrap_or_default();
        let mut choices: Vec<_> = groups.iter().filter_map(worker_choice).collect();
        choices.push(Choice::new(NEW, NEW, "worker new"));
        let chosen = if p.worker == NEW {
            NEW.into()
        } else {
            p.chosen(m, cx)
        };
        p.worker_list.sync(choices, &chosen, worker_picker, w, cx);
        let ai = groups
            .iter()
            .filter(|g| g.runner == "herdr")
            .map(|g| {
                let detail = format!("{} {}", g.config.kind, g.config.model);
                Choice::new(
                    g.name.clone(),
                    format!("{} ({})", g.name, detail.trim()),
                    format!("works like {}", g.name),
                )
            })
            .collect();
        p.templates.sync(ai, &p.like, template_picker, w, cx);
    }

    pub(super) fn build_press_plus(
        &mut self,
        (depot, flow, ty): (&str, &str, &str),
        after: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self
            .build_plus
            .as_ref()
            .filter(|p| p.depot == depot && p.flow == flow && p.flow_type == ty && p.after == after)
        {
            window.focus(&open.field.focus_handle(cx), cx);
            return;
        }
        let Some(m) = &self.model else { return };
        let Some(before) = m
            .line_read_for(depot)
            .and_then(|l| {
                l.flows
                    .iter()
                    .find(|f| f.name == flow && f.flow_type == ty && f.source == "store")
            })
            .and_then(|f| {
                f.stages
                    .windows(2)
                    .find(|s| s[0].stage == after && s[0].next.contains(&s[1].stage))
            })
            .map(|s| s[1].stage.clone())
        else {
            return;
        };
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. approve"));
        let group = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. approvers"));
        for input in [&field, &group] {
            cx.subscribe_in(
                input,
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
        }
        window.focus(&field.focus_handle(cx), cx);
        self.build_pick = None;
        self.build_cmd = None;
        self.build_delete = None;
        self.build_plus = Some(BuildPlus {
            depot: depot.into(),
            flow: flow.into(),
            flow_type: ty.into(),
            after: after.into(),
            before,
            field,
            group,
            worker: String::new(),
            worker_list: worker_picker(false, window, cx),
            people: false,
            members: vec![],
            like: String::new(),
            templates: template_picker(false, window, cx),
        });
        self.change(cx, |m| m.ask_ready());
    }

    pub(super) fn build_pick_ready(
        &mut self,
        row: ReadyStage,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(p) = &mut self.build_plus {
            p.field.update(cx, |f, cx| f.set_value(row.stage, w, cx));
            p.worker = row
                .group
                .filter(|g| {
                    self.model
                        .as_ref()
                        .and_then(Model::groups)
                        .unwrap_or_default()
                        .iter()
                        .any(|x| x.name == g.name)
                })
                .map(|g| g.name)
                .unwrap_or_default();
            cx.notify();
        }
    }

    pub(super) fn build_add_plus(&mut self, cx: &mut Context<Self>) {
        let (Some(p), Some(m), Some(mut cli)) =
            (&self.build_plus, &self.model, self.switch_yardr())
        else {
            return;
        };
        if self.line_filing || self.reconnecting() || !m.is_operator() || self.client.is_none() {
            return;
        }
        let Some(flow) = m.line_read_for(&p.depot).and_then(|l| {
            l.flows
                .iter()
                .find(|f| f.name == p.flow && f.flow_type == p.flow_type && f.source == "store")
        }) else {
            return;
        };
        let Ok(add) = p.prepare(m, flow, cx) else {
            return;
        };
        let depot = p.depot.clone();
        cli.actor = Some(m.me().into());
        self.line_filing = true;
        self.build_plus = None;
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, w, cx| w.focus(&focus, cx));
        });
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |_, _| add.apply(&cli),
            move |this, result, cx| {
                if this.session == session {
                    this.line_filing = false;
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                this.change_in(session, cx, |m| {
                    m.notice = result.unwrap_or_else(|why| {
                        model::Notice::fault(format!("Not added: {}.", why.trim_end_matches('.')))
                    });
                    let mut effects = m.reread_line(&depot);
                    effects.extend(m.reread_groups());
                    effects
                });
            },
        );
        cx.notify();
    }

    pub(super) fn build_naming(
        &self,
        depot: &str,
        flow: &LineFlow,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let p = self
            .build_plus
            .as_ref()
            .filter(|p| p.depot == depot && p.flow == flow.name && p.flow_type == flow.flow_type)?;
        let m = self.model.as_ref()?;
        let says = p.result_line(m, cx);
        let label = |text: &'static str| {
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(text)
        };
        let column = |title| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(label(title))
        };
        let mut block = div()
            .debug_selector(|| "build naming".into())
            .mx(px(build_margin(pane)))
            .mt_2()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::MEDIUM).child(p.title()))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        column("Name")
                            .debug_selector(|| "build naming field".into())
                            .child(kit_input(&p.field)),
                    )
                    .child(
                        column("Who works it")
                            .child(kit_select(&p.worker_list).placeholder("Choose a group")),
                    ),
            );
        if p.worker == NEW {
            let mut types = div().flex().gap_2();
            for (people, title) in [(false, "AI"), (true, "People")] {
                types = types.child(
                    choice_chip(
                        format!("build type {title}"),
                        title.into(),
                        p.people == people,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(p) = &mut this.build_plus {
                            p.people = people;
                            cx.notify();
                        }
                    })),
                );
            }
            block = block.child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        column("Group name")
                            .debug_selector(|| "build group name".into())
                            .child(kit_input(&p.group)),
                    )
                    .child(column("Type").child(types)),
            );
            if p.people {
                let mut who = div().flex().flex_wrap().gap_2();
                for user in m.user_names() {
                    let u = user.clone();
                    who = who.child(
                        choice_chip(
                            format!("build member {user}"),
                            user.clone(),
                            p.members.contains(user),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(p) = &mut this.build_plus {
                                if p.members.contains(&u) {
                                    p.members.retain(|a| a != &u)
                                } else {
                                    p.members.push(u.clone())
                                }
                                cx.notify();
                            }
                        })),
                    );
                }
                block = block.child(label("Who")).child(who);
            } else {
                block = block
                    .child(label("Works like"))
                    .child(kit_select(&p.templates).placeholder("Choose an AI group"));
            }
        }
        let result = p.validate(m, flow, cx);
        let add = (result.is_ok() && !self.line_filing && !self.reconnecting())
            .then(|| cx.listener(|this, _, _, cx| this.build_add_plus(cx)));
        if let Err(why) = result
            && !why.is_empty()
        {
            block = block.child(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.warn)
                    .child(why),
            );
        }
        Some(
            block
                .child(self.build_naming_foot(says, add, palette, cx))
                .children(self.build_ready_list(palette, cx)),
        )
    }
}
#[cfg(debug_assertions)]
impl Footplate {
    pub(crate) fn shot_build_plus(&mut self, shot: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.build_press_plus(("yardr", "default", ""), "review", w, cx);
        if let Some(p) = &mut self.build_plus {
            p.field.update(cx, |f, cx| f.set_value("approve", w, cx));
            if shot == "build-add-new-group" {
                p.worker = NEW.into();
                p.group.update(cx, |f, cx| f.set_value("approvers", w, cx));
                p.people = true;
                p.members.push("jo".into());
            } else {
                p.worker = "approvers".into();
            }
        }
    }
}

#[cfg(all(test, unix))]
impl Footplate {
    pub(crate) fn check_add_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let m = self.model.as_ref().unwrap();
        let flow = &m.line_read_for("yardr").unwrap().flows[0];
        let p = self.build_plus.as_mut().unwrap();
        let error = |p: &BuildPlus, cx: &App| p.prepare(m, flow, cx).err().unwrap();
        for (name, why) in [
            ("bad name", "A name has letters, digits and dashes only."),
            ("review", "There is already a station called review."),
        ] {
            p.field.update(cx, |f, cx| f.set_value(name, w, cx));
            assert_eq!(error(p, cx), why);
        }
        p.field.update(cx, |f, cx| f.set_value("approve", w, cx));
        assert_eq!(p.chosen(m, cx), "people");
        assert_eq!(p.title(), "New station between review and approved");
        assert_eq!(
            p.result_line(m, cx),
            "Beads that finish review will go to approve, then to approved. people works it."
        );
        let groups = m.groups().unwrap();
        assert_eq!(
            worker_choice(&groups[0]).unwrap().words.as_str(),
            "checkers (AI)"
        );
        assert_eq!(
            worker_choice(&groups[1]).unwrap().words.as_str(),
            "people: jo (person)"
        );
        assert_eq!(
            worker_choice(&groups[2]).unwrap().words.as_str(),
            "checks (script)"
        );
        assert_eq!(p.prepare(m, flow, cx).unwrap().depots, ["yardr"]);
        p.field.update(cx, |f, cx| f.set_value("run", w, cx));
        assert_eq!(p.prepare(m, flow, cx).unwrap().depots, ["yardr", "tools"]);
        p.field.update(cx, |f, cx| f.set_value("inspect", w, cx));
        assert!(p.prepare(m, flow, cx).unwrap().depots.is_empty());
        p.field.update(cx, |f, cx| f.set_value("approve", w, cx));
        p.worker = "checkers".into();
        assert_eq!(error(p, cx), "approve is already worked by people.");
        p.field.update(cx, |f, cx| f.set_value("taken", w, cx));
        assert_eq!(error(p, cx), "taken is already worked by people.");
        p.worker = NEW.into();
        p.people = true;
        p.field.update(cx, |f, cx| f.set_value("lint", w, cx));
        p.group.update(cx, |f, cx| f.set_value("people", w, cx));
        assert_eq!(error(p, cx), "There is already a group called people.");
        p.group.update(cx, |f, cx| f.set_value("team", w, cx));
        assert_eq!(error(p, cx), "Pick at least one person.");
        p.members.push("jo".into());
        assert_eq!(
            p.prepare(m, flow, cx).unwrap().edit.applied().text,
            "lint added between review and approved, worked by team."
        );
        assert_eq!(
            p.prepare(m, flow, cx).unwrap().options.unwrap(),
            ["--runner", "manual", "--members", "jo"]
        );
        p.people = false;
        p.like = "checkers".into();
        assert_eq!(
            p.prepare(m, flow, cx).unwrap().options.unwrap(),
            [
                "--runner",
                "herdr",
                "--limit",
                "1",
                "--set",
                "kind=codex",
                "--set",
                "model=gpt",
                "--set",
                "prompt=role.md"
            ]
        );

        use crate::setup::standin;
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let program = standin::make(dir.path());
        let cli = crate::setup::Yardr {
            program: program.clone(),
            home: None,
            actor: Some("jo".into()),
            path: "/usr/bin:/bin".into(),
        };
        let run = |p: &BuildPlus| p.prepare(m, flow, cx).and_then(|add| add.apply(&cli));
        for template in ["with-flags", "with-string"] {
            p.like = template.into();
            assert_eq!(
                run(p).unwrap_err(),
                "Build can’t safely copy this group’s arguments. Choose another group."
            );
            assert!(standin::calls(&program).is_empty());
        }
        p.like = "checkers".into();
        standin::answers(&program, "group-add", 1, &json!({"error":"group refused"}));
        assert_eq!(run(p).unwrap_err(), "group refused");

        assert_eq!(
            standin::calls(&program),
            [
                r#"[group] [add] [--runner] [herdr] [--limit] [1] [--set] [kind=codex] [--set] [model=gpt] [--set] [prompt=role.md] [--json] [--actor=jo] [--] [team]"#
            ]
        );
        p.people = true;
        standin::answers(&program, "group-add", 0, &json!({}));
        standin::answers(&program, "route-add", 1, &json!({"error":"route refused"}));
        assert_eq!(
            run(p).unwrap_err(),
            "route refused. The group team was made and stays."
        );
        let calls = standin::calls(&program);
        assert_eq!(calls.len(), 3);
        assert_eq!(
            calls[1],
            "[group] [add] [--runner] [manual] [--members] [jo] [--json] [--actor=jo] [--] [team]"
        );
        let route = |depot: &str| {
            format!(
                "[route] [add] [--stage] [lint] [--depot] [{depot}] [--group] [team] [--note] [added in Build] [--json] [--actor=jo]"
            )
        };
        assert_eq!(calls[2], route("yardr"));
        standin::answers(&program, "route-add", 0, &json!({"id":"first"}));
        standin::answers(
            &program,
            "route-add.3",
            1,
            &json!({"error":"tools refused"}),
        );
        assert_eq!(
            run(p).unwrap_err(),
            "tools refused. The group team and its route in yardr were made and stay."
        );
        let calls = standin::calls(&program);
        assert_eq!(calls.len(), 6);
        assert_eq!(calls[4..], [route("yardr"), route("tools")]);
        standin::answers(&program, "flow-set", 1, &json!({"error":"flow refused"}));
        assert_eq!(
            run(p).unwrap_err(),
            "flow refused. The group team and its routes in yardr and tools were made and stay."
        );
        let calls = standin::calls(&program);
        assert_eq!(calls.len(), 10);
        assert!(calls[9].starts_with("[flow] [set]"));
        standin::answers(&program, "flow-set", 0, &json!({}));
        standin::answers(&program, "route-add.7", 0, &json!({"id":"second"}));
        let restore = run(p).unwrap().restore_flow.unwrap();
        assert_eq!(restore.added.unwrap().route_ids, ["first", "second"]);
        cx.notify();
    }
}
