//! The settings' Updates section, the dot that says a newer footplate is
//! out, and the check behind both: once the window's first frame is drawn,
//! daily after that, and when the person presses. What is read and how it
//! compares is `src/update.rs`'s.

use gpui::{Context, Div, FontWeight, Task, div, prelude::*, rems};
use gpui_kit::component::Disableable as _;
use semver::Version;

use super::Footplate;
use super::chrome::{fault_line, noted, under_row};
use super::keys::{MAC, spell};
use super::ui::{
    Tip, button_bezel, group, group_row, section_label, setting_note, setting_row, switch, tip_of,
};
use super::words::begun;
use crate::select;
use crate::settings::Settings;
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL};
use crate::update::{self, Seen};

/// Where the check stands. The last answer is the settings' where the
/// window checks by itself, and `seen` here where it does not.
#[derive(Default)]
pub(super) struct Updates {
    /// The hour's timer, which goes with the window.
    hourly: Option<Task<()>>,
    checking: bool,
    /// The person pressed for the check that is underway: it says so, and
    /// why it failed if it does.
    pressed: bool,
    error: Option<String>,
    pub(super) seen: Option<Seen>,
}

impl Footplate {
    /// Starts the checks the window makes by itself, at the first frame it
    /// draws: one at once, then a look every hour whether a day has passed
    /// since the last answer. A check that got no answer is so made again
    /// within the hour.
    pub(super) fn sync_updates(&mut self, cx: &mut Context<Self>) {
        if self.updates.hourly.is_some() || !self.means.updates.by_itself {
            return;
        }
        self.updates.hourly = Some(cx.spawn(async move |this, cx| {
            let mut start = true;
            loop {
                let open = this.update(cx, |this, cx| {
                    let now = (this.means.updates.now)();
                    if this.settings.update_check && (start || update::due(this.update_seen(), now))
                    {
                        this.check_updates(false, cx);
                    }
                });
                if open.is_err() {
                    return;
                }
                start = false;
                cx.background_executor().timer(update::WAKE).await;
            }
        }));
    }

    /// Asks which version is newest, one check at a time. A press during a
    /// check of the window's own makes it the person's.
    pub(super) fn check_updates(&mut self, pressed: bool, cx: &mut Context<Self>) {
        if pressed {
            self.updates.pressed = true;
            self.updates.error = None;
            cx.notify();
        }
        if self.updates.checking {
            return;
        }
        self.updates.checking = true;
        let ask = self.means.updates.ask.clone();
        cx.spawn(async move |this, cx| {
            let answer = cx.background_executor().spawn(async move { ask() }).await;
            this.update(cx, |this, cx| this.update_answered(answer, cx))
                .ok();
        })
        .detach();
    }

    /// Takes in what a check came to. One that failed leaves the last answer
    /// as it was, and says why to a person who pressed alone.
    fn update_answered(&mut self, answer: Result<Version, String>, cx: &mut Context<Self>) {
        self.updates.checking = false;
        let pressed = std::mem::take(&mut self.updates.pressed);
        match answer {
            Ok(version) => {
                self.updates.error = None;
                let seen = Some(Seen {
                    version: version.to_string(),
                    at: (self.means.updates.now)(),
                });
                match self.means.updates.by_itself {
                    true => self.set(
                        Settings {
                            update_seen: seen,
                            ..self.settings.clone()
                        },
                        cx,
                    ),
                    false => self.updates.seen = seen,
                }
            }
            Err(why) if pressed => self.updates.error = Some(why),
            Err(_) => {}
        }
        cx.notify();
    }

    /// The last answer.
    fn update_seen(&self) -> Option<&Seen> {
        match self.means.updates.by_itself {
            true => self.settings.update_seen.as_ref(),
            false => self.updates.seen.as_ref(),
        }
    }

    /// The newer footplate the last answer named, if it did.
    fn update_out(&self) -> Option<Version> {
        update::newer(self.update_seen(), &update::installed())
    }

    /// The newer footplate the dot stands for: none while checking is
    /// switched off.
    pub(super) fn update_told(&self) -> Option<Version> {
        self.update_out().filter(|_| self.settings.update_check)
    }

    /// The version that is installed and, where a newer one is out, that one
    /// beside it, with the check and the way to its notes under them:
    /// footplate installs nothing. Then whether the window checks by itself.
    pub(super) fn updates_settings(&self, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let out = self.update_out();
        let busy = self.updates.checking && self.updates.pressed;
        let said = match (busy, &out, self.update_seen()) {
            (true, _, _) => Some("Checking for updates…"),
            (false, None, Some(_)) => Some("This is the newest version."),
            _ => None,
        };
        let mono = select::mono(cx);
        // A caption over its version.
        let version = |caption: &'static str, version: &Version, ink| {
            let at = format!("updates {} {version}", caption.to_lowercase());
            div()
                .debug_selector(move || at.clone())
                .child(div().text_color(palette.faint).child(caption))
                .child(
                    div()
                        .when_some(mono.clone(), |el, mono| el.font_family(mono))
                        .text_color(ink)
                        .child(version.to_string()),
                )
        };
        let versions = group_row("setting version", true, palette)
            .py_3()
            .flex_col()
            .items_start()
            .text_size(rems(TYPE_BODY))
            .child(
                div()
                    .text_size(rems(TYPE_LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("footplate"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_8()
                    .child(version("Installed", &update::installed(), palette.text))
                    .children(
                        (out.as_ref()).map(|out| version("Available", out, palette.text_accent)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        button_bezel("update check now", "Check for Updates")
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.check_updates(true, cx))),
                    )
                    .children(out.as_ref().map(|out| {
                        let page = update::notes(out);
                        button_bezel("update notes", "Release Notes").on_click(cx.listener(
                            move |this, _, _, cx| {
                                let open = this.means.open.clone();
                                open(&page, cx);
                            },
                        ))
                    }))
                    .children(said.map(|said| {
                        div()
                            .debug_selector(move || format!("updates said {said}"))
                            .text_color(palette.faint)
                            .child(said)
                    })),
            )
            .children(
                (self.updates.error.as_ref())
                    .map(|why| fault_line(&format!("updates failed {why}"), begun(why), palette)),
            )
            .children(out.is_some().then(|| {
                div()
                    .debug_selector(|| "updates how".to_string())
                    .text_color(palette.faint)
                    .child("Update footplate the way you installed it.")
            }));
        let on = self.settings.update_check;
        let checking = group("settings group checking", palette)
            .child(noted(setting_row(
                "setting update check",
                "Check on start and every day",
                None,
                switch(
                    "update check",
                    on,
                    None,
                    cx.listener(move |this, _: &bool, window, cx| {
                        window.focus(&this.focus, cx);
                        this.set(
                            Settings {
                                update_check: !on,
                                ..this.settings.clone()
                            },
                            cx,
                        );
                        cx.notify();
                    }),
                ),
                true,
                palette,
            )))
            .child(under_row(setting_note(
                "update check note",
                "Reads the newest version from yardr.dev. Nothing about you or your yards is sent.",
                palette,
            )));
        vec![
            group("settings group version", palette).child(versions),
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(section_label("checking", "Checking", palette).pt_0())
                .child(checking),
        ]
    }
}

/// The gear's tooltip, with the newer footplate its dot stands for.
pub(super) fn gear_tip(newer: Option<&Version>) -> Tip {
    let tip = tip_of("Settings", Some(spell("secondary-,", MAC)));
    match newer {
        Some(version) => tip.help(format!("footplate {version} is available.")),
        None => tip,
    }
}

/// The last answer a screenshot state stands with: this version for
/// `updates-current`, the next minor one for the two that say one is out.
#[cfg(debug_assertions)]
pub(super) fn shot_seen() -> Option<Seen> {
    let mut version = update::installed();
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("updates-current") => {}
        Ok("updates-available") | Ok("rail-update-dot") => {
            version = Version::new(version.major, version.minor + 1, 0)
        }
        _ => return None,
    }
    Some(Seen {
        version: version.to_string(),
        at: 0,
    })
}
