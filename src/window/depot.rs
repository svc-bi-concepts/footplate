//! The settings of the open depot, read and never written: a panel beside
//! the depot's page (Alt+D). What the depot is registered as is read through
//! the yardr on this machine, so for the operator of a yard here alone; where
//! its lines come from is the board's, and is said of a yard at an address
//! too.
use super::ui::{button_symbol, tip_of, tip_words};
use super::{Footplate, MAC, home, keys::spell, metrics};
use crate::{
    api::FlowDepot,
    model::{Selected, source_words},
    names,
    save::file_url,
    select,
    setup::Depot,
    theme::{Palette, TYPE_BODY, TYPE_META, TYPE_TITLE},
};
use gpui::{ClipboardItem, Context, Div, FontWeight, Task, Window, div, prelude::*, px, rems};
use gpui_kit::{assets::IconName, component::button::Button};
use std::{path::Path, time::Duration};

pub(super) struct DepotPanel {
    registration: Registration,
    // Dropping the drawer cancels delivery of an old yard's answer.
    _read: Option<Task<()>>,
    copied: Option<(CopyTarget, Task<()>)>,
}

#[derive(Clone, Copy, PartialEq)]
enum CopyTarget {
    Path,
    Remote,
}

enum Registration {
    Loading,
    Unavailable(String),
    Ready {
        info: Depot,
        folder: Option<String>,
        sample: bool,
    },
}

impl Registration {
    fn sample(name: &str, kind: &str) -> Self {
        let git = kind == "git";
        Registration::Ready {
            info: Depot {
                name: name.into(),
                kind: kind.into(),
                path: format!("/home/jo/projects/{name}"),
                base: if git {
                    "origin/main".into()
                } else {
                    String::new()
                },
                test: if name == "footplate" {
                    "cargo test --locked".into()
                } else {
                    String::new()
                },
            },
            folder: None,
            sample: true,
        }
    }

    // Only the preview fixture supplies a repository URL. A local
    // checkout cannot establish the remote for a paired yard.
    fn remote(&self) -> Option<&'static str> {
        match self {
            Self::Ready {
                info, sample: true, ..
            } if info.kind == "git" && info.name == "footplate" => {
                Some("https://github.com/yardr-dev/footplate")
            }
            _ => None,
        }
    }
}

fn local_folder(path: &str) -> Option<String> {
    let dir = Path::new(path);
    (dir.is_absolute() && dir.is_dir()).then(|| file_url(path, cfg!(windows)))
}

fn label(text: impl Into<String>, p: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(p.faint)
        .child(text.into())
}

fn field(name: &str, value: Div, p: Palette) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap_1()
        .child(label(name, p))
        .child(value)
}

/// Which of the depot settings' keys do something now.
#[derive(Clone, Copy, Debug)]
pub(super) struct DepotKeys {
    read: bool,
    remote: bool,
    folder: bool,
}

impl DepotKeys {
    pub(super) fn rows(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        [
            (true, "alt-d", "open or shut the depot's settings"),
            (self.read, "alt-c", "copy the depot's path"),
            (self.remote, "alt-r", "copy the repository's address"),
            (self.remote, "alt-b", "open the repository"),
            (self.folder, "alt-o", "open the depot's folder"),
        ]
        .into_iter()
        .filter_map(|(does, keys, what)| does.then_some((keys, what)))
    }
}

impl Footplate {
    pub(super) fn depot_button(&self, p: Palette, cx: &mut Context<Self>) -> Button {
        button_symbol(
            "depot settings",
            IconName::Settings,
            tip_of("Depot Settings", Some(spell("alt-d", MAC))),
        )
        .text_color(match self.depot_panel.is_some() {
            true => p.text,
            false => p.faint,
        })
        .on_click(cx.listener(|this, _, _, cx| this.toggle_depot(cx)))
    }

    pub(super) fn toggle_depot(&mut self, cx: &mut Context<Self>) {
        if self.depot_panel.take().is_some() {
            cx.notify();
            return;
        }
        let Some(model) = &self.model else { return };
        let Some(Selected::Line(name)) = model.selected() else {
            return;
        };
        let Some(depot) = model.depot(name) else {
            return;
        };
        let mut read = None;
        let registration = if home::is_sample() && std::env::var_os("WORK_PREVIEW_FILE").is_none() {
            Registration::sample(name, &depot.kind)
        } else if home::is_sample()
            || !model.is_operator()
            || self.entry.as_ref().is_some_and(|entry| entry.is_far())
        {
            Registration::Unavailable(
                "Path and configuration are available to the operator on the yard’s machine."
                    .into(),
            )
        } else if let Some(yardr) = self.switch_yardr() {
            let name = name.clone();
            let kind = depot.kind.clone();
            read = Some(cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        match yardr.depot_now(&name) {
                            Ok(info) if info.name != name => Registration::Unavailable(
                                "The yard returned a different depot.".into(),
                            ),
                            Ok(info) if kind.is_empty() || info.kind == kind => {
                                Registration::Ready {
                                    folder: local_folder(&info.path),
                                    info,
                                    sample: false,
                                }
                            }
                            Ok(_) => Registration::Unavailable(
                                "The depot type changed. Reopen settings to refresh.".into(),
                            ),
                            Err(why) => Registration::Unavailable(why),
                        }
                    })
                    .await;
                this.update(cx, |this, cx| {
                    if let Some(panel) = &mut this.depot_panel {
                        panel.registration = result;
                        cx.notify();
                    }
                })
                .ok();
            }));
            Registration::Loading
        } else {
            Registration::Unavailable("The local yardr command is unavailable.".into())
        };
        self.drawer = None;
        if self.context.is_some() {
            self.shut_context(cx);
        }
        self.depot_panel = Some(DepotPanel {
            registration,
            _read: read,
            copied: None,
        });
        cx.notify();
    }

    fn copy_depot(&mut self, target: CopyTarget, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.depot_panel else {
            return;
        };
        let Registration::Ready { info, .. } = &panel.registration else {
            return;
        };
        let text = match target {
            CopyTarget::Path => &info.path,
            CopyTarget::Remote => {
                let Some(remote) = panel.registration.remote() else {
                    return;
                };
                remote
            }
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        panel.copied = Some((
            target,
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1500))
                    .await;
                this.update(cx, |this, cx| {
                    if let Some(panel) = &mut this.depot_panel {
                        panel.copied = None;
                        cx.notify();
                    }
                })
                .ok();
            }),
        ));
        cx.notify();
    }

    fn depot_remote(&self) -> Option<&'static str> {
        self.depot_panel.as_ref()?.registration.remote()
    }

    fn open_depot_folder(&self, cx: &mut Context<Self>) {
        if let Some(Registration::Ready {
            folder: Some(url), ..
        }) = self.depot_panel.as_ref().map(|p| &p.registration)
        {
            (self.means.open)(url, cx);
        }
    }

    /// The keys the depot's page has beside the list's own, for the
    /// shortcuts sheet: none where it is not what the keys are at.
    pub(super) fn depot_hints(&self) -> Option<DepotKeys> {
        let there = matches!(
            self.model.as_ref().and_then(|m| m.selected()),
            Some(Selected::Line(_))
        );
        if !there
            || self.drawer.is_some()
            || self.context.is_some()
            || self.sheet_open()
            || self.home_open
            || self.panel.plugin.is_some()
        {
            return None;
        }
        let read = self.depot_panel.as_ref().map(|p| &p.registration);
        Some(DepotKeys {
            read: matches!(read, Some(Registration::Ready { .. })),
            remote: self.depot_remote().is_some(),
            folder: matches!(
                read,
                Some(Registration::Ready {
                    folder: Some(_),
                    ..
                })
            ),
        })
    }

    pub(super) fn depot_keys(
        &mut self,
        e: &gpui::KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !e.keystroke.modifiers.alt
            || self.layer_over().is_some()
            || MAC && !self.focus.is_focused(w)
            || self.drawer.is_some()
            || self.context.is_some()
            || self.panel.plugin.is_some()
            || !matches!(
                self.model.as_ref().and_then(|m| m.selected()),
                Some(Selected::Line(_))
            )
        {
            return;
        }
        match e.keystroke.key.as_str() {
            "d" => self.toggle_depot(cx),
            "c" if self.depot_panel.is_some() => self.copy_depot(CopyTarget::Path, cx),
            "r" if self.depot_remote().is_some() => self.copy_depot(CopyTarget::Remote, cx),
            "b" => {
                let Some(remote) = self.depot_remote() else {
                    return;
                };
                (self.means.open)(remote, cx);
            }
            "o" if self.depot_panel.is_some() => self.open_depot_folder(cx),
            _ => return,
        }
        cx.stop_propagation();
        w.prevent_default();
    }

    pub(super) fn depot_drawer(
        &self,
        depot: &FlowDepot,
        beside: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let panel = self.depot_panel.as_ref()?;
        let mono = select::mono(cx);
        let code = |value: &str| {
            div()
                .min_w_0()
                .text_size(rems(TYPE_BODY))
                .when_some(mono.clone(), |el, f| el.font_family(f))
                .child(value.to_string())
        };
        let header = div()
            .h(px(metrics::PANE_HEAD))
            .pl_4()
            .pr_2()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Depot Settings"),
            )
            .child(div().flex_1())
            .when(
                matches!(panel.registration, Registration::Ready { sample: true, .. }),
                |head| head.child(label("Sample data", p)),
            )
            .child(
                button_symbol(
                    "close depot",
                    IconName::Close,
                    tip_of("Close", Some("Esc".to_string())),
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_depot(cx))),
            );
        let mut body = div()
            .id("depot body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .text_size(rems(TYPE_BODY))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(rems(TYPE_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(depot.name.clone()),
                    )
                    .when_some(super::arrivals::depot_kind(depot), |row, (_, kind)| {
                        row.child(label(kind, p))
                    }),
            );
        body = match &panel.registration {
            Registration::Loading => body.child(label("Reading settings…", p)),
            Registration::Unavailable(why) => body.child(label(why, p)),
            Registration::Ready {
                info,
                folder,
                sample,
            } => {
                let address = |target, value: &str| {
                    let (id, title, key) = match target {
                        CopyTarget::Path => ("copy depot path", "Copy Path", "alt-c"),
                        CopyTarget::Remote => ("copy depot remote", "Copy Repository URL", "alt-r"),
                    };
                    let copied = panel
                        .copied
                        .as_ref()
                        .is_some_and(|(which, _)| *which == target);
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(code(value).flex_1())
                        .child(
                            match copied {
                                true => button_symbol(id, IconName::Check, tip_words("Copied"))
                                    .text_color(p.ok),
                                false => button_symbol(
                                    id,
                                    IconName::Copy,
                                    tip_of(title, Some(spell(key, MAC))),
                                )
                                .text_color(p.faint),
                            }
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.copy_depot(target, cx)),
                            ),
                        )
                };
                let path = address(CopyTarget::Path, &info.path).when(folder.is_some(), |row| {
                    row.child(
                        button_symbol(
                            "open depot folder",
                            IconName::FolderOpen,
                            tip_of("Open Folder", Some(spell("alt-o", MAC))),
                        )
                        .text_color(p.faint)
                        .on_click(cx.listener(|this, _, _, cx| this.open_depot_folder(cx))),
                    )
                });
                body.child(field("Path", path, p))
                    .when(!sample && folder.is_none(), |b| {
                        b.child(label("Folder unavailable on this machine.", p))
                    })
                    .when_some(panel.registration.remote(), |b, url| {
                        let remote =
                            address(CopyTarget::Remote, url.trim_start_matches("https://")).child(
                                button_symbol(
                                    "open depot remote",
                                    IconName::ExternalLink,
                                    tip_of("Open Repository", Some(spell("alt-b", MAC))),
                                )
                                .text_color(p.faint)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| (this.means.open)(url, cx)),
                                ),
                            );
                        b.child(field("Remote", remote, p))
                    })
                    .when(info.kind == "git" && !info.base.is_empty(), |b| {
                        b.child(field("Base branch", code(&info.base), p))
                    })
                    .child(field(
                        "Test command",
                        if info.test.is_empty() {
                            label("Not configured", p)
                        } else {
                            code(&info.test)
                        },
                        p,
                    ))
            }
        };
        if !depot.flows.is_empty() {
            let mut sources = div()
                .border_t_1()
                .border_color(p.line)
                .pt_4()
                .flex_none()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Line sources"),
                );
            for flow in &depot.flows {
                let source = match flow.source.as_str() {
                    "" => "Unknown".into(),
                    "store" => "Yard store".into(),
                    "repo (directory)" => "Directory".into(),
                    other => source_words(other),
                };
                sources = sources.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(super::ui::named(
                            div().min_w_0().child(Self::flow_shown(depot, flow)),
                            format!("depot line {}", Self::flow_label(depot, flow)),
                            names::flow(&flow.name),
                            &flow.name,
                        ))
                        .child(label(source, p).min_w_0()),
                );
            }
            body = body.child(sources);
        }
        Some(
            metrics::grown(metrics::CONTEXT_WIDTH)
                .h_full()
                .flex_none()
                .flex()
                .flex_col()
                .bg(p.raised)
                .border_l_1()
                .border_color(p.line)
                .when(!beside, |d| d.absolute().top_0().right_0().occlude())
                .debug_selector(|| "depot drawer".into())
                .child(header)
                .child(body),
        )
    }
}

#[cfg(test)]
impl DepotPanel {
    pub(super) fn sample_repository() -> Self {
        Self {
            registration: Registration::sample("footplate", "git"),
            _read: None,
            copied: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_remote_is_only_supplied_by_the_sample_repository() {
        assert_eq!(
            Registration::sample("footplate", "git").remote(),
            Some("https://github.com/yardr-dev/footplate")
        );
        assert!(Registration::sample("footplate", "dir").remote().is_none());
        assert!(Registration::sample("yardr", "git").remote().is_none());
        let mut local = Registration::sample("footplate", "git");
        if let Registration::Ready { sample, .. } = &mut local {
            *sample = false;
        }
        assert!(local.remote().is_none());
    }
}
