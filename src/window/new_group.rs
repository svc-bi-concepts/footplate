//! New Group… of the Yard view's Agent Groups page, over the window as the
//! kit's `Dialog`: a name, and how its agents run, which stands filled in
//! (`new_agents.rs`). It is made by the yardr of the yard's home, as the
//! operator; a yard at an address has no call that makes one, so its
//! yardmaster is asked. In Build a stage's new group is made where the stage
//! is (`build/worker.rs`, `build/add.rs`).
use gpui::{
    AnyElement, Context, Div, Entity, Focusable as _, WeakEntity, Window, div, prelude::*, rems,
};
use gpui_kit::component::{
    Disableable as _,
    button::Button,
    dialog::{Dialog, DialogFooter},
    input::{InputEvent, InputState},
};

use super::Footplate;
use super::build::check_name;
use super::chrome::{LeaveStep, fault_line};
use super::commands::{self, Id};
use super::new_agents::NewAgents;
use super::ui::{self, button_bezel, button_filled, input as kit_input, setting_note};
use super::yard::YardEntry;
use crate::model;
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL};

/// How wide the form stands, and the names of its fields in it, in rems.
const WIDE: f32 = 32.;
const NAMES: f32 = 6.5;

/// What the button of a yard at an address says, as on Depots.
const ASK: &str = "Ask Yardmaster…";

pub(crate) struct GroupForm {
    pub(crate) name: Entity<InputState>,
    agents: NewAgents,
    pub(crate) said: Option<String>,
    sending: bool,
}

/// The settings of the form that stands.
fn agents_at(this: &mut Footplate) -> Option<(&mut NewAgents, &mut Option<String>)> {
    let form = this.new_group.as_mut()?;
    Some((&mut form.agents, &mut form.said))
}

impl Footplate {
    /// Whether New Group… can stand: on the yard's own machine, for its
    /// operator, once the groups are read, which tell what name is taken.
    pub(crate) fn makes_groups(&self) -> bool {
        self.new_group.is_none()
            && self.depot_cli().is_some()
            && self.down.is_none()
            && (self.model.as_ref()).is_some_and(|model| model.groups().is_some())
    }

    /// The button of the page's head, and of the page with no group: New
    /// Group…, or for a yard at an address the way to ask its yardmaster.
    pub(crate) fn new_group_button(
        &self,
        selector: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        if self.depot_cli().is_some() {
            let button = button_bezel(selector, "New Group…");
            return Some(
                ui::tipped(button, selector, commands::tip(Id::YardNewGroup))
                    .disabled(!self.makes_groups())
                    .on_click(cx.listener(|this, _, window, cx| this.open_new_group(window, cx))),
            );
        }
        self.yardmaster_line()?;
        Some(
            button_bezel(selector, ASK).on_click(cx.listener(|this, _, window, cx| {
                this.ask_yardmaster_for(model::GROUP_WANTED, window, cx)
            })),
        )
    }

    pub(crate) fn open_new_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.makes_groups() {
            self.stand_new_group(window, cx);
        }
    }

    pub(crate) fn stand_new_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.next_act();
        self.drop_removals();
        self.shut_go_to(window, cx);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. builders"));
        cx.subscribe_in(
            &name,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter { .. } => this.make_group(cx),
                InputEvent::Change => {
                    if let Some(form) = this.new_group.as_mut() {
                        form.said = None;
                    }
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        self.new_group_back = window.focused(cx);
        window.focus(&name.focus_handle(cx), cx);
        self.new_group = Some(GroupForm {
            name,
            agents: NewAgents::new(agents_at, window, cx),
            said: None,
            sending: false,
        });
        cx.notify();
    }

    /// Cancel, or Esc. A group that is on its way is not recalled: the window
    /// says what came of it.
    pub(crate) fn leave_new_group(&mut self, cx: &mut Context<Self>) {
        self.new_group = None;
        cx.notify();
    }

    /// The form's button, and Enter in its field.
    pub(crate) fn make_group(&mut self, cx: &mut Context<Self>) {
        let cli = self.depot_cli().filter(|_| self.down.is_none());
        let (Some(model), Some(form)) = (self.model.as_ref(), self.new_group.as_mut()) else {
            return;
        };
        if form.sending || form.agents.asking(model) {
            return;
        }
        let name = form.name.read(cx).value().trim().to_string();
        let taken = (model.groups().unwrap_or_default().iter()).any(|group| group.name == name);
        let held = match (check_name(&name), &cli) {
            _ if name.is_empty() => Some("Give the group a name.".to_string()),
            (Err(why), _) => Some(why),
            // `group add` puts a group of the name in place of the one there.
            _ if taken => Some(format!("There is already a group called {name}.")),
            (_, None) => Some("The yard does not answer now. Try again once it does.".into()),
            _ => None,
        };
        let options = form.agents.now(model).options();
        let (Some(cli), None) = (cli, &held) else {
            form.said = held;
            return cx.notify();
        };
        form.sending = true;
        form.said = None;
        cx.notify();
        let made = name.clone();
        self.on_yardr(
            cx,
            move || cli.add_group(&made, &options),
            move |this, made, cx| this.group_made(&name, made, cx),
        );
    }

    /// What came of it: the form shuts over a group that was made, and else
    /// says why, with what is typed in it as it was.
    fn group_made(&mut self, name: &str, made: Result<(), String>, cx: &mut Context<Self>) {
        let form = self.new_group.as_mut().filter(|form| form.sending);
        match (made, form) {
            (Ok(()), form) => {
                if form.is_some() {
                    self.new_group = None;
                }
                self.change(cx, |model| {
                    model.notice = model::Notice::done(format!("{name} is ready for a stage"));
                    model.reread_groups()
                });
            }
            (Err(why), Some(form)) => {
                form.sending = false;
                form.said = Some(why);
            }
            (Err(why), None) => {
                self.change(cx, |model| {
                    let words = format!("{name} was not made: {why}");
                    model.notice = model::Notice::fault(words);
                    Vec::new()
                });
            }
        }
        cx.notify();
    }

    /// The keys are the form's while it stands, and go back where they were
    /// once it has shut; its Selects are told what they offer. Called at the
    /// start of each frame.
    pub(crate) fn sync_new_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_group.is_none() {
            if let Some(back) = self.new_group_back.take() {
                let there = self.focus.contains(&back, window);
                window.focus(if there { &back } else { &self.focus }, cx);
            }
            return;
        }
        let line = self.line.focus_handle(cx);
        let (Some(model), Some(form)) = (self.model.as_ref(), self.new_group.as_mut()) else {
            return;
        };
        form.agents.sync(model, "", window, cx);
        let lost = window.focused(cx).is_none()
            || self.focus.is_focused(window)
            || line.is_focused(window);
        if lost && self.about.is_none() && self.feedback.is_none() {
            window.focus(&form.name.focus_handle(cx), cx);
        }
        self.read_permissions(agents_at, cx);
    }

    pub(crate) fn new_group_dialog(
        &self,
        dialog: Dialog,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Dialog {
        let (Some(model), Some(form)) = (self.model.as_ref(), self.new_group.as_ref()) else {
            return dialog;
        };
        let named = |label: &'static str, control: AnyElement| -> Div {
            div()
                .flex()
                .items_start()
                .gap_2()
                .text_size(rems(TYPE_LABEL))
                .child(div().w(rems(NAMES)).flex_none().pt_1().child(label))
                .child(div().flex_1().min_w_0().child(control))
        };
        let name = div()
            .debug_selector(|| "new group name".to_string())
            .child(kit_input(&form.name).disabled(form.sending));
        let body = div()
            .debug_selector(|| "new group".to_string())
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            .pt_1()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.text)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(named("Name", name.into_any_element()))
                    .children(form.agents.rows(model, form.sending, named, palette, cx)),
            )
            .child(setting_note(
                "new group note",
                "It works once a stage is given to it, in Build or on Routing.",
                palette,
            ))
            .children(
                (form.said.as_ref())
                    .map(|said| fault_line("new group said", said.clone(), palette)),
            );
        let (submit, cancel) = (weak.clone(), weak.clone());
        let act = match form.sending {
            true => "Making…",
            false => "Make Group",
        };
        let shut = match form.sending {
            true => "Close",
            false => "Cancel",
        };
        dialog
            .w(rems(WIDE).to_pixels(window.rem_size()))
            .title("New Agent Group")
            .close_button(false)
            .overlay_closable(false)
            .keyboard(true)
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.perform_leave(LeaveStep::NewGroup, window, cx)
                });
            })
            .child(body)
            .footer(
                DialogFooter::new()
                    .child(
                        button_bezel("new group cancel", shut).on_click(move |_, window, cx| {
                            let _ = cancel.update(cx, |this, cx| {
                                this.perform_leave(LeaveStep::NewGroup, window, cx)
                            });
                        }),
                    )
                    .child(
                        button_filled("new group make", act)
                            .disabled(form.sending || form.agents.asking(model))
                            .on_click(move |_, _, cx| {
                                let _ = submit.update(cx, |this, cx| this.make_group(cx));
                            }),
                    ),
            )
    }

    /// Whether the Agent Groups page is in view, where `n` makes a group.
    pub(crate) fn groups_have_new(&self) -> bool {
        self.agents_shown() && self.yard_entry() == YardEntry::Groups && self.makes_groups()
    }
}

#[cfg(debug_assertions)]
impl Footplate {
    /// The `agents-groups-new` shot: New Group… pressed once the groups are
    /// read, and a name typed.
    pub(crate) fn shot_new_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let posed = std::env::var("FOOTPLATE_SHOT").is_ok_and(|shot| shot == "agents-groups-new");
        if posed && self.makes_groups() {
            self.stand_new_group(window, cx);
            if let Some(form) = &self.new_group {
                (form.name).update(cx, |name, cx| name.set_value("docs-writers", window, cx));
            }
        }
    }
}
