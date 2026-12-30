//! Read-only settings for the selected depot. Registration is local to the
//! yard. Line sources come from the board, including on a paired yard.
use super::{Footplate, asks::dir_url, home, metrics, providers::waiting};
use crate::{
    api::FlowDepot,
    model::{Selected, source_words},
    select,
    setup::DepotInfo,
    theme::{Palette, TYPE_BODY, TYPE_META, TYPE_TITLE},
};
use gpui::{ClipboardItem, Context, Div, FontWeight, Task, Window, div, prelude::*, px, rems};
use gpui_kit::{
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
    },
};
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
        info: DepotInfo,
        folder: Option<String>,
        sample: bool,
    },
}

impl Registration {
    fn sample(name: &str, kind: &str) -> Self {
        let git = kind == "git";
        Registration::Ready {
            info: DepotInfo {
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
    (dir.is_absolute() && dir.is_dir()).then(|| dir_url(dir))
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

impl Footplate {
    pub(super) fn depot_button(&self, p: Palette, cx: &mut Context<Self>) -> Button {
        Button::new("depot settings")
            .debug_selector(|| "depot settings".to_string())
            .ghost()
            .small()
            .icon(IconName::Settings)
            .text_color(if self.depot_panel.is_some() {
                p.text
            } else {
                p.faint
            })
            .accessibility_label("Depot settings")
            .tooltip("Depot settings  ·  Alt+D")
            .on_click(cx.listener(|this, _, _, cx| this.toggle_depot(cx)))
    }

    fn toggle_depot(&mut self, cx: &mut Context<Self>) {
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
                        match yardr.depot_info(&name) {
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

    pub(super) fn depot_hints(&self, keys: &mut Vec<(String, String)>) {
        if self.drawer.is_some()
            || self.context.is_some()
            || !matches!(
                self.model.as_ref().and_then(|m| m.selected()),
                Some(Selected::Line(_))
            )
        {
            return;
        }
        keys.push(("alt+d".into(), "toggle depot settings".into()));
        if let Some(Registration::Ready { folder, .. }) =
            self.depot_panel.as_ref().map(|p| &p.registration)
        {
            keys.push(("alt+c".into(), "copy the depot path".into()));
            if self.depot_remote().is_some() {
                keys.push(("alt+r".into(), "copy the repository URL".into()));
                keys.push(("alt+b".into(), "open the repository".into()));
            }
            if folder.is_some() {
                keys.push(("alt+o".into(), "open the depot folder".into()));
            }
        }
    }

    pub(super) fn depot_keys(
        &mut self,
        e: &gpui::KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !e.keystroke.modifiers.alt
            || self.show_keys
            || self.sheet_open()
            || self.home_open
            || self.screen_open.is_some()
            || self.editor_open()
            || self.image_open.is_some()
            || self.film_fills()
            || self.drawer.is_some()
            || self.context.is_some()
            || self.panel.plugin.is_some()
            || self.switch_question.is_some()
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
            .h(px(52.))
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
                    .child("Depot settings"),
            )
            .child(div().flex_1())
            .when(
                matches!(panel.registration, Registration::Ready { sample: true, .. }),
                |head| head.child(label("Sample data", p)),
            )
            .child(
                Button::new("close depot")
                    .debug_selector(|| "close depot".into())
                    .ghost()
                    .small()
                    .icon(IconName::Close)
                    .text_color(p.faint)
                    .accessibility_label("Close depot settings")
                    .tooltip("Close  ·  Esc")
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
            Registration::Loading => body.child(waiting("depot reading", "Reading settings…", p)),
            Registration::Unavailable(why) => body.child(label(why, p)),
            Registration::Ready {
                info,
                folder,
                sample,
            } => {
                let address = |target, value: &str| {
                    let (id, label, tip) = match target {
                        CopyTarget::Path => ("copy depot path", "Copy path", "Copy path  ·  Alt+C"),
                        CopyTarget::Remote => (
                            "copy depot remote",
                            "Copy repository URL",
                            "Copy repository URL  ·  Alt+R",
                        ),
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
                            Button::new(id)
                                .debug_selector(move || id.into())
                                .ghost()
                                .small()
                                .icon(if copied {
                                    IconName::Check
                                } else {
                                    IconName::Copy
                                })
                                .text_color(if copied { p.ok } else { p.faint })
                                .accessibility_label(label)
                                .tooltip(if copied { "Copied" } else { tip })
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.copy_depot(target, cx)),
                                ),
                        )
                };
                let path = address(CopyTarget::Path, &info.path).when(folder.is_some(), |row| {
                    row.child(
                        Button::new("open depot folder")
                            .debug_selector(|| "open depot folder".into())
                            .ghost()
                            .small()
                            .icon(IconName::FolderOpen)
                            .text_color(p.faint)
                            .accessibility_label("Open folder")
                            .tooltip("Open folder  ·  Alt+O")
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
                                Button::new("open depot remote")
                                    .debug_selector(|| "open depot remote".into())
                                    .ghost()
                                    .small()
                                    .icon(IconName::ExternalLink)
                                    .text_color(p.faint)
                                    .accessibility_label("Open repository")
                                    .tooltip("Open repository  ·  Alt+B")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        (this.means.open)(url, cx)
                                    })),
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
                        .child(div().min_w_0().child(Self::flow_label(depot, flow)))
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
