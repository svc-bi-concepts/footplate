//! How the group of an agents' stage runs, set in Build's panel under Group:
//! its harness, its model and how many of its sessions run at once. They are
//! part of the form that says who works the stage ([`WorkerEdit`]), so that
//! the panel has one Save, one Cancel and one place for a refusal. Save writes
//! at once through the switch's yardr as the local operator, in one `yardr
//! group set` of the keys that changed, and Undo (the toast's, and ⌘Z) writes
//! the old values back. A group is the yard's and not the stage's, so the form
//! says what else it works before Save. `group set` compares nothing itself:
//! the groups are read right before either write, and one that changed since
//! is left as it is.
//!
//! A yard at an address takes the model and how many run at once from here by
//! its own `PutGroupSettings`, and no other harness: that is one line then.
use super::add::{Refused, StationForm};
use super::worker::same_filters;
use super::*;
use crate::api::{FlowDepot, Group, ProviderKind, Providers, Route};
use crate::model::{GroupRestore, GroupRuns, Notice};
use crate::setup::Yardr;
use crate::window::agents::{
    HARNESS_DEFAULT, Settings, agent_group, effort_levels, group_edit, group_kind, model_choices,
    save_failed_words, send_edit,
};
use crate::window::providers::label;

/// What is picked of a group's settings and not saved, each none where it
/// stands as it was read. The group is read again under it, so what nobody
/// picked here is always the yard's.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Picked {
    kind: Option<String>,
    model: Option<String>,
    limit: Option<i64>,
}

impl Picked {
    fn keep_changes(&mut self, read: &GroupRuns) {
        // Stepping back to the saved value must not pin it over a later read.
        if self.limit == Some(read.limit) {
            self.limit = None;
        }
        if self.kind.is_none() && self.model.as_ref() == Some(&read.model) {
            self.model = None;
        }
    }

    /// The settings a save would leave, over those that were `read`. Another
    /// harness has other models, so the old one's goes with it, and so does
    /// an effort it does not take, since the yard refuses the two together.
    fn over(&self, read: &GroupRuns) -> GroupRuns {
        let mut now = read.clone();
        if let Some(kind) = self.kind.as_ref().filter(|kind| **kind != read.kind) {
            now.kind = kind.clone();
            now.model.clear();
            if effort_levels(kind).is_some_and(|takes| !takes.contains(&now.effort.as_str())) {
                now.effort.clear();
            }
        }
        if let Some(model) = &self.model {
            now.model = model.clone();
        }
        now.limit = self.limit.unwrap_or(read.limit);
        now
    }
}

/// `group set`'s words that take a group from `was` to `is`, the changed keys
/// alone: its flags, and its `key=value` settings. None where nothing changed.
/// An undo is the same with the two the other way round.
fn plan(was: &GroupRuns, is: &GroupRuns) -> Option<(Vec<String>, Vec<String>)> {
    let (mut flags, mut settings) = (Vec::new(), Vec::new());
    if was.limit != is.limit {
        flags.extend(["--limit".to_string(), is.limit.to_string()]);
    }
    for (key, was, is) in [
        ("kind", &was.kind, &is.kind),
        ("model", &was.model, &is.model),
        ("effort", &was.effort, &is.effort),
    ] {
        match is.is_empty() {
            _ if was == is => {}
            true => flags.extend(["--unset".to_string(), key.to_string()]),
            false => settings.push(crate::setup::group_setting(key, is)),
        }
    }
    (!flags.is_empty() || !settings.is_empty()).then_some((flags, settings))
}

// A group can be replaced under the same name, even by a different runner.
fn still_runs(group: &Group, was: &GroupRuns) -> bool {
    agent_group(group) && GroupRuns::of(group) == *was
}

/// By what a group's settings are written: the switch's yardr, or the yard at
/// an address itself, as the operator that is named.
enum By {
    Yardr(Yardr),
    Yard(String),
}

/// Takes `group` from `was` to `is` by the yard's own call, which writes
/// nothing where the group no longer reads as `was`.
fn put(
    client: &Client,
    me: &str,
    group: &str,
    was: &GroupRuns,
    is: &GroupRuns,
) -> Result<(), Refused> {
    let settings = |runs: &GroupRuns| Settings {
        model: runs.model.clone(),
        effort: runs.effort.clone(),
        login_for: String::new(),
        limit: runs.limit,
    };
    let Some(edit) = group_edit(&settings(was), &settings(is)) else {
        return Ok(());
    };
    match send_edit(client, group, edit, me) {
        Ok(_) => Ok(()),
        Err(err) => {
            let (why, refused) = save_failed_words(&err, "the group");
            Err(Refused {
                lost: !refused,
                ..Refused::from(why)
            })
        }
    }
}

/// Takes `group` from `was` to `is`, where the yard still has it as `was`.
fn write(
    client: &Client,
    by: &By,
    group: &str,
    was: &GroupRuns,
    is: &GroupRuns,
) -> Result<(), Refused> {
    let cli = match by {
        By::Yardr(cli) => cli,
        By::Yard(me) => return put(client, me, group, was, is),
    };
    let groups = client.groups().map_err(|err| err.to_string())?;
    let Some(now) = groups.iter().find(|now| now.name == group) else {
        return Err(format!("The yard has no group {group} now.").into());
    };
    if !still_runs(now, was) {
        return Err(format!("{group} changed since. Check it again.").into());
    }
    if was.kind != is.kind && now.config.has_args() {
        return Err(format!("{group} has arguments for the harness it runs now.").into());
    }
    if let Some((flags, settings)) = plan(was, is) {
        cli.set_group(group, &flags, &settings)?;
    }
    Ok(())
}

/// The harnesses `group` can be given: those the yard already runs or has
/// installed and signed in, and its own. Its own alone where the group has
/// arguments, which are written for one harness: `group set` would keep them
/// and start the other one with them.
fn harnesses<'a>(group: &Group, providers: &'a Providers) -> Vec<&'a ProviderKind> {
    let own = group_kind(group, providers).map(|kind| kind.kind.as_str());
    (providers.kinds.iter())
        .filter(|kind| {
            own == Some(kind.kind.as_str())
                || !group.config.has_args()
                    && (kind.in_use || kind.installed == Some(true) && !kind.signed_in.is_empty())
        })
        .collect()
}

/// The stages besides `pick` that `group` works, first or as a fallback, each
/// as `review in jbb`: what the yard would give it by its flows, and what a
/// route names it for. A depot's own route stands in front of a yard default
/// with the same filters alone, so any other default still counts; and a
/// depot's own flow takes the beads of each type that has no flow there.
fn also_works(
    group: &str,
    pick: &BuildPick,
    depots: &[FlowDepot],
    routes: &[Route],
    operator: &str,
) -> Vec<String> {
    let mut works: Vec<String> = Vec::new();
    for depot in depots {
        let own: Vec<&Route> = (routes.iter())
            .filter(|route| route.depot.as_ref() == Some(&depot.name))
            .collect();
        let names = |route: &Route| {
            (route.links()).any(|(name, _)| name.replace("{depot}", &depot.name) == group)
        };
        let serves: Vec<&Route> = (routes.iter())
            .filter(|route| {
                route.is_default()
                    && !(own.iter())
                        .any(|own| own.stage == route.stage && same_filters(own, route, operator))
            })
            .chain(own.iter().copied())
            .filter(|route| names(route))
            .collect();
        for flow in &depot.flows {
            let governs = |kind: &str| {
                kind.is_empty()
                    || kind == flow.flow_type
                    || flow.flow_type.is_empty()
                        && !depot.flows.iter().any(|other| other.flow_type == kind)
            };
            for stage in flow.stages.iter().filter(|stage| !stage.terminal) {
                let here = depot.name == pick.depot && stage.stage == pick.stage;
                // The same stage under another of the flow's bead types.
                if here && flow.name == pick.flow {
                    continue;
                }
                let routed = (serves.iter()).any(|route| {
                    route.stage == stage.stage && route.bead_type.as_deref().is_none_or(governs)
                });
                if stage.group != group && !routed {
                    continue;
                }
                let at = match here {
                    true => format!("{} in {}’s {}", stage.stage, depot.name, flow.name),
                    false => format!("{} in {}", stage.stage, depot.name),
                };
                if !works.contains(&at) {
                    works.push(at);
                }
            }
        }
    }
    works
}

/// What the form says over Save: whom else the change reaches, and the effort
/// that goes with a harness that does not take it. That it works nothing else
/// is said only where every depot's flows and the routes were `read`.
fn reaches(group: &str, also: &[String], read: bool, was: &GroupRuns, is: &GroupRuns) -> String {
    let mut says = match also {
        [] if !read => format!("Every stage that {group} works runs with these settings."),
        [] => format!("{group} works no other stage."),
        also => {
            let also: Vec<&str> = also.iter().map(String::as_str).collect();
            format!("{group} also works {}.", model::build_names(&also))
        }
    };
    if !was.effort.is_empty() && is.effort.is_empty() {
        says.push_str(&format!(" Its effort, {}, is dropped.", was.effort));
    }
    says
}

/// The Selects of the settings, and what is picked in them.
pub(super) struct RunsEdit {
    harness: Picker,
    model: Picker,
    pub(super) picked: Picked,
}

fn harness_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            this.pick_runs(cx, |picked, _, own| {
                // Another harness has other models.
                picked.model = None;
                picked.kind = (value != own).then_some(value);
            })
        },
        w,
        cx,
    )
}

fn model_picker(search: bool, w: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| this.pick_runs(cx, |picked, _, _| picked.model = Some(value)),
        w,
        cx,
    )
}

/// The harness a group of `runs` runs: the one it names, or the yard's
/// default, under which `Providers` lists it.
fn harness_of<'a>(group: &Group, runs: &'a GroupRuns, providers: Option<&'a Providers>) -> &'a str {
    if !runs.kind.is_empty() {
        return &runs.kind;
    }
    (providers.and_then(|providers| group_kind(group, providers)))
        .map_or("", |kind| kind.kind.as_str())
}

impl RunsEdit {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Footplate>) -> Self {
        RunsEdit {
            harness: harness_picker(false, w, cx),
            model: model_picker(false, w, cx),
            picked: Picked::default(),
        }
    }

    pub(super) fn list_open(&self, cx: &App) -> bool {
        self.harness.is_open(cx) || self.model.is_open(cx)
    }

    /// Gives the Selects what they offer of `group`, and what stands in them.
    pub(super) fn sync(
        &mut self,
        group: &Group,
        providers: Option<&Providers>,
        w: &mut Window,
        cx: &mut Context<Footplate>,
    ) {
        let read = GroupRuns::of(group);
        let now = self.picked.over(&read);
        let harness = harness_of(group, &now, providers);
        let kinds = (providers.map(|providers| harnesses(group, providers)))
            .unwrap_or_default()
            .into_iter()
            .map(|kind| {
                let at = format!("build runs harness pick {}", kind.kind);
                Choice::new(kind.kind.clone(), label(kind).to_string(), at)
            })
            .collect();
        self.harness.sync(kinds, harness, harness_picker, w, cx);
        let listed = (providers.into_iter())
            .flat_map(|providers| &providers.kinds)
            .find(|kind| kind.kind == harness)
            .map_or(&[][..], |kind| &kind.models);
        // The model that was read is of the harness that was.
        let own = match now.kind == read.kind {
            true => read.model.as_str(),
            false => "",
        };
        let models = (model_choices(own, listed).into_iter())
            .map(|model| match model.is_empty() {
                true => Choice::new(model, HARNESS_DEFAULT, "build runs model pick default"),
                false => {
                    let at = format!("build runs model pick {model}");
                    Choice::new(model.clone(), model, at)
                }
            })
            .collect();
        self.model.sync(models, &now.model, model_picker, w, cx);
    }
}

impl Footplate {
    /// The group whose settings the picked stage's panel has, as it was read
    /// and as a save would leave it: the agents' that work the stage, where
    /// this window may change them and nobody else is chosen.
    fn runs_now(&self) -> Option<(&Group, GroupRuns, GroupRuns)> {
        let edit = self.build_worker.as_ref()?;
        if !edit.fields.worker.is_empty() && edit.fields.worker != edit.current {
            return None;
        }
        let group = (self.model.as_ref()?.groups()?.iter())
            .find(|group| group.name == edit.current && agent_group(group))?;
        let read = GroupRuns::of(group);
        let now = edit.runs.picked.over(&read);
        Some((group, read, now))
    }

    /// Whether a setting of the group is picked and not saved.
    pub(super) fn runs_changed(&self) -> bool {
        self.runs_now().is_some_and(|(_, read, now)| read != now)
    }

    /// Changes what is picked, given the settings as they stand and the
    /// harness the group was read with. Not while a write is with the yard,
    /// nor over what is typed in another form of the panel; one with nothing
    /// typed shuts.
    fn pick_runs(
        &mut self,
        cx: &mut Context<Self>,
        pick: impl FnOnce(&mut Picked, &GroupRuns, &str),
    ) {
        if self.line_filing || self.build_form_typed(cx).is_some() {
            return;
        }
        let Some((group, read, now)) = self.runs_now() else {
            return;
        };
        let providers = self.model.as_ref().and_then(Model::providers);
        let own = harness_of(group, &read, providers).to_string();
        let Some(edit) = self.build_worker.as_mut() else {
            return;
        };
        let picked = &mut edit.runs.picked;
        pick(picked, &now, &own);
        picked.keep_changes(&read);
        edit.fields.said = None;
        self.build_cmd = None;
        self.build_rename = None;
        self.build_foot_to = true;
        cx.notify();
    }

    /// One session more or fewer at once, and never under 1: a pause is the
    /// group's switch in the Yard view.
    fn step_runs(&mut self, by: i64, cx: &mut Context<Self>) {
        self.pick_runs(cx, |picked, now, _| {
            picked.limit = Some(now.limit.saturating_add(by).max(1));
        });
    }

    /// By what how a group runs is written now, if it can be.
    fn runs_by(&self) -> Option<By> {
        if !self.line_asked() {
            return self.station_cli().map(By::Yardr);
        }
        let model = self.model.as_ref().filter(|_| self.build_writes(true))?;
        (self.client.is_some()).then(|| By::Yard(model.me().to_string()))
    }

    /// Save: one write of what changed, held to the group as it is on
    /// screen. The form stands with its fields off until the answer, and
    /// keeps what was picked where the yard refused it.
    pub(super) fn save_runs(&mut self, cx: &mut Context<Self>) {
        if self.line_held() || !self.runs_changed() {
            return;
        }
        let (Some(by), Some((group, was, is)), Some(edit)) =
            (self.runs_by(), self.runs_now(), &self.build_worker)
        else {
            return;
        };
        if !self
            .worker_stage()
            .is_some_and(|(pick, current)| pick == &edit.pick && current == group.name)
        {
            return;
        }
        let saved = GroupRestore {
            depot: edit.pick.depot.clone(),
            group: group.name.clone(),
            was,
            is,
        };
        self.write_station(
            saved.depot.clone(),
            "Not saved",
            StationForm::Worker,
            move |client| {
                write(client, &by, &saved.group, &saved.was, &saved.is)?;
                Ok(saved.applied())
            },
            cx,
        );
    }

    /// Undo: the settings that stood before the save, where the ones it left
    /// still stand.
    pub(crate) fn undo_runs(&mut self, saved: GroupRestore, cx: &mut Context<Self>) {
        let Some(by) = self.runs_by() else {
            return;
        };
        self.write_station(
            saved.depot.clone(),
            "Couldn’t undo",
            StationForm::None,
            move |client| {
                write(client, &by, &saved.group, &saved.is, &saved.was)?;
                Ok(Notice::done(format!("{} is as it was", saved.group)))
            },
            cx,
        );
    }

    /// The track keeps the saved values while the panel previews a change.
    pub(super) fn track_runs(&self, group: &str) -> Option<String> {
        let group = self
            .model
            .as_ref()?
            .groups()?
            .iter()
            .find(|g| g.name == group && agent_group(g))?;
        let model = match group.config.model.as_str() {
            "" => HARNESS_DEFAULT,
            model => model,
        };
        Some(match group.limit {
            0 => format!("Paused · {model}"),
            n => format!("{n} at once · {model}"),
        })
    }

    /// The settings as rows of the panel's facts, `held` while another form
    /// of the panel or a write holds them. None where the group was not read
    /// or is not this window's to change: what runs it is then one line.
    pub(super) fn runs_facts(
        &self,
        held: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Vec<Div>> {
        let edit = &self.build_worker.as_ref()?.runs;
        let (group, _, now) = self.runs_now()?;
        let providers = self.model.as_ref().and_then(Model::providers);
        let offered = (providers.filter(|_| !self.line_asked()))
            .map_or(0, |providers| harnesses(group, providers).len());
        let kind = harness_of(group, &now, providers);
        let harness = match offered > 1 {
            true => div()
                .debug_selector(|| "build runs harness".into())
                .child(kit_select(&edit.harness).disabled(held))
                .into_any_element(),
            false => {
                let words = (providers.into_iter())
                    .flat_map(|providers| &providers.kinds)
                    .find(|known| known.kind == kind)
                    .map_or(kind, label);
                let words = match words.is_empty() {
                    true => HARNESS_DEFAULT,
                    false => words,
                };
                let row = div()
                    .id("build runs harness words")
                    .child(fact_words("build runs harness words", words.to_string()));
                // Why it is no choice, where it could be one.
                match group.config.has_args() {
                    true => ui::tipped_row(
                        row,
                        "build runs harness words",
                        ui::tip_words(format!(
                            "{} has arguments written for this harness",
                            group.name
                        )),
                    )
                    .into_any_element(),
                    false => row.into_any_element(),
                }
            }
        };
        let model = div()
            .debug_selector(|| "build runs model".into())
            .child(kit_select(&edit.model).disabled(held));
        let step = |at: &'static str, glyph: &'static str| {
            ui::focus_ring(ui::in_row(ui::button_bezel(at, glyph)), palette)
        };
        let at_once = now.limit;
        let limit = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                step("build runs limit less", "\u{2212}")
                    .disabled(held || now.limit <= 1)
                    .on_click(cx.listener(|this, _, _, cx| this.step_runs(-1, cx))),
            )
            .child(
                div()
                    .debug_selector(move || format!("build runs limit {at_once}"))
                    .min_w(px(20.))
                    .flex()
                    .justify_center()
                    .child(match now.limit {
                        0 => "0 (paused)".to_string(),
                        limit => limit.to_string(),
                    }),
            )
            .child(
                step("build runs limit more", "+")
                    .disabled(held || now.limit == i64::MAX)
                    .on_click(cx.listener(|this, _, _, cx| this.step_runs(1, cx))),
            );
        Some(vec![
            fact("Harness", harness, palette),
            fact("Model", model, palette),
            fact("# Agents", limit, palette),
        ])
    }

    /// Under the facts once a setting is picked: what else the group works,
    /// Cancel and Save, and over them why the last save was refused.
    pub(super) fn runs_actions(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let edit = self.build_worker.as_ref()?;
        let (group, read, now) = self.runs_now().filter(|(_, read, now)| read != now)?;
        let model = self.model.as_ref()?;
        let also = also_works(
            &group.name,
            &edit.pick,
            model.depots(),
            model.routes().unwrap_or_default(),
            model.me(),
        );
        let whole =
            model.routes().is_some() && model.depots().iter().all(|depot| depot.error.is_empty());
        let sending = edit.fields.sending;
        Some(
            div()
                .key_context(keys::FORM_CONTEXT)
                .flex()
                .flex_col()
                .gap_2()
                .children(edit.fields.refusal(palette))
                .child(
                    div()
                        .debug_selector(|| "build runs reaches".into())
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(reaches(&group.name, &also, whole, &read, &now)),
                )
                .child(
                    self.clear_of_toast(div())
                        .relative()
                        .children(self.build_foot_in_view())
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(ui::button_bezel("build runs cancel", "Cancel").on_click(
                            cx.listener(|this, _, window, cx| this.build_cancel_worker(window, cx)),
                        ))
                        .child(
                            ui::button_filled(
                                "build runs save",
                                match sending {
                                    true => "Saving…",
                                    false => "Save",
                                },
                            )
                            .disabled(self.line_held() || self.reconnecting())
                            .on_click(cx.listener(|this, _, _, cx| this.save_runs(cx))),
                        ),
                ),
        )
    }
}

#[cfg(debug_assertions)]
impl Footplate {
    /// Poses `build-group`: another model and one more session picked, not
    /// saved. False until the panel has the group to pick them of.
    pub(super) fn shot_runs(&mut self, cx: &mut Context<Self>) -> bool {
        let offered = (self.model.as_ref().and_then(Model::providers)).is_some();
        if !offered || self.runs_now().is_none() {
            return false;
        }
        self.pick_runs(cx, |picked, now, _| {
            picked.model = Some("gpt-5.5".into());
            picked.limit = Some(now.limit + 1);
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn runs(kind: &str, model: &str, effort: &str, limit: i64) -> GroupRuns {
        GroupRuns {
            kind: kind.into(),
            model: model.into(),
            effort: effort.into(),
            limit,
        }
    }

    #[test]
    fn a_save_sets_the_changed_keys_alone_and_an_undo_puts_them_back() {
        let words =
            |words: &[&str]| -> Vec<String> { words.iter().map(|w| w.to_string()).collect() };
        let read = runs("claude", "opus", "max", 1);
        let mut group: Group = serde_json::from_value(json!({
            "name": "reviewers", "runner": "herdr", "limit": 1,
            "config": {"kind": "claude", "model": "opus", "effort": "max"}
        }))
        .unwrap();
        assert!(still_runs(&group, &read));
        group.runner = "peer".into();
        assert!(!still_runs(&group, &read));
        // What is picked, what a save sends and what its undo sends.
        let cases = [
            (Picked::default(), None),
            (
                Picked {
                    limit: Some(3),
                    ..Picked::default()
                },
                Some((
                    (&["--limit", "3"][..], &[][..]),
                    (&["--limit", "1"][..], &[][..]),
                )),
            ),
            (
                Picked {
                    model: Some("sonnet".into()),
                    ..Picked::default()
                },
                Some(((&[], &["model=sonnet"]), (&[], &["model=opus"]))),
            ),
            // The harness's own model is no key at all.
            (
                Picked {
                    model: Some(String::new()),
                    ..Picked::default()
                },
                Some(((&["--unset", "model"], &[]), (&[], &["model=opus"]))),
            ),
            // Another harness takes the model with it, and keeps an effort it
            // takes.
            (
                Picked {
                    kind: Some("codex".into()),
                    ..Picked::default()
                },
                Some((
                    (&["--unset", "model"], &["kind=codex"]),
                    (&[], &["kind=claude", "model=opus"]),
                )),
            ),
            (
                Picked {
                    kind: Some("opencode".into()),
                    model: Some("5".into()),
                    limit: Some(2),
                },
                Some((
                    (
                        &["--limit", "2", "--unset", "effort"],
                        &["kind=opencode", "model=\"5\""],
                    ),
                    (
                        &["--limit", "1"],
                        &["kind=claude", "model=opus", "effort=max"],
                    ),
                )),
            ),
        ];
        for (picked, sends) in cases {
            let now = picked.over(&read);
            let sends = sends.map(|(save, undo)| {
                let two = |(flags, settings): (&[&str], &[&str])| (words(flags), words(settings));
                (two(save), two(undo))
            });
            assert_eq!(
                plan(&read, &now).zip(plan(&now, &read)),
                sends,
                "{picked:?}"
            );
        }
        // A group of the yard's default harness, and one that is paused.
        let read = runs("", "", "", 0);
        let now = Picked {
            kind: Some("codex".into()),
            ..Picked::default()
        }
        .over(&read);
        assert_eq!(
            plan(&now, &read),
            Some((words(&["--unset", "kind"]), vec![]))
        );
        // Stepping back to the original settings releases both values.
        let mut reverted = Picked {
            limit: Some(1),
            model: Some("opus".into()),
            ..Picked::default()
        };
        reverted.keep_changes(&runs("claude", "opus", "", 1));
        let changed = runs("claude", "sonnet", "", 3);
        assert_eq!(reverted.over(&changed), changed);
        // The group is read again under what is picked.
        let picked = Picked {
            limit: Some(2),
            ..Picked::default()
        };
        assert_eq!(
            picked.over(&runs("codex", "gpt-5", "", 4)),
            runs("codex", "gpt-5", "", 2)
        );
    }

    #[test]
    fn a_harness_is_offered_where_it_runs_and_the_group_has_no_arguments() {
        let providers: Providers = serde_json::from_value(json!({"kinds": [
            {"kind": "claude", "in_use": true, "groups": [{"name": "reviewers"}]},
            {"kind": "codex", "installed": true, "signed_in": "ChatGPT"},
            {"kind": "kimi", "installed": true},
            {"kind": "pi", "installed": false},
        ]}))
        .unwrap();
        let offered = |config: serde_json::Value| {
            let group = json!({"name": "reviewers", "runner": "herdr", "config": config});
            let group: Group = serde_json::from_value(group).unwrap();
            (harnesses(&group, &providers).iter())
                .map(|kind| kind.kind.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(offered(json!({})), ["claude", "codex"]);
        assert_eq!(
            offered(json!({"kind": "kimi"})),
            ["claude", "codex", "kimi"]
        );
        assert_eq!(
            offered(json!({"args": ["--permission-mode", "auto"]})),
            ["claude"]
        );
        assert_eq!(offered(json!({"args": []})), ["claude", "codex"]);
    }

    #[test]
    fn a_shared_group_names_what_else_it_works() {
        let pick = BuildPick {
            depot: "yardr".into(),
            flow: "default".into(),
            flow_type: String::new(),
            stage: "review".into(),
        };
        let stage = |name: &str, group: &str| json!({"stage": name, "group": group});
        let depots: Vec<FlowDepot> = serde_json::from_value(json!([
            {"name": "yardr", "flows": [
                {"name": "default", "stages": [stage("new", "builders"), stage("review", "reviewers")]},
                {"name": "default", "type": "task", "stages": [stage("review", "reviewers")]},
                {"name": "hotfix", "type": "bug", "stages": [stage("review", "reviewers")]}]},
            {"name": "jbb", "flows": [
                {"name": "ship", "stages": [stage("check", "checkers"), stage("review", "reviewers"),
                    {"stage": "closed", "group": "reviewers", "terminal": true}]}]},
            {"name": "tools", "flows": [
                {"name": "ship", "stages": [stage("check", "checkers"), stage("review", "own")]},
                {"name": "fixes", "type": "bug", "stages": [stage("mend", "own")]}]},
            {"name": "site", "flows": [
                {"name": "ship", "stages": [stage("check", "checkers"), stage("review", "own")]}]},
        ]))
        .unwrap();
        let routes: Vec<Route> = serde_json::from_value(json!([
            // Its fallback in every depot with no route of its own there.
            {"id": "d", "stage": "check", "group": "checkers", "else": [{"name": "reviewers"}]},
            {"id": "own", "stage": "check", "group": "checkers", "depot": "tools"},
            // A bug has a flow of its own there, so this one takes nothing.
            {"id": "typed", "stage": "review", "group": "reviewers", "depot": "tools", "type": "bug"},
            // One with other filters leaves the default standing, and a bug
            // follows the depot's own flow where it has no other.
            {"id": "urgent", "stage": "check", "group": "checkers", "depot": "site", "label": "urgent"},
            {"id": "bugs", "stage": "review", "group": "reviewers", "depot": "site", "type": "bug"},
        ]))
        .unwrap();
        let also = also_works("reviewers", &pick, &depots, &routes, "jo");
        assert_eq!(
            also,
            [
                "review in yardr’s hotfix",
                "check in jbb",
                "review in jbb",
                "check in site",
                "review in site"
            ]
        );
        let (was, is) = (runs("claude", "", "max", 1), runs("opencode", "", "", 1));
        assert_eq!(
            reaches("reviewers", &also[..3], true, &was, &was),
            "reviewers also works review in yardr’s hotfix, check in jbb and review in jbb."
        );
        assert_eq!(
            reaches("reviewers", &[], true, &was, &is),
            "reviewers works no other stage. Its effort, max, is dropped."
        );
        assert_eq!(
            reaches("reviewers", &[], false, &was, &was),
            "Every stage that reviewers works runs with these settings."
        );
    }
}
