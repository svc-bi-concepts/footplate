//! Settings owns installation. Only the active rail view starts a process.
use super::{
    Footplate,
    agents::{CONFIRM_TALL, Question, confirm_popover, kit_hang},
    chrome::{fault_line, field_row, setting_help, under_row},
    metrics::ROW_LAMP,
    ui::{button_bezel, button_filled, group, group_row, in_row, section_label, switch, tip_words},
};
use crate::{
    plugins::{self, Entry, Plugin},
    theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META},
};
use gpui::{
    Context, Div, FontWeight, PathPromptOptions, SharedString, Stateful, div, prelude::*, px, rems,
};
use gpui_kit::component::Disableable as _;
use std::{path::PathBuf, sync::Arc};

#[derive(Default)]
pub(super) struct Manager {
    catalog: Option<Vec<Entry>>,
    local: Option<(Entry, PathBuf)>,
    pub(super) removing: Option<String>,
    busy: Option<&'static str>,
    pub(super) error: Option<String>,
    /// What `error` kept from being done, plainly; the list's reading where
    /// nobody said.
    fault: Option<&'static str>,
    // Opening Settings shuts the worker and resets the pane. Keep the
    // last refusal with its installed version until a frame succeeds.
    refusals: Vec<(Arc<Plugin>, String)>,
}
impl Manager {
    pub(super) fn refusal(&mut self, plugin: &Arc<Plugin>, why: Option<&str>) {
        self.refusals.retain(|(p, _)| p != plugin);
        if let Some(why) = why {
            self.refusals.push((plugin.clone(), why.to_owned()));
        }
    }
}

/// The catalog could not be read, which is what most often goes wrong.
const NOT_LISTED: &str = "Could not check for updates.";

enum Action {
    Check,
    Inspect(PathBuf),
    Install(Box<Entry>, Option<PathBuf>),
    Change(Arc<Plugin>, Option<bool>),
}
enum Done {
    Catalog(Vec<Entry>),
    Preview(Box<Entry>, PathBuf),
    Changed(String),
}
impl Action {
    fn run(self) -> plugins::Result<Done> {
        Ok(match self {
            Self::Check => Done::Catalog(plugins::available()?),
            Self::Inspect(path) => Done::Preview(Box::new(plugins::inspect(&path)?), path),
            Self::Install(entry, path) => {
                plugins::install(&entry, path.as_deref())?;
                Done::Changed(entry.view.id)
            }
            Self::Change(plugin, on) => {
                plugin.change(on)?;
                Done::Changed(plugin.id.clone())
            }
        })
    }
}

impl Footplate {
    pub(super) fn cancel_remove(&mut self, cx: &mut Context<Self>) {
        self.plugins.removing = None;
        cx.notify();
    }

    pub(super) fn check_plugins(&mut self, cx: &mut Context<Self>) {
        self.plugin_action(Action::Check, cx);
    }
    fn plugin_action(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.plugins.busy.is_some() {
            return;
        }
        self.plugins.busy = Some(match action {
            Action::Check => "Checking for updates…",
            Action::Inspect(_) => "Checking signature…",
            Action::Install(..) => "Verifying and installing…",
            Action::Change(..) => "Saving changes…",
        });
        self.plugins.fault = Some(match action {
            Action::Check => NOT_LISTED,
            Action::Inspect(_) => "Could not read this file as a view.",
            Action::Install(..) => "Could not install the view.",
            Action::Change(..) => "Could not save the change.",
        });
        self.plugins.removing = None;
        self.plugins.error = None;
        self.plugins.local = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (result, installed) = cx
                .background_executor()
                .spawn(async move {
                    (
                        action.run().map_err(|e| e.to_string()),
                        plugins::installed(),
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                if this
                    .panel
                    .plugin
                    .as_ref()
                    .is_some_and(|p| !installed.contains(p))
                {
                    this.panel.leave();
                }
                this.installed = installed;
                let state = &mut this.plugins;
                state.refusals.retain(|(p, _)| {
                    this.installed
                        .iter()
                        .all(|other| other.id != p.id || other == p)
                });
                state.busy = None;
                match result {
                    Ok(Done::Catalog(list)) => state.catalog = Some(list),
                    Ok(Done::Preview(e, path)) => state.local = Some((*e, path)),
                    Ok(Done::Changed(id)) => state.refusals.retain(|(p, _)| p.id != id),
                    Err(why) => state.error = Some(why),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick_plugin(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Review".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = chosen.await
                && let Some(path) = paths.pop()
            {
                this.update(cx, |this, cx| this.plugin_action(Action::Inspect(path), cx))
                    .ok();
            }
        })
        .detach();
    }

    pub(super) fn plugin_settings(
        &self,
        stacked: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let state = &self.plugins;
        let busy = state.busy.is_some();
        let signer = if cfg!(debug_assertions) && option_env!("FOOTPLATE_DEMO_PLUGIN_KEY").is_some()
        {
            "Local catalog · Signed with a test key"
        } else {
            "Signed by yardr"
        };
        let offers: Vec<_> = state
            .catalog
            .iter()
            .flatten()
            .filter(|e| {
                self.installed
                    .iter()
                    .all(|p| p.id != e.view.id || e.view.newer_than(p))
            })
            .collect();
        // One line says who signs the views and how the list stands.
        let stands = match state.busy {
            Some(message) => Some(message),
            None if state.catalog.is_none() || state.error.is_some() || state.local.is_some() => {
                None
            }
            None if !offers.is_empty() => None,
            None if self.installed.is_empty() => Some("No views available for this computer"),
            None => Some("All views are up to date"),
        };
        let line = match stands {
            Some(stands) => format!("{signer} · {stands}"),
            None => signer.to_string(),
        };
        let acts = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                button_bezel("check-plugins", "Check for Updates")
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| this.check_plugins(cx))),
            )
            .child(
                button_bezel("pick-plugin", "Install from File…")
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| this.pick_plugin(cx))),
            );
        let mut top = group("settings group views", palette).child(field_row(
            "setting views",
            "Lines views",
            Some(setting_help("plugins state", line, palette)),
            acts,
            (true, stacked),
            palette,
        ));
        // What went wrong, plainly, then what was said of it, as it came.
        if let Some(why) = &state.error {
            top = top.child(under_row(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(fault_line(
                        "plugins fault",
                        state.fault.unwrap_or(NOT_LISTED),
                        palette,
                    ))
                    .child(
                        div()
                            .debug_selector(|| "plugins error".to_string())
                            .pl(px(ROW_LAMP + 8.))
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child(why.clone()),
                    ),
            ));
        }
        // A broken signature can also take the row out of the next
        // listing. Keep its last trusted label with the reason.
        for (plugin, why) in &state.refusals {
            if !self.installed.contains(plugin) {
                top = top.child(under_row(fault_line(
                    &format!("missing view {}", plugin.id),
                    format!("{} · {why}", plugin.label),
                    palette,
                )));
            }
        }
        let mut rows = vec![top];
        if let Some((entry, path)) = &state.local {
            let row = self.offer_plugin(entry, Some(path.clone()), true, stacked, palette, cx);
            rows.push(headed("from file", "From File", vec![row], palette));
        }
        if !self.installed.is_empty() {
            let installed = self
                .installed
                .iter()
                .enumerate()
                .map(|(at, plugin)| self.installed_plugin(plugin, at == 0, stacked, palette, cx))
                .collect();
            rows.push(headed("installed", "Installed", installed, palette));
        }
        if !offers.is_empty() {
            let offers = offers
                .into_iter()
                .enumerate()
                .map(|(at, entry)| self.offer_plugin(entry, None, at == 0, stacked, palette, cx))
                .collect();
            rows.push(headed("available", "Available", offers, palette));
        }
        rows
    }

    /// One installed view: what it is and what it may do, whether Lines has
    /// it, and the way to take it off this computer; with why it was not
    /// drawn, where it was not.
    fn installed_plugin(
        &self,
        plugin: &Arc<Plugin>,
        first: bool,
        stacked: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let state = &self.plugins;
        let busy = state.busy.is_some();
        let p = plugin.clone();
        let id = p.id.clone();
        let toggle = p.clone();
        let remove = format!("remove {id}");
        let confirm = (state.removing.as_ref() == Some(&id)).then(|| {
            let plugin = p.clone();
            confirm_popover(
                Question::new(
                    format!("remove view {id}"),
                    format!("Remove {} from this computer?", p.label),
                    self.panel_spots.hang(&remove, CONFIRM_TALL),
                ),
                "remove",
                "Remove",
                true,
                palette,
                cx,
                Self::cancel_remove,
                move |this, cx| this.plugin_action(Action::Change(plugin.clone(), None), cx),
            )
        });
        let button = in_row(button_bezel(remove.clone(), "Remove…"))
            .disabled(busy)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.plugins.removing = Some(id.clone());
                cx.notify();
            }));
        let on = p.enabled;
        let acts = div()
            .flex()
            .items_center()
            .gap_3()
            .child(kit_hang(
                div().relative().child(button),
                remove,
                &self.panel_spots,
                confirm,
            ))
            .child(switch(
                &format!("view {}", p.id),
                on,
                Some(tip_words(format!("Show {} below Lines", p.label))),
                cx.listener(move |this, _: &bool, window, cx| {
                    window.focus(&this.focus, cx);
                    this.plugin_action(Action::Change(toggle.clone(), Some(!on)), cx)
                }),
            ));
        let refusal = state.refusals.iter().find(|(view, _)| view == &p);
        let said = match (refusal, plugins::supported()) {
            (Some((_, why)), _) => Some(fault_line(
                &format!("view refusal {}", p.id),
                why.clone(),
                palette,
            )),
            (None, Err(why)) => Some(quiet(why, palette)),
            (None, Ok(())) => None,
        };
        let words = details(&p.entry, p.version.to_string(), palette).children(said);
        view_row(
            &format!("view {}", p.id),
            words,
            acts,
            first,
            stacked,
            palette,
        )
    }

    /// One view the catalog or a file offers, and what takes it.
    fn offer_plugin(
        &self,
        e: &Entry,
        path: Option<PathBuf>,
        first: bool,
        stacked: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let old = self.installed.iter().find(|p| p.id == e.view.id);
        let allowed = old.is_none_or(|p| e.view.newer_than(p));
        let label = match old {
            Some(_) => "Update",
            None => "Install",
        };
        let entry = e.clone();
        let local = path.is_some();
        let size = if e.size < 1024 * 1024 {
            format!("{} KiB", e.size.div_ceil(1024))
        } else {
            format!("{:.1} MiB", e.size as f64 / 1048576.)
        };
        // A file is picked for the one thing, so its act is the page's; what
        // the catalog offers waits until it is wanted.
        let id = format!("install {} {local}", entry.view.id);
        let take = match local {
            true => button_filled(id, label),
            false => button_bezel(id, label),
        };
        let acts =
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(!allowed, |el| {
                    el.child(quiet("Already installed or newer", palette))
                })
                .when(local, |el| {
                    el.child(
                        in_row(button_bezel("cancel-local", "Cancel")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.plugins.local = None;
                                cx.notify();
                            },
                        )),
                    )
                })
                .when(allowed, |el| {
                    el.child(in_row(take).disabled(self.plugins.busy.is_some()).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.plugin_action(
                                Action::Install(Box::new(entry.clone()), path.clone()),
                                cx,
                            );
                        }),
                    ))
                });
        let words = details(e, format!("{} · {size}", e.view.version), palette);
        view_row(
            &format!("offer {} {local}", e.view.id),
            words,
            acts,
            first,
            stacked,
            palette,
        )
    }
}

/// The views of one kind under their head.
fn headed(code: &str, title: &str, rows: Vec<Stateful<Div>>, palette: Palette) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(section_label(code, title, palette).pt_0())
        .child(group(&format!("settings group {code}"), palette).children(rows))
}

/// A view's row: its words, whole, and what acts on it at the end of their
/// first line, or under them where the pane is narrow.
fn view_row(
    id: &str,
    words: Div,
    acts: Div,
    first: bool,
    stacked: bool,
    palette: Palette,
) -> Stateful<Div> {
    let row = group_row(id.to_string(), first, palette)
        .py_3()
        .items_start();
    match stacked {
        true => row.flex_col().gap_2().child(words.w_full()).child(acts),
        false => row.child(words.flex_1()).child(acts.flex_none()),
    }
}

/// What a view is: its name with its version, what it draws, and all of what
/// it may read and do, which is what installing it agrees to.
fn details(e: &Entry, beside: String, palette: Palette) -> Div {
    let mut access = String::from("Reads the selected lines and bead IDs");
    if e.view.allows("beads.open") {
        access.push_str(" · Opens beads on click")
    }
    if e.view.allows("gpu") {
        access.push_str(" · Uses GPU")
    }
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .text_size(rems(TYPE_BODY))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_x_2()
                .child(
                    div()
                        .text_size(rems(TYPE_LABEL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(e.view.label.clone()),
                )
                .child(
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(beside),
                ),
        )
        .child(div().child(e.view.description.clone()))
        .child(quiet(access, palette))
}

/// Quiet words at the size of the text, whole.
fn quiet(words: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .text_size(rems(TYPE_BODY))
        .text_color(palette.faint)
        .child(words.into())
}
