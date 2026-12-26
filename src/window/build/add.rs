//! Insert one stage. Only the final flow write can send beads into it.
use super::*;
use crate::api::{Client, Group, Providers, Route};
use crate::window::agents::harness_words;
use crate::window::new_agents::NewAgents;
use gpui::DismissEvent;
use gpui_kit::component::checkbox::Checkbox;

pub(super) const NEW: &str = "New Group…";

const FLOW_CHANGED: &str = "The flow changed. Open it again.";

pub(crate) struct BuildPlus {
    pub(super) depot: String,
    pub(super) flow: String,
    pub(super) flow_type: String,
    pub(super) after: String,
    before: String,
    pub(crate) field: Entity<InputState>,
    pub(crate) fields: WorkerFields,
}

pub(crate) struct WorkerFields {
    pub(crate) group: Entity<InputState>,
    /// The name a new group was offered, which its field follows until
    /// another is typed: it goes by the stage and by who works it.
    suggested: String,
    /// New Group… was chosen: the name has the keys at the next frame, all of
    /// it picked, so that a letter puts another in its place.
    to_name: bool,
    pub(crate) worker: String,
    pub(super) worker_list: Picker,
    people: bool,
    members: Vec<String>,
    /// How a new group of agents runs.
    agents: NewAgents,
    /// The runner the Type row asked for: the list holds that kind's groups
    /// alone, and New group… makes one of it. `None` lists every kind.
    pub(crate) kind: Option<&'static str>,
    /// A new command group's command.
    pub(crate) cmd: Entity<InputState>,
    /// What stands in the form is with the yard: its fields and its button
    /// are off until the answer.
    pub(crate) sending: bool,
    /// What was said of it as it was refused, until something in the form
    /// changes.
    pub(crate) said: Option<String>,
}

/// The form a write of a station was made from: it stays up until the answer
/// is there, and after one that refused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StationForm {
    Add,
    Worker,
    /// An undo, which has none.
    None,
}

/// A write of a station that did not go: what was said of it, and the group
/// that was made before the refusal and stays, which the form then has as
/// who works the stage. `half` where some of it was written and could not be
/// put back: the line reads otherwise from then on, so the form may not stand
/// to say it. `lost` where the yard gave no answer, and may have written it.
#[derive(Clone, Debug)]
pub(super) struct Refused {
    pub(super) why: String,
    pub(super) made: Option<String>,
    pub(super) half: bool,
    pub(super) lost: bool,
}

impl From<String> for Refused {
    fn from(why: String) -> Self {
        Self {
            why,
            made: None,
            half: false,
            lost: false,
        }
    }
}

impl From<&str> for Refused {
    fn from(why: &str) -> Self {
        why.to_string().into()
    }
}

/// `group add`'s flags for a new command group running `cmd`.
pub(super) fn command_group_options(cmd: &str) -> Result<Vec<String>, String> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return Err("Say which command works it.".into());
    }
    Ok(vec![
        "--runner".into(),
        "exec".into(),
        "--set".into(),
        crate::setup::command_setting(cmd),
    ])
}

/// What a group that works a stage runs in: agents, people and commands, in
/// the order they are listed.
const RUNNERS: [&str; 3] = ["herdr", "manual", "exec"];

/// A group in the list of who can work a stage: its name, and beside it what
/// it is told from the others by, which it is found by too: what its agents
/// run on, who its people are, or that it is a command.
fn worker_choice(g: &Group, providers: Option<&Providers>) -> Option<Choice> {
    let note = match g.runner.as_str() {
        "herdr" if g.limit == 0 => "Paused".to_string(),
        "herdr" if !g.config.model.is_empty() => g.config.model.clone(),
        // A yard that names no harness for them has only that they are agents.
        "herdr" => match harness_words(g, providers) {
            words if words == g.runner => "Agents".to_string(),
            words => words,
        },
        "manual" if g.members.is_empty() => "Anyone".to_string(),
        "manual" => g.members.join(", "),
        "exec" => "Command".to_string(),
        _ => return None,
    };
    let row = format!("worker {}", g.name);
    Some(Choice::new(g.name.clone(), g.name.clone(), row).note(note))
}

/// `runner` where a group of it can work a stage.
pub(super) fn known_runner(runner: &str) -> Option<&'static str> {
    RUNNERS.into_iter().find(|known| *known == runner)
}

/// The groups that can work a stage, by kind: agents, people, then commands,
/// each in the yard's order.
fn worker_choices(m: &Model, kind: Option<&str>) -> Vec<Choice> {
    let groups = m.groups().unwrap_or_default();
    (RUNNERS.iter())
        .filter(|runner| kind.is_none_or(|kind| kind == **runner))
        .flat_map(|runner| groups.iter().filter(move |g| g.runner == *runner))
        .filter_map(|g| worker_choice(g, m.providers()))
        .collect()
}

/// The name offered for a new group that works `stage`, which no group has.
fn free_name(stage: &str, runner: &str, groups: &[Group]) -> String {
    let who = match runner {
        "manual" => "people",
        "exec" => "command",
        _ => "agents",
    };
    let name = match check_name(stage).is_ok() {
        true => format!("{stage}-{who}"),
        false => return String::new(),
    };
    let more = (2..).map(|n| format!("{name}-{n}"));
    (std::iter::once(name.clone()).chain(more))
        .find(|name| !groups.iter().any(|g| g.name == *name))
        .unwrap_or_default()
}

/// The settings of the new group in the form that stands.
pub(super) fn agents_at(this: &mut Footplate) -> Option<(&mut NewAgents, &mut Option<String>)> {
    let fields = this.worker_fields_mut()?;
    Some((&mut fields.agents, &mut fields.said))
}

fn worker_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    let picker = Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(p) = this.worker_fields_mut() {
                p.choose(value);
                cx.notify();
                this.build_foot_to = true;
                this.build_worker_alone(cx);
            }
        },
        w,
        cx,
    );
    // The list the Type row opened was shut with nobody picked: the stage is
    // of the type it was, and the panel says so again.
    cx.subscribe(&picker.state, |this, _, _: &DismissEvent, cx| {
        if let Some(edit) = &mut this.build_worker
            && edit.fields.worker.is_empty()
            && edit.fields.kind.take().is_some()
        {
            cx.notify();
        }
    })
    .detach();
    picker
}

pub(in crate::window) fn check_name(name: &str) -> Result<(), String> {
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
    /// Writes the stage, its group and its routes first. The flow is read
    /// right before anything is written, and again before it is written where
    /// a group or a route was made meanwhile: one that changed since is not
    /// written over.
    fn apply(
        mut self,
        yardr: &crate::setup::Yardr,
        client: &Client,
    ) -> Result<model::Notice, Refused> {
        let made_first = self.options.is_some() || !self.depots.is_empty();
        let as_read = self.edit.clone();
        flow_now(client, &as_read)?;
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
            if made_first {
                flow_now(client, &as_read)?;
            }
            yardr.set_flow(&self.edit.flow, &self.edit.after)
        };
        if let Err(why) = write() {
            let made = &self.depots[..added.route_ids.len()];
            let group = &added.group;
            let routes = if made.len() == 1 { "route" } else { "routes" };
            let names = model::build_names(&made.iter().map(String::as_str).collect::<Vec<_>>());
            let stays = match (self.options.is_some(), made.len()) {
                (false, 0) => return Err(why.into()),
                (true, 0) => format!("The group {group} was made and stays."),
                (true, _) => {
                    format!("The group {group} and its {routes} in {names} were made and stay.")
                }
                (false, 1) => format!("The route in {names} was made and stays."),
                (false, _) => format!("The routes in {names} were made and stay."),
            };
            return Err(Refused {
                why: format!("{}. {stays}", why.trim_end_matches('.')),
                made: self.options.is_some().then(|| group.clone()),
                half: false,
                lost: false,
            });
        }
        Ok(self.edit.applied())
    }
}

impl WorkerFields {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Footplate>) -> Self {
        Self {
            group: cx.new(|cx| InputState::new(window, cx).placeholder("e.g. approvers")),
            suggested: String::new(),
            to_name: false,
            worker: String::new(),
            worker_list: worker_picker(false, window, cx),
            people: false,
            members: vec![],
            agents: NewAgents::new(agents_at, window, cx),
            kind: None,
            cmd: cx.new(|cx| InputState::new(window, cx).placeholder("e.g. make check")),
            sending: false,
            said: None,
        }
    }

    /// Someone is chosen to work the stage: a group, or a new one.
    fn choose(&mut self, worker: String) {
        self.to_name = worker == NEW;
        self.worker = worker;
        self.said = None;
    }

    /// The Select of who works it, off while the form is with the yard or
    /// something else holds it.
    pub(super) fn worker_select(
        &self,
        placeholder: impl Into<SharedString>,
        held: bool,
    ) -> impl IntoElement {
        kit_select(&self.worker_list)
            .placeholder(placeholder.into())
            .disabled(self.sending || held)
    }

    /// Why the form was refused, behind the fault's mark, where it was.
    pub(super) fn refusal(&self, palette: Palette) -> Option<Div> {
        let why = self.said.clone()?;
        Some(fault_line("build form refused", why, palette))
    }

    /// The runner of the group New group… makes: the Type row's, else AI or
    /// people as chosen.
    fn new_runner(&self) -> &'static str {
        self.kind
            .unwrap_or(if self.people { "manual" } else { "herdr" })
    }

    /// `group add`'s flags for the new group, by its runner.
    fn new_options(&self, m: &Model, cx: &App) -> Result<Vec<String>, String> {
        match self.new_runner() {
            "manual" => people_group_options(&self.members, m.user_names()),
            "exec" => command_group_options(&self.cmd.read(cx).value()),
            _ if self.agents.asking(m) => Err("Reading what its agents may do…".into()),
            _ => Ok(self.agents.now(m).options()),
        }
    }

    pub(super) fn list_open(&self, cx: &App) -> bool {
        self.worker_list.is_open(cx) || self.agents.list_open(cx)
    }

    pub(super) fn validate(&self, m: &Model, group: &str, cx: &App) -> Result<(), String> {
        if let Some(why) = m.groups_notice().or_else(|| m.routes_notice()) {
            return Err(crate::window::words::begun(why));
        }
        if m.groups_unserved() || m.routes_unserved() {
            return Err("This yard cannot list groups and routes.".into());
        }
        let groups = m.groups().ok_or("Waiting for groups.")?;
        m.routes().ok_or("Waiting for routes.")?;
        let new = self.worker == NEW;
        if new {
            check_name(group)?;
            if groups.iter().any(|g| g.name == group) || m.drafts_group(group) {
                return Err(format!("There is already a group called {group}."));
            }
        } else if !groups
            .iter()
            .any(|g| g.name == group && worker_choice(g, None).is_some())
        {
            return Err("Choose who works it.".into());
        }
        if new {
            self.new_options(m, cx)?;
        }
        Ok(())
    }

    /// The words for `group`, the one chosen or the new one, for a yard whose
    /// yardmaster is asked for it.
    pub(super) fn asked<'a>(
        &'a self,
        m: &Model,
        group: &'a str,
        cx: &App,
    ) -> model::WorkerAsked<'a> {
        match self.new_runner() {
            _ if self.worker != NEW => model::WorkerAsked::Group(group),
            "manual" => model::WorkerAsked::People {
                group,
                members: &self.members,
            },
            "exec" => model::WorkerAsked::Command {
                group,
                cmd: self.cmd.read(cx).value().trim().to_string(),
            },
            _ => self.agents.now(m).asked(group),
        }
    }

    pub(super) fn options(&self, m: &Model, cx: &App) -> Result<Option<Vec<String>>, String> {
        match self.worker == NEW {
            true => self.new_options(m, cx).map(Some),
            false => Ok(None),
        }
    }

    /// Gives the Selects what they offer and what stands in them. A new group
    /// is offered a name for `stage`, and the settings of the group `like`,
    /// which works it now.
    pub(super) fn sync(
        &mut self,
        m: &Model,
        chosen: String,
        (stage, like): (&str, &str),
        w: &mut Window,
        cx: &mut Context<Footplate>,
    ) {
        let mut choices = worker_choices(m, self.kind);
        choices.push(Choice::new(NEW, NEW, "worker new"));
        self.worker_list
            .sync(choices, &chosen, worker_picker, w, cx);
        if self.worker != NEW {
            return;
        }
        let groups = m.groups().unwrap_or_default();
        if self.group.read(cx).value().as_str() == self.suggested && !self.sending {
            let name = free_name(stage, self.new_runner(), groups);
            if name != self.suggested {
                self.suggested = name.clone();
                self.group.update(cx, |f, cx| f.set_value(name, w, cx));
                // Another name offered where the keys are is picked as the
                // first was.
                self.to_name |= self.group.focus_handle(cx).is_focused(w);
            }
        }
        if std::mem::take(&mut self.to_name) {
            w.focus(&self.group.focus_handle(cx), cx);
            self.group.update(cx, |f, cx| {
                let all = f.value().len();
                f.set_selected_range(0..all, cx)
            });
        }
        if self.new_runner() == "herdr" {
            self.agents.sync(m, like, w, cx);
        }
    }

    /// Whether a new group is chosen, whose settings stand under the Select.
    pub(super) fn is_new(&self) -> bool {
        self.worker == NEW
    }

    /// The button that makes a new group, beside the Select: its last row
    /// does the same. None once one is being made.
    pub(super) fn new_button(&self, held: bool, cx: &mut Context<Footplate>) -> Option<Button> {
        (!self.is_new()).then(|| {
            ui::button_bezel("build worker new", NEW)
                .disabled(self.sending || held)
                .on_click(cx.listener(|this, _, _, cx| this.build_new_group(cx)))
        })
    }

    /// What a new group needs, as rows of the form's facts: its name, whether
    /// agents or people work it where the Type row does not say so, and what
    /// that kind takes. None while a group that is there is chosen.
    pub(super) fn new_group(
        &self,
        m: &Model,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> Option<Div> {
        if !self.is_new() {
            return None;
        }
        let row = |label: &'static str, value: AnyElement| fact(label, value, palette);
        let field = |at: &'static str, input: &Entity<InputState>| {
            div()
                .debug_selector(move || at.to_string())
                .child(kit_input(input).disabled(self.sending))
                .into_any_element()
        };
        let mut rows = vec![row("Group name", field("build group name", &self.group))];
        if self.kind.is_none() {
            let (ai, people) = match self.people {
                true => ("build type AI off", "build type People on"),
                false => ("build type AI on", "build type People off"),
            };
            // The Type row's words; the two are found by the names they had.
            let kinds = [(ai, "Agents", None), (people, "People", None)];
            let types = ui::segmented(
                "build type",
                &kinds,
                usize::from(self.people),
                cx.listener(|this, at: &usize, _, cx| {
                    if let Some(p) = this.worker_fields_mut().filter(|p| !p.sending) {
                        p.people = *at == 1;
                        p.said = None;
                        cx.notify();
                        this.build_foot_to = true;
                    }
                }),
            );
            rows.push(row("Type", div().flex().child(types).into_any_element()));
        }
        match self.new_runner() {
            "exec" => rows.push(row("Command", field("build group command", &self.cmd))),
            "manual" => {
                let mut who = div().flex().flex_wrap().gap_x_4().gap_y_2();
                for user in m.user_names() {
                    let u = user.clone();
                    let picked = self.members.contains(user);
                    let at = format!("build member {user} {}", if picked { "on" } else { "off" });
                    who = who.child(
                        Checkbox::new(SharedString::from(format!("build member {user}")))
                            .label(user.clone())
                            .checked(picked)
                            .disabled(self.sending)
                            .debug_selector(move || at.clone())
                            .on_click(cx.listener(move |this, _: &bool, _, cx| {
                                if let Some(p) = this.worker_fields_mut() {
                                    if p.members.contains(&u) {
                                        p.members.retain(|a| a != &u)
                                    } else {
                                        p.members.push(u.clone())
                                    }
                                    p.said = None;
                                    cx.notify();
                                }
                            })),
                    );
                }
                rows.push(row("Who", who.into_any_element()));
            }
            _ => rows.extend(self.agents.rows(m, self.sending, row, palette, cx)),
        }
        Some(
            div()
                .key_context(keys::FORM_CONTEXT)
                .flex()
                .flex_col()
                .gap_2()
                .children(rows),
        )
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
        if self.fields.worker == NEW {
            self.fields.group.read(cx).value().to_string()
        } else if self.fields.worker.is_empty() {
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
            self.fields.worker.clone()
        }
    }

    fn title(&self) -> String {
        format!("New stage between {} and {}", self.after, self.before)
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

    fn validate(&self, m: &Model, flow: &LineFlow, cx: &App) -> Result<Vec<String>, String> {
        let name = self.field.read(cx).value().to_string();
        check_name(&name)?;
        if flow.stages.iter().any(|s| s.stage == name) {
            return Err(format!("There is already a stage called {name}."));
        }
        // The routes under that name are the renamed stage's until the save.
        if (m.draft(&self.depot, &self.flow_type))
            .is_some_and(|draft| draft.renames(flow).iter().any(|(was, _)| *was == name))
        {
            return Err(format!(
                "A stage was called {name}. Save its new name before the name is used again."
            ));
        }
        let group = self.chosen(m, cx);
        // A role the flow names can work it instead, which its panel sets.
        let by_role = line_draft::saves_whole(flow) && group.is_empty();
        if by_role && self.fields.worker != NEW {
            return self.between(flow).map(|()| Vec::new());
        }
        self.fields.validate(m, &group, cx)?;
        self.between(flow)?;
        let groups = m.groups().unwrap_or_default();
        // One store flow may serve several bead types in the same depot.
        // Check every binding before creating even the first group or route.
        let ai = groups
            .iter()
            .any(|g| g.name == group && g.runner == "herdr");
        let mut missing = Vec::new();
        let mut current = false;
        for depot in m.depots() {
            let mut needs_route = false;
            // A flow of a repository is that depot's alone.
            for binding in depot.flows.iter().filter(|f| match flow.in_store() {
                true => f.source == "store" && f.name == self.flow,
                false => {
                    depot.name == self.depot && f.name == self.flow && f.flow_type == self.flow_type
                }
            }) {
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
        match current {
            true => Ok(missing),
            false => Err(FLOW_CHANGED.into()),
        }
    }

    /// Whether the two stages the form stands between still follow each other.
    fn between(&self, flow: &LineFlow) -> Result<(), String> {
        let stands = flow.stages.windows(2).any(|pair| {
            pair[0].stage == self.after
                && pair[1].stage == self.before
                && pair[0].next.contains(&self.before)
        });
        match stands {
            true => Ok(()),
            false => Err(FLOW_CHANGED.into()),
        }
    }

    // Clone the stages and serialize both versions only on Add.
    fn prepare(&self, m: &Model, flow: &LineFlow, cx: &App) -> Result<Addition, String> {
        let depots = self.validate(m, flow, cx)?;
        let group = self.chosen(m, cx);
        let name = self.field.read(cx).value().to_string();
        let new = self.fields.worker == NEW;
        let options = self.fields.options(m, cx)?;
        let stages = model::insert_stage(&flow.stages, &self.after, &name, &self.before)
            .ok_or(FLOW_CHANGED)?;
        let mut message = format!("{name} added between {} and {}", self.after, self.before);
        if new {
            message.push_str(&format!(", worked by {group}"));
        }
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
            },
        })
    }
}

impl Footplate {
    fn worker_fields_mut(&mut self) -> Option<&mut WorkerFields> {
        self.build_plus
            .as_mut()
            .map(|p| &mut p.fields)
            .or_else(|| self.build_worker.as_mut().map(|p| &mut p.fields))
    }

    /// The field of the command's editor or of the stage's name in the panel,
    /// where something is typed in it and it is in view, and what it is of.
    /// One form of the panel stands at a time, so that it has one Save: one
    /// with nothing typed in it shuts for another, and this one does not.
    pub(super) fn build_form_typed(&self, cx: &App) -> Option<(Entity<InputState>, &'static str)> {
        let typed = |field: &Entity<InputState>, over: &str| field.read(cx).value() != over;
        let command = (self.build_cmd.as_ref())
            .filter(|edit| self.build_cmd_shown() && typed(&edit.field, &edit.over))
            .map(|edit| (edit.field.clone(), "command"));
        command.or_else(|| {
            (self.build_rename.as_ref())
                .filter(|open| self.build_rename_shown() && typed(&open.field, open.pick.name()))
                .map(|open| (open.field.clone(), "name"))
        })
    }

    /// The field of a new group in which something is typed, in the panel.
    fn build_group_typed(&self, cx: &App) -> Option<Entity<InputState>> {
        let fields = (self.build_worker.as_ref())
            .filter(|_| self.worker_chosen() && self.station_form_shown(StationForm::Worker))
            .map(|edit| &edit.fields)
            .filter(|fields| fields.worker == NEW)?;
        // The name it was offered is nobody's typing.
        [
            (&fields.group, fields.suggested.as_str(), true),
            (&fields.cmd, "", fields.new_runner() == "exec"),
        ]
        .into_iter()
        .find(|(field, over, drawn)| {
            let text = field.read(cx).value();
            *drawn && !text.is_empty() && text.as_str() != *over
        })
        .map(|(field, ..)| field.clone())
        .or_else(|| {
            let chosen = fields.new_runner() == "herdr" && fields.agents.changed();
            chosen.then(|| fields.group.clone())
        })
    }

    /// Gives the keys back to `field` of the form that stands in the panel,
    /// and has the form in view, in a low window too.
    pub(super) fn build_keys_back(
        &mut self,
        field: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&field.focus_handle(cx), cx);
        self.build_foot_to = true;
        cx.notify();
    }

    /// Whether another form of the panel does not open now: what is typed in
    /// the one that stands keeps its place, and has the keys.
    pub(super) fn build_form_waits(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let typed = self.build_form_typed(cx).map(|(field, _)| field);
        let Some(field) = typed.or_else(|| self.build_group_typed(cx)) else {
            return false;
        };
        self.build_keys_back(&field, window, cx);
        true
    }

    /// New Group…, beside the Select: as its last row does. What is typed in
    /// another form of the panel keeps its place, and has the keys.
    pub(super) fn build_new_group(&mut self, cx: &mut Context<Self>) {
        if self.line_filing {
            return;
        }
        if let Some(p) = self.worker_fields_mut() {
            p.choose(NEW.into());
        }
        self.build_foot_to = true;
        self.build_worker_alone(cx);
        cx.notify();
    }

    /// Another worker is chosen: the command's editor and the name's shut,
    /// but the choice goes where one of them is with the yard or has
    /// something typed in it.
    fn build_worker_alone(&mut self, cx: &App) {
        if !self.worker_chosen() {
            return;
        }
        if !self.line_filing && self.build_form_typed(cx).is_none() {
            self.build_cmd = None;
            self.build_rename = None;
        } else if let Some(edit) = &mut self.build_worker {
            edit.fields.worker.clear();
        }
    }

    /// Lets go of a worker chosen and not saved: not of one that is with the
    /// yard, whose answer is said where it was chosen.
    pub(super) fn build_worker_let_go(&mut self) {
        self.build_worker.take_if(|edit| !edit.fields.sending);
    }

    /// Something was typed in a form of a station: what was said of it as it
    /// was sent before is no more of what stands in it.
    pub(super) fn station_typed(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.worker_fields_mut() {
            p.said = None;
        }
        cx.notify();
    }

    pub(super) fn sync_add(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let (Some(p), Some(m)) = (&mut self.build_plus, &self.model) else {
            return;
        };
        let chosen = if p.fields.worker == NEW {
            NEW.into()
        } else {
            p.chosen(m, cx)
        };
        let stage = p.field.read(cx).value().to_string();
        p.fields.sync(m, chosen, (&stage, ""), w, cx);
        self.read_permissions(agents_at, cx);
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
                    .find(|f| f.name == flow && f.flow_type == ty && self.flow_changes(f).is_some())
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
        let fields = WorkerFields::new(window, cx);
        for input in [&field, &fields.group] {
            cx.subscribe_in(
                input,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    } => this.build_add_plus(cx),
                    InputEvent::Change => this.station_typed(cx),
                    _ => {}
                },
            )
            .detach();
        }
        window.focus(&field.focus_handle(cx), cx);
        // The panel shuts, and with it what is open in it.
        self.build_pick = None;
        self.build_cmd = None;
        self.build_rename = None;
        self.build_delete = None;
        self.build_plus = Some(BuildPlus {
            depot: depot.into(),
            flow: flow.into(),
            flow_type: ty.into(),
            after: after.into(),
            before,
            field,
            fields,
        });
        self.build_foot_to = true;
        self.change(cx, |m| m.ask_ready());
    }

    pub(super) fn build_pick_ready(
        &mut self,
        row: ReadyStage,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What is with the yard is not typed over.
        if let Some(p) = self.build_plus.as_mut().filter(|p| !p.fields.sending) {
            p.field.update(cx, |f, cx| f.set_value(row.stage, w, cx));
            p.fields.said = None;
            p.fields.worker = row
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
        let (Some(p), Some(m)) = (&self.build_plus, &self.model) else {
            return;
        };
        if self.line_held() || self.reconnecting() || !m.is_operator() || self.client.is_none() {
            return;
        }
        let Some(flow) = m.line_read_for(&p.depot).and_then(|l| {
            l.flows
                .iter()
                .find(|f| f.name == p.flow && f.flow_type == p.flow_type)
        }) else {
            return;
        };
        let Some(changes) = self.flow_changes(flow) else {
            return;
        };
        let Ok(add) = p.prepare(m, flow, cx) else {
            return;
        };
        if changes == LineChanges::Draft {
            return self.build_add_draft(add, cx);
        }
        if changes == LineChanges::Asked {
            let Some(p) = self.build_plus.take() else {
                return;
            };
            let stage = add.edit.stage;
            let group = add.edit.added.map(|of| of.group).unwrap_or_default();
            let asked = model::LineAsked::StageAdded {
                line: &p.flow,
                stage: &stage,
                after: &p.after,
                before: &p.before,
                worker: p.fields.asked(m, &group, cx),
            };
            return self.ask_for_line(asked, cx);
        }
        let Some(cli) = self.station_cli() else {
            return;
        };
        let depot = p.depot.clone();
        self.write_station(
            depot,
            "Not added",
            StationForm::Add,
            move |client| add.apply(&cli, client),
            cx,
        );
    }

    /// Puts the stage of the form on the track, to wait for the line's save:
    /// who works it is made with that, or asked of the yardmaster then.
    fn build_add_draft(&mut self, add: Addition, cx: &mut Context<Self>) {
        let (Some(p), Some(m)) = (&self.build_plus, &self.model) else {
            return;
        };
        let group = (add.edit.added.as_ref()).map_or(String::new(), |of| of.group.clone());
        let stage = add.edit.stage.clone();
        let asked = match group.is_empty() {
            true => String::new(),
            false => model::LineAsked::StageWorked {
                line: &p.flow,
                stage: &stage,
                worker: p.fields.asked(m, &group, cx),
            }
            .words(),
        };
        let step = line_draft::Step::Added {
            stage: stage.clone(),
            after: p.after.clone(),
            before: p.before.clone(),
            works: Box::new(line_draft::Works {
                route: draft::drafted_route(m, &group, p.fields.new_runner()),
                group,
                options: add.options,
                depots: add.depots,
                asked,
            }),
        };
        let pick = BuildPick {
            depot: p.depot.clone(),
            flow: p.flow.clone(),
            flow_type: p.flow_type.clone(),
            stage,
        };
        self.build_plus = None;
        self.draft_take(&pick.depot, &pick.flow_type, step, cx);
        self.build_pick = Some(pick);
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, w, cx| w.focus(&focus, cx));
        });
    }

    /// The fields of `form`, where it stands.
    fn station_fields(&mut self, form: StationForm) -> Option<&mut WorkerFields> {
        match form {
            StationForm::Add => self.build_plus.as_mut().map(|p| &mut p.fields),
            StationForm::Worker => self.build_worker.as_mut().map(|p| &mut p.fields),
            StationForm::None => None,
        }
    }

    /// Whether `form` is in view: its flow stands open in Build, and for a
    /// change of who works a stage the panel of that stage, with no form of a
    /// new line in the track's place.
    pub(crate) fn station_form_shown(&self, form: StationForm) -> bool {
        let Some(model) = self.model.as_ref().filter(|m| m.building()) else {
            return false;
        };
        if self.new_line_form().is_some() {
            return false;
        }
        match form {
            StationForm::Add => self.build_plus.as_ref().is_some_and(|p| {
                matches!(model.selected(), Some(Selected::Flow(d, f, t))
                    if d == &p.depot && f == &p.flow && t == &p.flow_type)
            }),
            StationForm::Worker => self.build_worker.as_ref().is_some_and(|edit| {
                (self.worker_stage()).is_some_and(|(pick, _)| pick == &edit.pick)
            }),
            StationForm::None => false,
        }
    }

    /// The answer of a write made from `form`: where it went the form has
    /// done its work and shuts, and where it was refused it stands as it was
    /// typed, with `said` in it. The group made before a refusal is the one
    /// the form has then, since a second of its name is refused. What was half
    /// written is not said in the form, which may not stand once the line is
    /// read again. A form shut meanwhile, or one opened since, is left.
    /// Whether the form says it, in view.
    fn station_answered(
        &mut self,
        form: StationForm,
        refused: Option<(String, Refused)>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(fields) = self.station_fields(form).filter(|fields| fields.sending) else {
            return false;
        };
        fields.sending = false;
        let Some((said, Refused { made, half, .. })) = refused else {
            match form {
                StationForm::Add => self.build_plus = None,
                StationForm::Worker => self.build_worker = None,
                StationForm::None => {}
            }
            return false;
        };
        fields.said = (!half).then_some(said);
        if let Some(made) = made {
            fields.worker = made;
        }
        let shown = !half && self.station_form_shown(form);
        // The keys left the form as it was sent: a new stage's name has them
        // back where they went nowhere else since.
        if shown && let Some(p) = self.build_plus.as_ref() {
            self.focus_back(p.field.focus_handle(cx), cx);
        }
        shown
    }

    /// Puts the focus on `field` again where nothing else took it since the
    /// window has it: what a form that was sent and refused asks for.
    pub(super) fn focus_back(&self, field: gpui::FocusHandle, cx: &mut Context<Self>) {
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, w, cx| {
                if focus.is_focused(w) {
                    w.focus(&field, cx);
                }
            });
        });
    }

    /// Makes a write of a station through the switch's yardr, off the
    /// window's thread. `form`, which it was made from, stays up with its
    /// fields off until the answer; `failure` is what a refusal's words
    /// begin with, said in the form where it is in view and in the toast
    /// where it is not.
    pub(super) fn write_station(
        &mut self,
        depot: String,
        failure: &'static str,
        form: StationForm,
        apply: impl FnOnce(&crate::api::Client) -> Result<model::Notice, Refused> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.line_filing = true;
        self.build_undo = None;
        if let Some(fields) = self.station_fields(form) {
            fields.sending = true;
            fields.said = None;
        }
        let (focus, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, w, cx| w.focus(&focus, cx));
        });
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |client, _| apply(client),
            move |this, result, cx| {
                let result = result.map_err(|refused| {
                    let why = refused.why.trim_end_matches('.');
                    let said = match refused.lost {
                        true => format!("{}.", begun(why)),
                        false => format!("{failure}: {why}."),
                    };
                    (said, refused)
                });
                let mut told = false;
                if this.session == session {
                    this.line_filing = false;
                    this.build_undo = result.as_ref().ok().and_then(undo_of);
                    told = this.station_answered(form, result.as_ref().err().cloned(), cx);
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
                this.change_in(session, cx, |m| {
                    match result {
                        Ok(done) => m.notice = done,
                        Err((said, _)) if !told => m.notice = model::Notice::fault(said),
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

    /// The form of a stage being added, in the panel's place while it stands:
    /// what it is called and who works it, what Add does or why it is held,
    /// and the ready stages of the yard's lines under them.
    pub(super) fn build_naming(
        &self,
        depot: &str,
        flow: &LineFlow,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let p = self
            .build_plus
            .as_ref()
            .filter(|p| p.depot == depot && p.flow == flow.name && p.flow_type == flow.flow_type)?;
        let m = self.model.as_ref()?;
        let says = p.result_line(m, cx);
        let mut block = div()
            .debug_selector(|| "build naming".into())
            .key_context(keys::FORM_CONTEXT)
            .p_6()
            .max_w(rems(READING_WIDTH / 16.))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_size(rems(crate::theme::TYPE_SECTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(p.title()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(fact(
                        "Name",
                        div()
                            .debug_selector(|| "build naming field".into())
                            .child(kit_input(&p.field).disabled(p.fields.sending)),
                        palette,
                    ))
                    .child(fact(
                        "Group",
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .debug_selector(|| "build naming worker".into())
                                    .flex_1()
                                    .min_w_0()
                                    .child(p.fields.worker_select("Choose a group", false)),
                            )
                            .children(p.fields.new_button(false, cx)),
                        palette,
                    ))
                    .children(p.fields.new_group(m, palette, cx)),
            );
        let result = p.validate(m, flow, cx);
        let add = (result.is_ok() && !self.line_held() && !self.reconnecting())
            .then(|| cx.listener(|this, _, _, cx| this.build_add_plus(cx)));
        block = block.children(p.fields.refusal(palette));
        // What holds it is of what is typed, not of what is on its way.
        if let Err(why) = result
            && !why.is_empty()
            && !p.fields.sending
        {
            block = block.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.warn)
                    .child(why),
            );
        }
        Some(
            block
                .child(self.build_naming_foot(
                    says,
                    p.fields.sending,
                    self.flow_act(flow, "Add"),
                    add,
                    palette,
                    cx,
                ))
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
            if shot != "build-add-box" {
                p.fields.worker = NEW.into();
                p.fields
                    .group
                    .update(cx, |f, cx| f.set_value("approvers", w, cx));
                p.fields.people = true;
                p.fields.members.push("jo".into());
                // The stage the yard refused, as its answer leaves the form.
                if shot == "build-add-refused" {
                    p.fields.said = Some("Not added: this yard is being updated.".into());
                }
            } else {
                p.fields.worker = "approvers".into();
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
            ("review", "There is already a stage called review."),
        ] {
            p.field.update(cx, |f, cx| f.set_value(name, w, cx));
            assert_eq!(error(p, cx), why);
        }
        p.field.update(cx, |f, cx| f.set_value("approve", w, cx));
        assert_eq!(p.chosen(m, cx), "people");
        assert_eq!(p.title(), "New stage between review and approved");
        assert_eq!(
            p.result_line(m, cx),
            "Beads that finish review will go to approve, then to approved. people works it."
        );
        let rows: Vec<_> = (worker_choices(m, None).iter())
            .map(|row| format!("{}: {}", row.words, row.note.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(
            rows[..],
            [
                "checkers: gpt",
                "with-flags: Agents",
                "with-string: Agents",
                "people: jo",
                "checks: Command"
            ]
        );
        assert_eq!(p.prepare(m, flow, cx).unwrap().depots, ["yardr"]);
        p.field.update(cx, |f, cx| f.set_value("run", w, cx));
        assert_eq!(p.prepare(m, flow, cx).unwrap().depots, ["yardr", "tools"]);
        p.field.update(cx, |f, cx| f.set_value("inspect", w, cx));
        assert!(p.prepare(m, flow, cx).unwrap().depots.is_empty());
        p.field.update(cx, |f, cx| f.set_value("approve", w, cx));
        p.fields.worker = "checkers".into();
        assert_eq!(error(p, cx), "approve is already worked by people.");
        p.field.update(cx, |f, cx| f.set_value("taken", w, cx));
        assert_eq!(error(p, cx), "taken is already worked by people.");
        p.fields.worker = NEW.into();
        p.fields.people = true;
        p.field.update(cx, |f, cx| f.set_value("lint", w, cx));
        p.fields
            .group
            .update(cx, |f, cx| f.set_value("people", w, cx));
        assert_eq!(error(p, cx), "There is already a group called people.");
        p.fields
            .group
            .update(cx, |f, cx| f.set_value("team", w, cx));
        assert_eq!(error(p, cx), "Pick at least one person.");
        p.fields.members.push("jo".into());
        assert_eq!(
            p.prepare(m, flow, cx).unwrap().edit.applied().text,
            "lint added between review and approved, worked by team"
        );
        assert_eq!(
            p.prepare(m, flow, cx).unwrap().options.unwrap(),
            ["--runner", "manual", "--members", "jo"]
        );
        p.fields.people = false;
        // What another group's agents are started with may hold a token: none
        // of it is taken over.
        for like in ["with-flags", "with-string"] {
            p.fields.agents.sync(m, like, w, cx);
            let options = p.prepare(m, flow, cx).unwrap().options.unwrap();
            assert!(!options.iter().any(|word| word.contains("args")));
        }
        p.fields.agents.sync(m, "checkers", w, cx);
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
        let client = self.client.clone().unwrap();
        let run = |p: &BuildPlus| {
            p.prepare(m, flow, cx)
                .and_then(|add| add.apply(&cli, &client).map_err(|refused| refused.why))
        };
        standin::answers(&program, "group-add", 1, &json!({"error":"group refused"}));
        assert_eq!(run(p).unwrap_err(), "group refused");

        assert_eq!(
            standin::calls(&program),
            [
                r#"[group] [add] [--runner] [herdr] [--limit] [1] [--set] [kind=codex] [--set] [model=gpt] [--set] [prompt=role.md] [--json] [--actor=jo] [--] [team]"#
            ]
        );
        p.fields.people = true;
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
        let Some(model::NoticeAct::Undo(model::Undo::Flow(restore))) = run(p).unwrap().act else {
            panic!("an added stage's notice carries its undo");
        };
        assert_eq!(restore.added.unwrap().route_ids, ["first", "second"]);
        cx.notify();
    }
}

#[cfg(test)]
mod command_tests {
    use super::command_group_options;

    #[test]
    fn a_command_group_keeps_its_command_a_string() {
        assert_eq!(
            command_group_options("  make check ").unwrap(),
            ["--runner", "exec", "--set", "cmd=make check"]
        );
        // `--set` would read these as a bool and a number.
        assert_eq!(command_group_options("true").unwrap()[3], r#"cmd="true""#);
        assert_eq!(command_group_options("3").unwrap()[3], r#"cmd="3""#);
        assert_eq!(
            command_group_options(" ").unwrap_err(),
            "Say which command works it."
        );
    }
}
