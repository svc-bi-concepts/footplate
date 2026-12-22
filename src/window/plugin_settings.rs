//! Settings owns installation. Only the active rail view starts a process.
use super::{
    Footplate,
    agents::{CONFIRM_TALL, Question, confirm_popover, kit_hang, switch_control},
};
use crate::{
    plugins::{self, Entry, Plugin},
    theme::Palette,
};
use gpui::{Context, Div, FontWeight, PathPromptOptions, SharedString, div, prelude::*};
use gpui_kit::component::{Disableable as _, Sizable as _, button::Button};
use std::{path::PathBuf, sync::Arc};

#[derive(Default)]
pub(super) struct Manager {
    catalog: Option<Vec<Entry>>,
    local: Option<(Entry, PathBuf)>,
    pub(super) removing: Option<String>,
    busy: Option<&'static str>,
    pub(super) error: Option<String>,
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

    pub(super) fn plugin_settings(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let state = &self.plugins;
        let busy = state.busy.is_some();
        let signer = if cfg!(debug_assertions) && option_env!("FOOTPLATE_DEMO_PLUGIN_KEY").is_some()
        {
            "Local catalog · Signed with a test key"
        } else {
            "Signed by yardr"
        };
        let mut rows = vec![
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Lines views"))
                .child(div().text_sm().text_color(palette.faint).child(signer))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("check-plugins")
                                .outline()
                                .small()
                                .label("Check for updates")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.check_plugins(cx))),
                        )
                        .child(
                            Button::new("pick-plugin")
                                .outline()
                                .small()
                                .label("Install from file…")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.pick_plugin(cx))),
                        ),
                ),
        ];
        if let Some(message) = state.busy {
            rows.push(div().text_sm().text_color(palette.faint).child(message));
        }
        if let Some(why) = &state.error {
            rows.push(div().text_sm().text_color(palette.warn).child(why.clone()));
        }
        // A broken signature can also take the row out of the next
        // listing. Keep its last trusted label with the reason.
        for (plugin, why) in &state.refusals {
            if !self.installed.contains(plugin) {
                let id = plugin.id.clone();
                rows.push(
                    div()
                        .debug_selector(move || format!("missing view {id}"))
                        .text_sm()
                        .text_color(palette.warn)
                        .child(format!("{} · {why}", plugin.label)),
                );
            }
        }
        if let Some((entry, path)) = &state.local {
            rows.push(self.offer_plugin(entry, Some(path.clone()), palette, cx));
        }
        if !self.installed.is_empty() {
            rows.push(heading("Installed", palette));
        }
        for plugin in &self.installed {
            let p = plugin.clone();
            let id = p.id.clone();
            let removing = state.removing.as_ref() == Some(&id);
            let toggle = p.clone();
            let remove = format!("remove {id}");
            let confirm = removing.then(|| {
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
            let button = Button::new(SharedString::from(remove.clone()))
                .outline()
                .small()
                .label("Remove…")
                .disabled(busy)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.plugins.removing = Some(id.clone());
                    cx.notify();
                }));
            let line = div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(format!("{}  ·  {}", p.label, p.version)),
                )
                .child(kit_hang(
                    div().relative().child(button),
                    remove,
                    &self.panel_spots,
                    confirm,
                ))
                .child(switch_control(
                    format!("enable {}", p.id),
                    p.enabled,
                    format!("Show {} below Lines", p.label),
                    (!busy).then(|| {
                        cx.listener(move |this, on: &bool, _, cx| {
                            this.plugin_action(Action::Change(toggle.clone(), Some(*on)), cx)
                        })
                    }),
                ));
            let mut row = details(line, &p.entry, palette);
            if let Some((_, why)) = state.refusals.iter().find(|(view, _)| view == &p) {
                row = row.child(
                    div()
                        .debug_selector({
                            let id = p.id.clone();
                            move || format!("view refusal {id}")
                        })
                        .text_sm()
                        .text_color(palette.warn)
                        .child(why.clone()),
                );
            } else if let Err(why) = plugins::supported() {
                row = row.child(div().text_sm().text_color(palette.faint).child(why));
            }
            rows.push(row);
        }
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
        if !offers.is_empty() {
            rows.push(heading("Available", palette));
            for entry in offers {
                rows.push(self.offer_plugin(entry, None, palette, cx));
            }
        } else if state.catalog.is_some() && !busy && state.error.is_none() && state.local.is_none()
        {
            rows.push(div().text_sm().text_color(palette.faint).child(
                if self.installed.is_empty() {
                    "No views available for this computer."
                } else {
                    "All views are up to date."
                },
            ));
        }
        rows
    }

    fn offer_plugin(
        &self,
        e: &Entry,
        path: Option<PathBuf>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let old = self.installed.iter().find(|p| p.id == e.view.id);
        let allowed = old.is_none_or(|p| e.view.newer_than(p));
        let action = if !allowed {
            "Already installed or newer"
        } else if old.is_some() {
            "Update"
        } else {
            "Install"
        };
        let entry = e.clone();
        let local = path.is_some();
        let size = if e.size < 1024 * 1024 {
            format!("{} KiB", e.size.div_ceil(1024))
        } else {
            format!("{:.1} MiB", e.size as f64 / 1048576.)
        };
        let line = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().child(format!(
                "{}  ·  {}  ·  {size}",
                entry.view.label, entry.view.version
            )))
            .when(local, |el| {
                el.child(
                    Button::new("cancel-local")
                        .outline()
                        .small()
                        .label("Cancel")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.plugins.local = None;
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new(SharedString::from(format!(
                    "install {} {local}",
                    entry.view.id
                )))
                .small()
                .outline()
                .label(action)
                .disabled(!allowed || self.plugins.busy.is_some())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.plugin_action(Action::Install(Box::new(entry.clone()), path.clone()), cx);
                })),
            );
        let row = details(line, e, palette);
        if local {
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap_2()
                .child(heading("From file", palette))
                .child(row)
        } else {
            row
        }
    }
}
fn heading(label: &'static str, palette: Palette) -> Div {
    div()
        .flex_none()
        .pt_2()
        .border_t_1()
        .border_color(palette.line)
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}
fn details(line: Div, e: &Entry, palette: Palette) -> Div {
    let mut access = String::from("Reads the selected lines and bead IDs");
    if e.view.allows("beads.open") {
        access.push_str(" · Opens beads on click")
    }
    if e.view.allows("gpu") {
        access.push_str(" · Uses GPU")
    }
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap_1()
        .child(line)
        .child(div().text_sm().child(e.view.description.clone()))
        .child(div().text_sm().text_color(palette.faint).child(access))
}
