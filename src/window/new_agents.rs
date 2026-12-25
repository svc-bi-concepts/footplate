//! What a new group of agents is asked for, wherever one is made: in Build,
//! for the stage that is picked or added (`build/add.rs`), and on the Agent
//! Groups page (`new_group.rs`). Its harness, model, how many at once, what
//! they may do unasked and their prompt stand filled in, so that a name is
//! all it needs. Nothing of another group's arguments is taken over: they may
//! hold tokens, and would go on the command line.
use std::collections::HashMap;

use gpui::{AnyElement, App, Context, Div, Window, div, prelude::*, px, rems};
use gpui_kit::component::Disableable as _;

use super::Footplate;
use super::agents::{HARNESS_DEFAULT, agent_group, group_kind, model_choices, prompt_words};
use super::depots::harnesses;
use super::ui::{self, Choice, Picker, select as kit_select};
use super::words::capital;
use crate::api::{Group, Providers};
use crate::model::{self, Model};
use crate::setup::{Permission, args_setting, group_setting};
use crate::theme::{Palette, TYPE_BODY};

/// What a group whose agents start with no permission does: its harness asks
/// before each act, in a session nobody watches.
const ASKS: &str = "Asks Each Time";
const ASKS_NOTE: &str = "Stops at each question, and waits until someone answers in its session.";
const NO_PROMPT: &str = "None";

/// Where the settings stand now, with what was said of the form they are of,
/// which a pick lets go of.
pub(crate) type At = fn(&mut Footplate) -> Option<(&mut NewAgents, &mut Option<String>)>;

/// What was picked. The rest stands as it came.
#[derive(Clone, Default)]
struct Picked {
    kind: Option<String>,
    model: Option<String>,
    permission: Option<String>,
    prompt: Option<String>,
    limit: Option<i64>,
}

pub(crate) struct NewAgents {
    at: At,
    harness: Picker,
    model: Picker,
    permission: Picker,
    prompt: Picker,
    picked: Picked,
    /// The group whose harness, model and prompt stand first: the one that
    /// works the stage now.
    like: String,
    /// What each harness lets its agents do, by its kind: `None` while the
    /// yard's yardr is asked for it.
    read: HashMap<String, Option<Vec<Permission>>>,
    /// The harness that is to be asked about.
    unread: Option<String>,
}

/// The settings as they stand.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wanted {
    pub(crate) kind: String,
    pub(crate) label: String,
    pub(crate) model: String,
    pub(crate) prompt: String,
    pub(crate) limit: i64,
    /// None where this window cannot tell what the harness offers.
    permission: Option<Permission>,
}

impl Wanted {
    /// `group add`'s flags for a group of these.
    pub(crate) fn options(&self) -> Vec<String> {
        let mut options: Vec<String> = ["--runner", "herdr", "--limit"].map(String::from).to_vec();
        options.push(self.limit.to_string());
        for (key, value) in [
            ("kind", &self.kind),
            ("model", &self.model),
            ("prompt", &self.prompt),
        ] {
            if !value.is_empty() {
                options.extend(["--set".into(), group_setting(key, value)]);
            }
        }
        if let Some(permission) = self.permission.as_ref().filter(|p| !p.args.is_empty()) {
            options.extend(["--set".into(), args_setting(&permission.args)]);
        }
        options
    }

    /// The same in words, for a yard whose yardmaster is asked for it.
    pub(crate) fn asked<'a>(&self, group: &'a str) -> model::WorkerAsked<'a> {
        model::WorkerAsked::Agents {
            group,
            harness: self.label.clone(),
            model: self.model.clone(),
            limit: self.limit,
            prompt: self.prompt.clone(),
        }
    }
}

fn picker(
    at: At,
    set: fn(&mut Picked, String),
) -> impl FnOnce(bool, &mut Window, &mut Context<Footplate>) -> Picker {
    move |search, window, cx| {
        Picker::new(
            search,
            move |this, value, _, cx| {
                if let Some((agents, said)) = at(this) {
                    set(&mut agents.picked, value);
                    *said = None;
                }
                cx.notify();
            },
            window,
            cx,
        )
    }
}

/// Another harness has models and permissions of its own.
fn set_kind(picked: &mut Picked, kind: String) {
    picked.kind = Some(kind);
    picked.model = None;
    picked.permission = None;
}

fn set_model(picked: &mut Picked, model: String) {
    picked.model = Some(model);
}

fn set_permission(picked: &mut Picked, permission: String) {
    picked.permission = Some(permission);
}

fn set_prompt(picked: &mut Picked, prompt: String) {
    picked.prompt = Some(prompt);
}

/// The harness a group runs on, by its kind: empty where neither the group
/// nor the yard names it.
fn kind_of(group: &Group, providers: Option<&Providers>) -> String {
    match providers.and_then(|providers| group_kind(group, providers)) {
        Some(kind) => kind.kind.clone(),
        None => group.config.kind.clone(),
    }
}

/// The harnesses a new group can run on, each by its kind and its name: the
/// ones that are ready, and what the yard's groups run on already.
fn kinds(model: &Model) -> Vec<(String, String)> {
    let providers = model.providers();
    let mut kinds = harnesses(providers);
    for group in model.groups().unwrap_or_default() {
        let kind = kind_of(group, providers);
        if agent_group(group) && !kind.is_empty() && !kinds.iter().any(|(has, _)| *has == kind) {
            kinds.push((kind.clone(), kind));
        }
    }
    kinds
}

impl NewAgents {
    pub(crate) fn new(at: At, window: &mut Window, cx: &mut Context<Footplate>) -> Self {
        Self {
            at,
            harness: picker(at, set_kind)(false, window, cx),
            model: picker(at, set_model)(false, window, cx),
            permission: picker(at, set_permission)(false, window, cx),
            prompt: picker(at, set_prompt)(false, window, cx),
            picked: Picked::default(),
            like: String::new(),
            read: HashMap::new(),
            unread: None,
        }
    }

    pub(crate) fn list_open(&self, cx: &App) -> bool {
        [&self.harness, &self.model, &self.permission, &self.prompt]
            .iter()
            .any(|picker| picker.is_open(cx))
    }

    /// Whether something was chosen here, and does not stand as it came.
    pub(crate) fn changed(&self) -> bool {
        let Picked {
            kind,
            model,
            permission,
            prompt,
            limit,
        } = &self.picked;
        kind.is_some()
            || model.is_some()
            || permission.is_some()
            || prompt.is_some()
            || limit.is_some()
    }

    fn like<'a>(&self, model: &'a Model) -> Option<&'a Group> {
        (model.groups()?.iter()).find(|group| group.name == self.like && agent_group(group))
    }

    pub(crate) fn now(&self, model: &Model) -> Wanted {
        let kinds = kinds(model);
        let like = self.like(model);
        let own = like.map(|group| kind_of(group, model.providers()));
        let own = own.filter(|kind| !kind.is_empty());
        let first = kinds.first().map(|(kind, _)| kind.clone());
        let kind = (self.picked.kind.clone())
            .or_else(|| own.clone())
            .or(first)
            .unwrap_or_default();
        let config = like.map(|group| &group.config);
        let its = config.filter(|_| own.as_ref() == Some(&kind));
        let label = kinds.into_iter().find(|(known, _)| *known == kind);
        Wanted {
            label: label.map_or_else(|| kind.clone(), |(_, label)| label),
            model: (self.picked.model.clone())
                .or_else(|| its.map(|config| config.model.clone()))
                .unwrap_or_default(),
            prompt: (self.picked.prompt.clone())
                .or_else(|| config.map(|config| config.prompt.clone()))
                .unwrap_or_default(),
            limit: self.picked.limit.unwrap_or(1),
            permission: self.permission(&kind),
            kind,
        }
    }

    /// What the agents may do unasked: the one picked, else what the yard
    /// starts its own crew with. One with no arguments asks each time. None
    /// where it is not known what there is.
    fn permission(&self, kind: &str) -> Option<Permission> {
        let listed = self.read.get(kind)?.as_ref()?;
        let one = match &self.picked.permission {
            Some(picked) => listed.iter().find(|one| one.label == *picked),
            None => listed.iter().find(|one| one.unattended),
        };
        Some(one.cloned().unwrap_or_default())
    }

    /// Whether yardr is being asked what the harness lets its agents do: a
    /// group made meanwhile would ask each time, and no form would say so.
    pub(crate) fn asking(&self, model: &Model) -> bool {
        matches!(self.read.get(&self.now(model).kind), Some(None))
    }

    /// Gives the Selects what they offer and what stands in them, with the
    /// settings of the group `like` first.
    pub(crate) fn sync(
        &mut self,
        model: &Model,
        like: &str,
        window: &mut Window,
        cx: &mut Context<Footplate>,
    ) {
        if self.like != like {
            self.like = like.to_string();
        }
        let now = self.now(model);
        let harnesses = (kinds(model).into_iter())
            .map(|(kind, label)| {
                let at = format!("new agents harness {kind}");
                Choice::new(kind, label, at)
            })
            .collect();
        let at = self.at;
        self.harness
            .sync(harnesses, &now.kind, picker(at, set_kind), window, cx);
        let listed = (model.providers().into_iter())
            .flat_map(|providers| &providers.kinds)
            .find(|kind| kind.kind == now.kind)
            .map_or(&[][..], |kind| &kind.models);
        let models = (model_choices(&now.model, listed).into_iter())
            .map(|model| match model.is_empty() {
                true => Choice::new(model, HARNESS_DEFAULT, "new agents model default"),
                false => {
                    let at = format!("new agents model {model}");
                    Choice::new(model.clone(), model, at)
                }
            })
            .collect();
        self.model
            .sync(models, &now.model, picker(at, set_model), window, cx);
        let listed = self.read.get(&now.kind).cloned().flatten();
        let allowed = (listed.unwrap_or_default().into_iter())
            .map(|one| {
                let at = format!("new agents permission {}", one.label);
                Choice::new(one.label.clone(), capital(&one.label), at)
            })
            .chain([Choice::new("", ASKS, "new agents permission none")])
            .collect();
        let allows = now.permission.map(|one| one.label).unwrap_or_default();
        self.permission
            .sync(allowed, &allows, picker(at, set_permission), window, cx);
        let mut prompts = vec![Choice::new("", NO_PROMPT, "new agents prompt none")];
        for group in (model.groups().unwrap_or_default().iter()).filter(|group| agent_group(group))
        {
            let path = &group.config.prompt;
            if !path.is_empty() && !prompts.iter().any(|has| has.value == *path) {
                let at = format!("new agents prompt {}", group.name);
                let words = format!("{}\u{2019}s", group.name);
                prompts.push(Choice::new(path.clone(), words, at));
            }
        }
        // A prompt no group has any more is said by its file.
        if !prompts.iter().any(|has| has.value == now.prompt) {
            let words = prompt_words(&now.prompt);
            prompts.push(Choice::new(now.prompt.clone(), words, "new agents prompt"));
        }
        self.prompt
            .sync(prompts, &now.prompt, picker(at, set_prompt), window, cx);
        self.unread =
            (!now.kind.is_empty() && !self.read.contains_key(&now.kind)).then(|| now.kind.clone());
    }

    /// A row for each setting, by `row`, which the form draws its rows with;
    /// off where the form is `held`.
    pub(crate) fn rows(
        &self,
        model: &Model,
        held: bool,
        row: impl Fn(&'static str, AnyElement) -> Div,
        palette: Palette,
        cx: &mut Context<Footplate>,
    ) -> Vec<Div> {
        let now = self.now(model);
        let choice = |at: &'static str, picker: &Picker| {
            div()
                .debug_selector(move || at.to_string())
                .child(kit_select(picker).disabled(held))
        };
        let step = |at: &'static str, glyph: &'static str, by: i64| {
            let at_form = self.at;
            ui::focus_ring(ui::in_row(ui::button_bezel(at, glyph)), palette)
                .disabled(held || now.limit.saturating_add(by) < 1)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some((agents, said)) = at_form(this) {
                        let stands = agents.picked.limit.unwrap_or(1);
                        agents.picked.limit = Some(stands.saturating_add(by).max(1));
                        *said = None;
                    }
                    cx.notify();
                }))
        };
        let limit = now.limit;
        let limit = div()
            .flex()
            .items_center()
            .gap_2()
            .child(step("new agents limit less", "\u{2212}", -1))
            .child(
                div()
                    .debug_selector(move || format!("new agents limit {limit}"))
                    .min_w(px(20.))
                    .flex()
                    .justify_center()
                    .child(limit.to_string()),
            )
            .child(step("new agents limit more", "+", 1));
        // The row stands while yardr is asked, so that the form does not grow
        // by it under the pointer.
        let reading = self.asking(model).then(|| {
            div()
                .debug_selector(|| "new agents permission reading".to_string())
                .text_color(palette.faint)
                .child("Reading\u{2026}")
        });
        let permission = now.permission.as_ref().map(|one| {
            let note = match one.args.is_empty() {
                true => ASKS_NOTE.to_string(),
                false => capital(&one.description),
            };
            let note = (!note.is_empty()).then(|| {
                div()
                    .debug_selector(|| "new agents permission note".to_string())
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(note)
            });
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(choice("new agents permission", &self.permission))
                .children(note)
        });
        [
            ("Harness", Some(choice("new agents harness", &self.harness))),
            ("Model", Some(choice("new agents model", &self.model))),
            ("# Agents", Some(limit)),
            ("Permissions", permission.or(reading)),
            ("Prompt", Some(choice("new agents prompt", &self.prompt))),
        ]
        .into_iter()
        .filter_map(|(label, control)| Some(row(label, control?.into_any_element())))
        .collect()
    }
}

impl Footplate {
    /// Asks the yard's yardr, once for each harness that is chosen, what its
    /// agents may do. A yard at an address has none to ask, and its form no
    /// such row: its yardmaster knows.
    pub(crate) fn read_permissions(&mut self, at: At, cx: &mut Context<Self>) {
        let Some(cli) = self.depot_cli() else {
            return;
        };
        let Some((agents, _)) = at(self) else {
            return;
        };
        let Some(kind) = agents.unread.take() else {
            return;
        };
        agents.read.insert(kind.clone(), None);
        let asked = kind.clone();
        self.on_yardr(
            cx,
            move || cli.harness_permissions(&asked),
            move |this, read, cx| {
                if let Some((agents, _)) = at(this) {
                    agents.read.insert(kind, Some(read.unwrap_or_default()));
                    // The first answer makes Build's form a line higher.
                    this.build_foot_to |= agents.read.len() == 1;
                    cx.notify();
                }
            },
        );
    }
}
