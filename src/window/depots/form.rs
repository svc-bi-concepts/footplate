//! What is asked for a depot, over the window as the kit's `Dialog`: Add
//! Depot… makes a folder of this machine one, or clones a repository into the
//! yard's own folder first, and can set its work up as the first run does
//! (`Yardr::init_depot`); Edit… changes the folder, the base, the test
//! command and the flow. yardr replaces a depot's record whole, so an edit
//! goes over the record that was read when it was opened and no other, and
//! its undo ([`put_back`]) over the one it left.

use std::path::{Path, PathBuf};

use gpui::{
    Context, Div, Entity, Focusable as _, PathPromptOptions, WeakEntity, Window, div, prelude::*,
    rems,
};
use gpui_kit::component::{
    Disableable as _,
    dialog::{Dialog, DialogFooter},
    input::{InputEvent, InputState},
};

use super::super::Footplate;
use super::super::build::Stood;
use super::super::chrome::{LeaveStep, fault_line};
use super::super::ui::{
    Choice, Picker, button_bezel, button_filled, input as kit_input, segmented, select,
    set_input_value, setting_note,
};
use super::{DepotUndo, REPOSITORY_S_OWN, flow_of, short_path};
use crate::api::Providers;
use crate::model::{Model, Selected};
use crate::setup::{self, Depot, Yardr};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL};

/// How wide the form stands, and the names of its fields in it, in rems.
pub(crate) const WIDE: f32 = 32.;
const NAMES: f32 = 5.5;

/// The pick that chooses none: no agent yet, or no flow of the yard's.
const NONE: &str = "-";

/// What the form is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// A folder of this machine becomes a depot.
    Folder,
    /// A repository is cloned, and the clone becomes one.
    Clone,
    /// A depot is changed.
    Edit,
}

/// What an edit began from: the depot as it was read, and once yardr has
/// said them the flow it is pointed at and the flows there are.
#[derive(Debug, Clone)]
struct Edited {
    was: Depot,
    flow: Option<Option<String>>,
    flows: Vec<String>,
}

pub(crate) struct DepotForm {
    pub(crate) way: Way,
    edited: Option<Edited>,
    pub(crate) folder: Entity<InputState>,
    pub(crate) url: Entity<InputState>,
    pub(crate) name: Entity<InputState>,
    pub(crate) base: Entity<InputState>,
    pub(crate) test: Entity<InputState>,
    /// The name and the base that were offered for the folder or the address:
    /// the field follows them until something else is typed in it.
    offered: String,
    offered_base: String,
    /// Whether the folder is a plain one, which has no base. None while it
    /// was not looked at.
    plain: Option<bool>,
    picker: Picker,
    /// The harness its agents run, or an edit's flow: [`NONE`] for neither.
    /// None until the person picks: what is offered first stands.
    pub(crate) chosen: Option<String>,
    pub(crate) busy: bool,
    pub(crate) said: Option<String>,
}

/// What came of a save: the depot is as wanted, or part of it is, with why
/// the rest is not.
struct Saved {
    undo: DepotUndo,
    half: Option<String>,
}

/// The harnesses an Add offers to work a depot with, and a new group of agents
/// to run on, those in use first: each by its kind, with its name.
pub(in crate::window) fn harnesses(providers: Option<&Providers>) -> Vec<(String, String)> {
    let kinds = providers.map(|read| read.kinds.as_slice());
    let ready = |in_use: bool| {
        (kinds.unwrap_or_default().iter())
            .filter(move |kind| kind.in_use == in_use)
            .filter(|kind| {
                kind.in_use || kind.installed == Some(true) && !kind.signed_in.is_empty()
            })
    };
    ready(true)
        .chain(ready(false))
        .map(|kind| {
            let label = match kind.label.is_empty() {
                true => &kind.kind,
                false => &kind.label,
            };
            (kind.kind.clone(), label.clone())
        })
        .collect()
}

/// `typed` as a path of this machine: a `~` is the person's home.
fn folder_of(typed: &str, home: Option<&Path>) -> PathBuf {
    let typed = typed.trim();
    match (typed.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_path_buf(),
        (Some(rest), Some(home)) if rest.starts_with('/') => home.join(&rest[1..]),
        _ => PathBuf::from(typed),
    }
}

/// Why no depot can be made of `dir`; none where it is a folder.
fn folder_held(dir: &Path) -> Option<String> {
    if dir.as_os_str().is_empty() {
        return Some("Choose the folder the work is in.".to_string());
    }
    let there = dir.is_absolute() && dir.is_dir();
    (!there).then(|| format!("{} is no folder on this machine.", dir.display()))
}

/// Why a new depot cannot be called `name`.
fn name_held(name: &str, depots: &[Depot]) -> Option<String> {
    if name.is_empty() {
        return Some("Give the depot a name.".to_string());
    }
    if let Some(why) = setup::depot_name_held(name) {
        return Some(why.to_string());
    }
    (depots.iter().any(|depot| depot.name == name))
        .then(|| format!("This yard has a depot called {name} already."))
}

/// What Add is asked to make.
struct Wanted {
    name: String,
    /// The folder, or the address to clone from.
    from: Result<PathBuf, String>,
    base: String,
    test: String,
    harness: Option<String>,
    operator: String,
}

/// Makes the depot, off the window's thread: the one that stands, and why its
/// work could not be set up, where that did not go. yardr would replace a
/// depot of the name whole, so the list is read right before.
fn make(cli: &Yardr, wanted: Wanted) -> Result<(Depot, Option<String>), String> {
    if let Some(why) = name_held(&wanted.name, &cli.depots()?) {
        return Err(why);
    }
    let made = match &wanted.from {
        Ok(dir) => {
            let base = match setup::branch_of(dir, &cli.path) {
                Some(branch) if wanted.base.is_empty() => branch,
                Some(_) => wanted.base.clone(),
                None => String::new(),
            };
            cli.put_depot(&Depot {
                name: wanted.name.clone(),
                path: dir.to_string_lossy().into_owned(),
                base,
                test: wanted.test.clone(),
                ..Depot::default()
            })?
        }
        Err(url) => {
            // A folder of an earlier clone stays when its depot is removed.
            let there = (cli.home.as_ref())
                .map(|home| home.join("depots").join(&wanted.name))
                .filter(|dir| dir.exists());
            if let Some(dir) = there {
                return Err(format!(
                    "There is a folder at {} already. Add that folder, or choose another name.",
                    dir.display()
                ));
            }
            cli.clone_depot(&wanted.name, url, &wanted.test)?
        }
    };
    let unset = (wanted.harness.as_ref())
        .and_then(|harness| cli.init_depot(&made.name, harness, &wanted.operator).err());
    Ok((made, unset))
}

/// Saves `wanted` over `was`, off the window's thread, and points it at
/// `flow`'s second where that is another than its first. Nothing is written
/// over a depot that is no longer as it was read.
fn save(
    cli: &Yardr,
    was: Depot,
    mut wanted: Depot,
    flow: Option<(Option<String>, Option<String>)>,
) -> Result<Saved, String> {
    if cli.depot_now(&was.name)? != was {
        return Err(format!(
            "{} was changed since you opened this. Cancel, and edit it as it is now.",
            was.name
        ));
    }
    let moved = wanted.path != was.path;
    if moved {
        // yardr tells a repository from a plain folder.
        wanted.kind = String::new();
    }
    // A plain folder has no base, and an emptied one is the branch the
    // repository has checked out.
    if moved || !was.is_dir() && wanted.base.is_empty() {
        match setup::branch_of(Path::new(&wanted.path), &cli.path) {
            None => wanted.base = String::new(),
            Some(branch) if wanted.base.is_empty() => wanted.base = branch,
            Some(_) => {}
        }
    }
    let is = match wanted == was {
        true => was.clone(),
        false => cli.put_depot(&wanted)?,
    };
    let flow = flow.filter(|(from, to)| from != to);
    let pointed = match &flow {
        Some((_, to)) => cli.point_depot(&was.name, "", to.as_deref()),
        None => Ok(()),
    };
    match pointed {
        Ok(()) => Ok(Saved {
            undo: DepotUndo { was, is, flow },
            half: None,
        }),
        Err(why) if is == was => Err(why),
        Err(why) => Ok(Saved {
            undo: DepotUndo {
                was,
                is,
                flow: None,
            },
            half: Some(format!("The rest is saved, but not the flow: {why}")),
        }),
    }
}

/// Puts a save back, where the depot is still as that left it.
pub(super) fn put_back(cli: &Yardr, undo: &DepotUndo) -> Result<(), String> {
    let name = &undo.is.name;
    let moved = match &undo.flow {
        Some((_, to)) => cli.depot_pointer(name, "")? != *to,
        None => false,
    };
    if moved || cli.depot_now(name)? != undo.is {
        return Err(format!("{name} was changed since."));
    }
    if let Some((from, _)) = &undo.flow {
        cli.point_depot(name, "", from.as_deref())?;
    }
    if undo.was != undo.is {
        cli.put_depot(&undo.was)?;
    }
    Ok(())
}

fn picker(search: bool, window: &mut Window, cx: &mut Context<Footplate>) -> Picker {
    Picker::new(
        search,
        |this, value, _, cx| {
            if let Some(form) = this.depots.form.as_mut().filter(|form| !form.busy) {
                form.chosen = Some(value);
                form.said = None;
                cx.notify();
            }
        },
        window,
        cx,
    )
}

impl DepotForm {
    /// What the picker offers, and the one that stands chosen.
    fn choices(&self, model: Option<&Model>) -> (Vec<Choice>, String) {
        let none = |words: &'static str| Choice::new(NONE, words, "depot pick none");
        let Some(edited) = &self.edited else {
            let offered = harnesses(model.and_then(Model::providers));
            let first = (offered.first()).map_or(NONE.to_string(), |(kind, _)| kind.clone());
            let choices = (offered.into_iter())
                .map(|(kind, label)| {
                    let selector = format!("depot pick {kind}");
                    Choice::new(kind, label, selector)
                })
                .chain([none("Nobody Yet")])
                .collect();
            return (choices, self.chosen.clone().unwrap_or(first));
        };
        let Some(pointed) = &edited.flow else {
            return (Vec::new(), String::new());
        };
        // With no flow of the yard's a repository goes by its own, unless
        // the yard found none there.
        let told = model.and_then(|model| model.depot(&edited.was.name));
        let bare = pointed.is_none() && told.is_some() && flow_of(told).is_none();
        // A flow of the repository it is pointed at is none of the yard's.
        let own = pointed.iter().filter(|flow| !edited.flows.contains(flow));
        let choices = (edited.flows.iter().chain(own))
            .map(|flow| Choice::new(flow.clone(), flow.clone(), format!("depot pick {flow}")))
            .chain([none(match edited.was.is_dir() || bare {
                true => "None",
                false => REPOSITORY_S_OWN,
            })])
            .collect();
        let stands = pointed.clone().unwrap_or(NONE.to_string());
        (choices, self.chosen.clone().unwrap_or(stands))
    }

    /// Whether the yardr's answers an edit waits for are here.
    fn read(&self) -> bool {
        (self.edited.as_ref()).is_none_or(|edited| edited.flow.is_some())
    }
}

impl Footplate {
    /// Add Depot…: the form stands over the page, or over Lines, at a folder
    /// of this machine.
    pub(crate) fn new_depot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.adds_depots() {
            self.stand_depot_form(None, window, cx);
        }
    }

    /// Edit…: the form stands with the depot as it was read, and asks yardr
    /// for the flow it is pointed at and the flows there are.
    pub(crate) fn edit_depot(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(depot), Some(cli)) = (self.depot_read(name).cloned(), self.depot_cli()) else {
            return;
        };
        if !self.adds_depots() || self.depots.removing.is_some() {
            return;
        }
        self.stand_depot_form(Some(depot.clone()), window, cx);
        self.agents_band = Some(name.to_string());
        let asked = name.to_string();
        self.on_yardr(
            cx,
            move || Ok::<_, String>((cli.depot_pointer(&asked, "")?, cli.flows()?)),
            move |this, read, cx| {
                let form = this.depots.form.as_mut();
                let Some((form, edited)) =
                    form.and_then(|form| Some((&mut form.said, form.edited.as_mut()?)))
                else {
                    return;
                };
                if edited.was.name != depot.name {
                    return;
                }
                match read {
                    Ok((pointed, flows)) => {
                        edited.flow = Some(pointed);
                        edited.flows = (flows.into_iter())
                            .filter(|flow| flow.source == "store")
                            .map(|flow| flow.name)
                            .collect();
                    }
                    Err(why) => *form = Some(why),
                }
                cx.notify();
            },
        );
    }

    pub(crate) fn stand_depot_form(
        &mut self,
        depot: Option<Depot>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.next_act();
        self.drop_removals();
        self.shut_go_to(window, cx);
        let home = self.means.machine.home.clone();
        let was = depot.clone().unwrap_or_default();
        let mut field = |value: String, holds: &'static str| {
            cx.new(|cx| {
                let mut input = InputState::new(window, cx).placeholder(holds);
                input.set_value(value, window, cx);
                input
            })
        };
        let folder = field(short_path(&was.path, home.as_deref()), "~/Projects/web");
        let url = field(String::new(), "https://github.com/acme/web.git");
        let name = field(was.name.clone(), "");
        let base = field(was.base.clone(), "The branch it has checked out");
        let test = field(was.test.clone(), "Optional, like make check");
        for input in [&folder, &url, &name, &base, &test] {
            cx.subscribe_in(
                input,
                window,
                |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.save_depot(window, cx),
                    InputEvent::Change => this.depot_typed(input, cx),
                    InputEvent::Blur => {
                        let folder = this.depots.form.as_ref().map(|form| form.folder.clone());
                        if folder.as_ref() == Some(input) {
                            this.look_at_folder(cx);
                        }
                    }
                    _ => {}
                },
            )
            .detach();
        }
        let picker = picker(false, window, cx);
        self.depots.form_back = window.focused(cx);
        window.focus(&folder.focus_handle(cx), cx);
        self.depots.form = Some(DepotForm {
            way: match depot {
                Some(_) => Way::Edit,
                None => Way::Folder,
            },
            plain: depot.as_ref().map(Depot::is_dir),
            edited: depot.map(|was| Edited {
                was,
                flow: None,
                flows: Vec::new(),
            }),
            folder,
            url,
            name,
            base,
            test,
            offered: String::new(),
            offered_base: String::new(),
            picker,
            chosen: None,
            busy: false,
            said: None,
        });
        cx.notify();
    }

    /// Cancel, or Esc: the form shuts, and what was typed goes with it. A
    /// depot that is on its way is not recalled: the page says that it is
    /// being added, and the window what came of it.
    pub(crate) fn leave_depot_form(&mut self, cx: &mut Context<Self>) {
        self.depots.form = None;
        cx.notify();
    }

    /// The other way to add one. What is typed of the name stays.
    fn depot_way(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.depots.form.as_mut().filter(|form| !form.busy) else {
            return;
        };
        if form.way == way {
            return;
        }
        form.way = way;
        form.said = None;
        let field = match way {
            Way::Clone => form.url.clone(),
            _ => form.folder.clone(),
        };
        window.focus(&field.focus_handle(cx), cx);
        self.depot_typed(&field, cx);
    }

    /// The folder or the address offers the depot's name, while no other is
    /// typed. A folder that is typed anew is looked at once the field is
    /// left.
    fn depot_typed(&mut self, input: &Entity<InputState>, cx: &mut Context<Self>) {
        cx.notify();
        let home = self.means.machine.home.clone();
        let handle = self.handle;
        let Some(form) = self.depots.form.as_mut() else {
            return;
        };
        form.said = None;
        let typed = input.read(cx).value().to_string();
        let offer = if *input == form.url {
            setup::clone_name(&typed)
        } else if *input == form.folder {
            if form.way != Way::Edit {
                form.plain = None;
            }
            setup::depot_name(&folder_of(&typed, home.as_deref()))
        } else {
            return;
        };
        let stands = form.name.read(cx).value().to_string();
        if form.way != Way::Edit && stands == form.offered && offer != stands {
            form.offered = offer.clone();
            set_input_value(handle, &form.name.clone(), offer, cx);
        }
    }

    /// Choose…: the system is asked for a folder.
    fn choose_depot_folder(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |this, cx| this.depot_folder_is(&dir, cx))
                .ok();
        })
        .detach();
    }

    pub(crate) fn depot_folder_is(&mut self, dir: &Path, cx: &mut Context<Self>) {
        let text = short_path(&dir.to_string_lossy(), self.means.machine.home.as_deref());
        let Some(folder) = self.depots.form.as_ref().map(|form| form.folder.clone()) else {
            return;
        };
        // The field says nothing of words that are put in it.
        set_input_value(self.handle, &folder, text, cx);
        self.depot_typed(&folder, cx);
        self.look_at_folder(cx);
    }

    /// Looks whether the folder is a repository, off the window's thread, and
    /// offers the branch it has checked out as the base.
    fn look_at_folder(&mut self, cx: &mut Context<Self>) {
        let Some(cli) = self.depot_cli() else {
            return;
        };
        let home = self.means.machine.home.clone();
        let Some(form) = self.depots.form.as_ref() else {
            return;
        };
        let dir = folder_of(&form.folder.read(cx).value(), home.as_deref());
        if folder_held(&dir).is_some() {
            return;
        }
        let looked = dir.clone();
        self.on_yardr(
            cx,
            move || setup::branch_of(&looked, &cli.path),
            move |this, branch, cx| {
                let handle = this.handle;
                let Some(form) = this.depots.form.as_mut() else {
                    return;
                };
                // Another folder was typed since.
                if folder_of(&form.folder.read(cx).value(), home.as_deref()) != dir {
                    return;
                }
                form.plain = Some(branch.is_none());
                let was = (form.edited.as_ref())
                    .filter(|edited| Path::new(&edited.was.path) == dir)
                    .map(|edited| edited.was.base.clone());
                let offer = was.or(branch).unwrap_or_default();
                let stands = form.base.read(cx).value().to_string();
                let kept = (form.edited.as_ref()).map(|edited| edited.was.base.clone());
                if stands == form.offered_base || Some(&stands) == kept.as_ref() {
                    form.offered_base = offer.clone();
                    let base = form.base.clone();
                    set_input_value(handle, &base, offer, cx);
                }
                cx.notify();
            },
        );
    }

    /// The form's button, and Enter in a field.
    pub(crate) fn save_depot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        let home = self.means.machine.home.clone();
        let read = self.depots.read.clone().unwrap_or_default();
        let model = self.model.as_ref();
        let operator = model.map(|m| m.me().to_string()).unwrap_or_default();
        let writes = self.changes_depots();
        let cli = self.depot_cli();
        let Some(form) = (self.depots.form.as_ref()).filter(|form| !form.busy && form.read())
        else {
            return;
        };
        let typed = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let (_, chosen) = form.choices(self.model.as_ref());
        let chosen = Some(chosen).filter(|chosen| chosen != NONE);
        let name = typed(&form.name);
        let dir = folder_of(&typed(&form.folder), home.as_deref());
        let url = typed(&form.url);
        let held = match form.way {
            Way::Folder => folder_held(&dir).or_else(|| name_held(&name, &read)),
            Way::Clone if url.is_empty() => {
                Some("Paste the address the repository is cloned from.".to_string())
            }
            Way::Clone => name_held(&name, &read),
            Way::Edit => folder_held(&dir),
        };
        let held = held.or_else(|| {
            (!writes).then(|| "The yard does not answer now. Try again once it does.".to_string())
        });
        let (Some(cli), None) = (cli, &held) else {
            if let Some(form) = self.depots.form.as_mut() {
                form.said = held;
            }
            return cx.notify();
        };
        let (base, test) = (typed(&form.base), typed(&form.test));
        let (way, edited) = (form.way, form.edited.clone());
        if let Some(form) = self.depots.form.as_mut() {
            form.busy = true;
            form.said = None;
        }
        if let Some(Edited { was, flow, .. }) = edited {
            let wanted = Depot {
                name: was.name.clone(),
                path: dir.to_string_lossy().into_owned(),
                kind: was.kind.clone(),
                base: match form_is_plain(self, &was, &dir) {
                    true => String::new(),
                    false => base,
                },
                test,
            };
            let flow = flow.map(|from| (from, chosen));
            return self.on_yardr(
                cx,
                move || save(&cli, was, wanted, flow),
                |this, saved, cx| this.depot_answered(saved, cx),
            );
        }
        let wanted = Wanted {
            name: name.clone(),
            from: match way {
                Way::Clone => Err(url),
                _ => Ok(dir),
            },
            base,
            test,
            harness: chosen,
            operator,
        };
        self.depots.adding = Some(name.clone());
        let from = self.lines_listed().then(|| self.stood()).flatten();
        self.on_yardr(
            cx,
            move || make(&cli, wanted),
            move |this, made, cx| this.depot_added(&name, from, made, cx),
        );
    }

    /// What came of an edit: the form shuts over one that went, and else says
    /// why, with what is typed in it as it was.
    fn depot_answered(&mut self, saved: Result<Saved, String>, cx: &mut Context<Self>) {
        self.reread_depots(cx);
        let saved = match saved {
            Ok(saved) => saved,
            Err(why) => {
                match self.depots.form.as_mut() {
                    Some(form) => {
                        form.busy = false;
                        form.said = Some(why);
                    }
                    None => self.notice(format!("Not saved: {why}"), cx),
                }
                return cx.notify();
            }
        };
        let unchanged = saved.undo.was == saved.undo.is && saved.undo.flow.is_none();
        if let Some(why) = saved.half {
            // What is saved can come back; the flow is asked for again.
            if let Some(form) = self.depots.form.as_mut() {
                form.busy = false;
                form.said = Some(why);
                if let Some(edited) = form.edited.as_mut() {
                    edited.was = saved.undo.is.clone();
                }
            } else {
                self.notice(why, cx);
            }
            self.depots.undo = Some(saved.undo);
            return cx.notify();
        }
        self.depots.form = None;
        if !unchanged {
            self.depot_saved(saved.undo, cx);
        }
        cx.notify();
    }

    /// What came of an Add. One made in Lines (`from` is where the person
    /// stood there) opens its page there.
    fn depot_added(
        &mut self,
        name: &str,
        from: Option<Stood>,
        made: Result<(Depot, Option<String>), String>,
        cx: &mut Context<Self>,
    ) {
        self.depots.adding = None;
        self.reread_depots(cx);
        // The one that asked for it, and not another opened since.
        let form = (self.depots.form.as_mut()).filter(|form| form.busy && form.edited.is_none());
        match (made, form) {
            (Err(why), Some(form)) => {
                form.busy = false;
                form.said = Some(why);
            }
            (Err(why), None) => self.notice(format!("{name} was not added: {why}"), cx),
            (Ok((depot, unset)), form) => {
                if form.is_some() {
                    self.depots.form = None;
                }
                match from {
                    // Beads wait for it, over which it was asked for.
                    _ if self.assign_depot_made(&depot.name, cx) => {}
                    Some(from) => {
                        let open = Selected::Line(depot.name.clone());
                        self.open_line_in(self.session, Some(open), Some(from), cx);
                    }
                    None => {
                        self.agents_band = Some(depot.name.clone());
                        self.agents_group_scroll_to = Some(depot.name.clone());
                    }
                }
                match unset {
                    None => self.done(format!("{} added", depot.name), cx),
                    Some(why) => self.notice(
                        format!("{} is added, but its work is not set up: {why}", depot.name),
                        cx,
                    ),
                }
            }
        }
        cx.notify();
    }

    /// The keys are the form's while it stands, and go back where they were
    /// once it has shut; its picker is told what it offers. Called at the
    /// start of each frame.
    pub(crate) fn sync_depot_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.depots.form.is_none() {
            if let Some(back) = self.depots.form_back.take() {
                let there = self.focus.contains(&back, window);
                window.focus(if there { &back } else { &self.focus }, cx);
            }
            return;
        }
        let model = self.model.as_ref();
        let line = self.line.focus_handle(cx);
        if let Some(form) = self.depots.form.as_mut() {
            let (choices, chosen) = form.choices(model);
            form.picker.sync(choices, &chosen, picker, window, cx);
            let lost = window.focused(cx).is_none()
                || self.focus.is_focused(window)
                || line.is_focused(window);
            if lost && self.about.is_none() && self.feedback.is_none() {
                let first = match form.way {
                    Way::Clone => &form.url,
                    _ => &form.folder,
                };
                window.focus(&first.focus_handle(cx), cx);
            }
        }
    }

    pub(crate) fn depot_dialog(
        &self,
        dialog: Dialog,
        form: &DepotForm,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
    ) -> Dialog {
        let field = |selector: &'static str, input: &Entity<InputState>, off: bool| {
            div()
                .flex_1()
                .min_w_0()
                .debug_selector(move || selector.to_string())
                .child(kit_input(input).disabled(off || form.busy))
        };
        let ways = form.edited.is_none().then(|| {
            let weak = weak.clone();
            div().flex().child(segmented(
                "depot ways",
                &[
                    ("depot way folder", "On This Machine", None),
                    ("depot way clone", "Clone a Repository", None),
                ],
                usize::from(form.way == Way::Clone),
                move |at, window, cx| {
                    let way = [Way::Folder, Way::Clone][*at];
                    let _ = weak.update(cx, |this, cx| this.depot_way(way, window, cx));
                },
            ))
        });
        let choose = weak.clone();
        let from = match form.way {
            Way::Clone => named("Address", field("depot url", &form.url, false)),
            _ => named("Folder", field("depot folder", &form.folder, false)).child(
                button_bezel("depot choose", "Choose…")
                    .disabled(form.busy)
                    .on_click(move |_, _, cx| {
                        let _ = choose.update(cx, |this, cx| this.choose_depot_folder(cx));
                    }),
            ),
        };
        // An edit's name is what its beads, routes and flow go by.
        let name =
            (form.edited.is_none()).then(|| named("Name", field("depot name", &form.name, false)));
        let plain = form.plain == Some(true);
        let base = (form.way != Way::Clone).then(|| match plain {
            true => named(
                "Base",
                div()
                    .debug_selector(|| "depot base plain".to_string())
                    .text_color(palette.faint)
                    .child("None: not a repository"),
            )
            .min_h(rems(1.75)),
            false => named("Base", field("depot base", &form.base, false)),
        });
        let test = named("Test", field("depot test", &form.test, false));
        let picked = named(
            match form.edited {
                Some(_) => "Flow",
                None => "Worked By",
            },
            div()
                .flex_1()
                .min_w_0()
                .debug_selector(|| "depot pick".to_string())
                .child(select(&form.picker).disabled(form.busy || !form.read())),
        );
        let (_, chosen) = form.choices(self.model.as_ref());
        let note = match form.edited {
            Some(_) => None,
            None if chosen == NONE => Some("Nothing is worked in it until it has a flow."),
            None => {
                Some("It gets the standard flow and agents of its own. Your files are not changed.")
            }
        };
        let body = div()
            .debug_selector(|| "depot form".to_string())
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .pt_1()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.text)
            .children(ways)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(from)
                    .children(name)
                    .children(base)
                    .child(test)
                    .child(picked),
            )
            .children(note.map(|note| setting_note("depot note", note, palette)))
            .children(
                (form.said.as_ref()).map(|said| fault_line("depot said", said.clone(), palette)),
            );
        let (title, act) = match (&form.edited, form.way, form.busy) {
            (Some(edited), _, busy) => (
                format!("Edit {}", edited.was.name),
                if busy { "Saving…" } else { "Save" },
            ),
            (None, Way::Clone, true) => ("Add Depot".to_string(), "Cloning…"),
            (None, _, true) => ("Add Depot".to_string(), "Adding…"),
            (None, _, false) => ("Add Depot".to_string(), "Add Depot"),
        };
        let (submit, cancel) = (weak.clone(), weak.clone());
        dialog
            .w(rems(WIDE).to_pixels(window.rem_size()))
            .title(title)
            .close_button(false)
            .overlay_closable(false)
            .keyboard(true)
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.perform_leave(LeaveStep::DepotForm, window, cx)
                });
            })
            .child(body)
            .footer(
                DialogFooter::new()
                    .child(
                        button_bezel("depot cancel", if form.busy { "Close" } else { "Cancel" })
                            .on_click(move |_, window, cx| {
                                let _ = cancel.update(cx, |this, cx| {
                                    this.perform_leave(LeaveStep::DepotForm, window, cx)
                                });
                            }),
                    )
                    .child(
                        button_filled("depot save", act)
                            .disabled(form.busy || !form.read())
                            .on_click(move |_, window, cx| {
                                let _ = submit.update(cx, |this, cx| this.save_depot(window, cx));
                            }),
                    ),
            )
    }
}

/// Whether the depot an edit leaves is a plain folder, as far as the form
/// knows: the folder it had is what it was.
fn form_is_plain(this: &Footplate, was: &Depot, dir: &Path) -> bool {
    match Path::new(&was.path) == dir {
        true => was.is_dir(),
        false => (this.depots.form.as_ref()).is_some_and(|form| form.plain == Some(true)),
    }
}

/// A row of the form: the field's name, and the field.
pub(crate) fn named(label: &'static str, control: Div) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_LABEL))
        .child(div().w(rems(NAMES)).flex_none().child(label))
        .child(control)
}
