//! Changing a station's type in Build: a press on another of the panel's
//! three type tiles picks a group of that kind (the yard's groups of its
//! runner), and Change gives the station to it at once, as the local
//! operator, through the switch's yardr. A station's type is the runner of
//! the group its route sends it to, so no flow is written: each depot of the
//! flow that has its own route for the station has it set to the group
//! (`route set`, with the groups after the first dropped, since they are of
//! the old kind), and a depot with none gets one (`route add`), which stands
//! before a yard default. The toast's Undo sets the routes back and removes
//! the ones added. The list ends in New group…, which makes the group
//! first (`group add`): an AI group like another, a people group of the
//! yard's users, or a command; Undo leaves a group it made, as Add does.
use super::add::{NEW, ai_group_options, check_name, people_group_options};
use super::*;
use crate::setup::{Yardr, route_link};

/// The type change open on the picked station: the runner of the tile
/// pressed, the group chosen for it, and its list.
pub(crate) struct BuildRetype {
    pub(crate) pick: BuildPick,
    pub(crate) runner: String,
    pub(crate) group: String,
    pub(crate) list: Picker,
    /// New group…'s name, and a command group's command.
    pub(crate) name: Entity<InputState>,
    pub(crate) cmd: Entity<InputState>,
    /// A new people group's members, and the AI group a new one is like.
    pub(crate) members: Vec<String>,
    pub(crate) like: String,
    templates: Picker,
}

impl BuildRetype {
    /// Whether either of its lists stands open, the groups or Works like.
    pub(crate) fn lists_open(&self, cx: &App) -> bool {
        self.list.is_open(cx) || self.templates.is_open(cx)
    }
}

fn like_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(open) = &mut this.build_retype {
                open.like = value;
                cx.notify();
            }
        },
        w,
        cx,
    )
}

/// `group add`'s flags for a new command group running `cmd`. A command
/// that reads as JSON (`true`, `3`) is written as a JSON string, since
/// `--set` keeps a JSON value's type.
pub(super) fn command_group_options(cmd: &str) -> Result<Vec<String>, String> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return Err("Say which command works it.".into());
    }
    let value = match serde_json::from_str::<serde_json::Value>(cmd) {
        Ok(_) => serde_json::Value::from(cmd).to_string(),
        Err(_) => cmd.to_string(),
    };
    Ok(vec![
        "--runner".into(),
        "exec".into(),
        "--set".into(),
        format!("cmd={value}"),
    ])
}

fn group_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(open) = &mut this.build_retype {
                open.group = value;
                cx.notify();
            }
        },
        w,
        cx,
    )
}

/// One type change, ready to be written.
struct Retyping {
    edit: model::FlowRestore,
    steps: Vec<model::RetypeStep>,
    /// `group add`'s flags where the group is made first.
    options: Option<Vec<String>>,
}

impl Retyping {
    /// Writes each step, and stops at the first refusal, saying how many
    /// stand.
    fn apply(mut self, yardr: &Yardr) -> Result<model::Notice, String> {
        let retyped = self.edit.retyped.as_mut().unwrap();
        let (stage, group) = (self.edit.stage.clone(), retyped.group.clone());
        let all = self.steps.len();
        if let Some(options) = &self.options {
            yardr
                .add_group(&group, options)
                .map_err(|why| format!("Not changed: {}.", why.trim_end_matches('.')))?;
        }
        let made = match self.options.is_some() {
            true => format!(" The group {group} was made and stays."),
            false => String::new(),
        };
        for (done, step) in self.steps.iter().enumerate() {
            let wrote = match step {
                model::RetypeStep::Set(route) => yardr
                    .set_route_group(&route.id, &group, &[])
                    .map(|()| retyped.set.push((**route).clone())),
                model::RetypeStep::Add {
                    depot,
                    bead_type: None,
                    ..
                } => yardr
                    .add_route(&stage, depot, &group)
                    .map(|id| retyped.added.push(id)),
                model::RetypeStep::Add {
                    depot,
                    bead_type: Some(ty),
                    originator,
                } => yardr
                    .add_typed_route(&stage, depot, ty, originator.as_deref(), &group)
                    .map(|id| retyped.added.push(id)),
            };
            if let Err(why) = wrote {
                let why = why.trim_end_matches('.');
                return Err(match done {
                    0 => format!("Not changed: {why}.{made}"),
                    n => format!("{why}. {n} of {all} routes changed.{made} Read the line again."),
                });
            }
        }
        Ok(self.edit.applied())
    }
}

/// Puts back the routes a type change wrote: each set route to the group,
/// condition and groups after it that it had, and each added one removed.
pub(super) fn unretype(yardr: &Yardr, retyped: &model::RetypedStation) -> Result<(), String> {
    for route in &retyped.set {
        let otherwise: Vec<String> = route
            .otherwise
            .iter()
            .map(|link| route_link(&link.name, &link.when))
            .collect();
        yardr
            .set_route_group(
                &route.id,
                &route_link(&route.group, &route.when),
                &otherwise,
            )
            .map_err(|why| {
                format!(
                    "Route {} could not be set back: {}",
                    route.id,
                    why.trim_end_matches('.')
                )
            })?;
    }
    for id in &retyped.added {
        yardr.remove_route(id).map_err(|why| {
            format!(
                "Route {id} could not be removed: {}",
                why.trim_end_matches('.')
            )
        })?;
    }
    Ok(())
}

impl Footplate {
    /// Whether the picked station's type tiles take a press: the store flow
    /// may be changed here, and nothing is being written.
    pub(super) fn retypable(&self, pick: &BuildPick) -> bool {
        self.renamable(pick).is_some() && !self.line_filing
    }

    /// A press on a type tile that is not the station's own: opens the
    /// group list of that kind under the tiles. A press on the station's own
    /// type lets an open change go.
    pub(super) fn build_start_retype(
        &mut self,
        pick: BuildPick,
        runner: &str,
        own: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if own {
            self.build_retype = None;
            cx.notify();
            return;
        }
        if self
            .build_retype
            .as_ref()
            .is_some_and(|open| open.pick == pick && open.runner == runner)
        {
            return;
        }
        self.build_plus = None;
        self.build_cmd = None;
        self.build_delete = None;
        self.build_rename = None;
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. checkers"));
        let cmd = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. make check"));
        for input in [&name, &cmd] {
            cx.subscribe_in(
                input,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    } => this.build_retype_stage(cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            )
            .detach();
        }
        let list = group_picker(false, window, cx);
        // The list opens with the press, so the groups that fit stand at once.
        list.open_later(window, cx);
        self.build_retype = Some(BuildRetype {
            pick,
            runner: runner.to_string(),
            group: String::new(),
            list,
            name,
            cmd,
            members: Vec::new(),
            like: String::new(),
            templates: like_picker(false, window, cx),
        });
        cx.notify();
    }

    /// Tells the open change's list the yard's groups of its kind, at the
    /// start of each frame.
    pub(super) fn sync_retype(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(open), Some(m)) = (&mut self.build_retype, &self.model) else {
            return;
        };
        let groups = m.groups().unwrap_or_default();
        let mut choices: Vec<Choice> = model::build_type_groups(groups, &open.runner)
            .into_iter()
            .map(|g| {
                let words = match g.runner.as_str() {
                    "herdr" => format!("{} ({} {})", g.name, g.config.kind, g.config.model),
                    "manual" if !g.members.is_empty() => {
                        format!("{} ({})", g.name, g.members.join(", "))
                    }
                    _ => g.name.clone(),
                };
                Choice::new(
                    g.name.clone(),
                    words.trim_end(),
                    format!("retype {}", g.name),
                )
            })
            .collect();
        choices.push(Choice::new(NEW, NEW, "retype new"));
        let chosen = open.group.clone();
        open.list.sync(choices, &chosen, group_picker, window, cx);
        let like: Vec<Choice> = model::build_type_groups(groups, "herdr")
            .into_iter()
            .map(|g| {
                let detail = format!("{} {}", g.config.kind, g.config.model);
                Choice::new(
                    g.name.clone(),
                    format!("{} ({})", g.name, detail.trim()),
                    format!("retype like {}", g.name),
                )
            })
            .collect();
        let chosen = open.like.clone();
        open.templates.sync(like, &chosen, like_picker, window, cx);
    }

    /// Esc or Cancel: lets the change go, and the station stays as it is.
    pub(crate) fn build_cancel_retype(&mut self, cx: &mut Context<Self>) {
        self.build_retype = None;
        cx.notify();
    }

    /// Why the open change cannot be written, where it stands: `Some` of
    /// nothing while no group is chosen.
    fn build_retype_held(&self, cx: &App) -> Option<String> {
        let open = self.build_retype.as_ref()?;
        let flow = self.renamable(&open.pick)?;
        let model = self.model.as_ref()?;
        if let Some(why) = model.build_retype_held(&open.pick.depot, flow, &open.pick.stage) {
            return Some(why);
        }
        if open.group.is_empty() {
            return Some(String::new());
        }
        self.build_retype_new(cx).err()
    }

    /// The group New group… makes, as its name and `group add`'s flags, or
    /// `None` where an existing group is chosen; the error says what is
    /// missing.
    fn build_retype_new(&self, cx: &App) -> Result<Option<(String, Vec<String>)>, String> {
        let (Some(open), Some(m)) = (&self.build_retype, &self.model) else {
            return Ok(None);
        };
        if open.group != NEW {
            return Ok(None);
        }
        let groups = m.groups().unwrap_or_default();
        let name = open.name.read(cx).value().trim().to_string();
        check_name(&name)?;
        if groups.iter().any(|g| g.name == name) {
            return Err(format!("There is already a group called {name}."));
        }
        let options = match open.runner.as_str() {
            "herdr" => ai_group_options(groups, &open.like)?,
            "manual" => people_group_options(&open.members, m.user_names())?,
            _ => command_group_options(&open.cmd.read(cx).value())?,
        };
        Ok(Some((name, options)))
    }

    /// Change: gives the station to the group chosen, at once; the toast
    /// says so and offers Undo.
    pub(super) fn build_retype_stage(&mut self, cx: &mut Context<Self>) {
        if self.build_retype_held(cx).is_some()
            || self.line_filing
            || self.reconnecting()
            || self.client.is_none()
        {
            return;
        }
        let Some(open) = self.build_retype.as_ref() else {
            return;
        };
        let pick = open.pick.clone();
        let Ok(made) = self.build_retype_new(cx) else {
            return;
        };
        let (group, options) = match made {
            Some((name, options)) => (name, Some(options)),
            None => (open.group.clone(), None),
        };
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
        let was = model::build_works(stage).1;
        let Ok(steps) = model.build_retype_steps(flow, &pick.stage) else {
            return;
        };
        let text = model::line_flow_json(&flow.stages);
        let retyping = Retyping {
            edit: model::FlowRestore {
                depot: pick.depot.clone(),
                flow: flow.name.clone(),
                stage: pick.stage.clone(),
                after: text.clone(),
                text,
                added: None,
                renamed: None,
                retyped: Some(model::RetypedStation {
                    was,
                    group,
                    set: Vec::new(),
                    added: Vec::new(),
                }),
            },
            steps,
            options,
        };
        cli.actor = Some(model.me().into());
        self.line_filing = true;
        self.build_retype = None;
        let session = self.session;
        let depot = pick.depot.clone();
        self.ask_in(
            session,
            cx,
            move |_, _| retyping.apply(&cli),
            move |this, result, cx| {
                if this.session == session {
                    this.line_filing = false;
                } else if let Some(h) = this.held.values_mut().find(|h| h.session == session) {
                    h.line_filing = false;
                }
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

    /// Under the tiles while a change is open on this station: the list of
    /// groups of the kind pressed, what holds the change, and Cancel and
    /// Change.
    pub(super) fn build_retype_row(
        &self,
        pick: &BuildPick,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let open = self
            .build_retype
            .as_ref()
            .filter(|open| open.pick == *pick)?;
        let held = self.build_retype_held(cx);
        let why = held.clone().filter(|why| !why.is_empty());
        let change = held
            .is_none()
            .then(|| cx.listener(|this, _, _, cx| this.build_retype_stage(cx)));
        let words = model::runner_words(&open.runner);
        Some(
            div()
                .debug_selector(|| "build retype".to_string())
                .mt(px(8.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .debug_selector(|| "build retype list".to_string())
                        .child(
                            kit_select(&open.list).placeholder(format!("Choose the {words} group")),
                        ),
                )
                .children((open.group == NEW).then(|| self.build_retype_fields(open, palette, cx)))
                .children(why.map(|why| {
                    div()
                        .debug_selector(|| "build retype held".to_string())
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
                            Button::new("build retype cancel")
                                .outline()
                                .small()
                                .label("Cancel")
                                .debug_selector(|| "build retype cancel".to_string())
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.build_cancel_retype(cx)),
                                ),
                        )
                        .child(
                            Button::new("build retype save")
                                .primary()
                                .small()
                                .label("Change")
                                .debug_selector(|| "build retype save".to_string())
                                .disabled(change.is_none())
                                .when_some(change, |el, click| el.on_click(click)),
                        ),
                ),
        )
    }

    /// New group…'s fields: its name, and what a group of the kind needs:
    /// the AI group it is like, its people, or its command.
    fn build_retype_fields(
        &self,
        open: &BuildRetype,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let label = |words: &'static str| {
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let fields = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(label("Group name"))
            .child(
                div()
                    .debug_selector(|| "build retype name".to_string())
                    .child(kit_input(&open.name)),
            );
        match open.runner.as_str() {
            "herdr" => fields.child(label("Works like")).child(
                div()
                    .debug_selector(|| "build retype like".to_string())
                    .child(kit_select(&open.templates).placeholder("Choose an AI group")),
            ),
            "manual" => {
                let users = self
                    .model
                    .as_ref()
                    .map(|m| m.user_names().to_vec())
                    .unwrap_or_default();
                let mut who = div().flex().flex_wrap().gap_2();
                for user in users {
                    let chosen = open.members.contains(&user);
                    let u = user.clone();
                    who = who.child(
                        choice_chip(format!("build retype member {user}"), user, chosen).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if let Some(open) = &mut this.build_retype {
                                    match open.members.contains(&u) {
                                        true => open.members.retain(|a| a != &u),
                                        false => open.members.push(u.clone()),
                                    }
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                }
                fields.child(label("Who")).child(who)
            }
            _ => fields.child(label("Command")).child(
                div()
                    .debug_selector(|| "build retype command".to_string())
                    .child(kit_input(&open.cmd)),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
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
