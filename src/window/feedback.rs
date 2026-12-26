//! The Feedback form over the window: a message, an email if the person
//! would like an answer, the plain line of what is sent, and the button that
//! sends it (feedback.rs) off the window's thread. It stands where the About
//! card does, over whatever shows, and shuts with esc, its Cancel or, while
//! nothing is typed in it, a click outside it; what is typed in it is kept
//! nowhere, so shutting it loses it.

use gpui::{
    App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, WeakEntity, Window, div,
    prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _,
    dialog::{Dialog, DialogFooter},
    input::{Enter, InputEvent, InputState, TextareaState},
};

use super::Footplate;
use super::ask::SEND_WORDS;
use super::chrome::fault_line;
use super::state::Left;
use super::ui::{
    button_bezel, button_filled, input as kit_input, set_input_value, set_textarea_value,
    textarea as kit_textarea,
};
use crate::feedback;
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL};

/// What the form says of its fields, and of what came of a send.
const MESSAGE_WORDS: &str = "Message";
const EMAIL_WORDS: &str = "Email, if you'd like an answer";
const THANKS: &str = "Sent. Thank you.";
const MESSAGE_WANTED: &str = "A message is wanted: write something to send.";

/// The form over the window: its two fields, whether a send is on its way,
/// why the last did not go, whether one did, and the focus to give back
/// when it shuts.
pub(crate) struct Feedback {
    pub(crate) message: Entity<TextareaState>,
    pub(crate) email: Entity<InputState>,
    /// A send is on its way: no second one goes after it.
    pub(crate) sending: bool,
    /// Why the last send did not go, in the form's words, with what was
    /// typed still in the fields.
    pub(crate) said: Option<String>,
    /// The message went. The fields are empty and gone from the card, which
    /// says thanks instead.
    pub(crate) sent: bool,
    pub(crate) back: Option<FocusHandle>,
    /// The field that had the keys when About came over the form.
    pub(crate) under: Option<FocusHandle>,
    /// Focus held inside the dialog once the fields give way to the thanks.
    pub(crate) thanks_focus: FocusHandle,
}

impl Footplate {
    /// Opens the form over the window, the focus in its message, where
    /// feedback is offered at all. One that stands already is left as it is.
    pub(crate) fn show_feedback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.feedback.is_some() || self.means.feedback.is_none() {
            return;
        }
        let message = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 10)
                .submit_on_enter(true)
        });
        let email = cx.new(|cx| InputState::new(window, cx).placeholder("jo@example.net"));
        // Enter in either field sends, as it does in the composer;
        // shift+Enter breaks the message's line. Send is dim while the
        // message is blank: the window is drawn again with what is typed,
        // and a message that is wanted is not said to be once it is typed.
        cx.subscribe_in(
            &message,
            window,
            |this, message, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.send_feedback(cx),
                InputEvent::Change => {
                    let typed = !message.read(cx).value().trim().is_empty();
                    if let Some(form) = this.feedback.as_mut()
                        && typed
                        && form.said.as_deref() == Some(MESSAGE_WANTED)
                    {
                        form.said = None;
                    }
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        cx.subscribe_in(
            &email,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.send_feedback(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        // No question of the settings is left under the form.
        self.drop_removals();
        let back = window.focused(cx);
        let thanks_focus = cx.focus_handle();
        self.feedback = Some(Feedback {
            message,
            email,
            sending: false,
            said: None,
            sent: false,
            back,
            under: None,
            thanks_focus,
        });
        cx.notify();
    }

    /// The keys are the form's while it stands. Under About, which stands in
    /// its place, no field is drawn, and the window has them for its Esc:
    /// once that is shut they are in the field they were in, or in the
    /// message. Called at the start of each frame.
    pub(crate) fn sync_feedback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.line.focus_handle(cx);
        let Some(form) = self.feedback.as_mut() else {
            return;
        };
        let message = form.message.focus_handle(cx);
        if self.about.is_some() {
            let fields = [message, form.email.focus_handle(cx)];
            if let Some(at) = fields.into_iter().find(|at| at.is_focused(window)) {
                form.under = Some(at);
                window.focus(&self.focus, cx);
            }
            return;
        }
        let under = form.under.take();
        let lost = window.focused(cx).is_none()
            || self.focus.is_focused(window)
            || line.is_focused(window);
        if lost {
            let at = match form.sent {
                true => form.thanks_focus.clone(),
                false => under.unwrap_or(message),
            };
            window.focus(&at, cx);
        }
    }

    /// Shuts the form, and the focus goes back where it was before it
    /// opened. What was typed goes with the last frame of its fade. A send
    /// that is on its way is not recalled; its answer finds the form gone and
    /// tells no one.
    pub(crate) fn shut_feedback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.feedback.take() {
            if window.focused(cx).is_none() {
                window.focus(form.back.as_ref().unwrap_or(&self.focus), cx);
            }
            self.leave_dialog(Left::Feedback(form));
        }
        cx.notify();
    }

    /// Sends what is typed: off the window's thread, and once at a time. A
    /// message that goes closes the fields to say thanks; one that does not
    /// leaves the form as it was, with why. A blank message goes nowhere.
    pub(crate) fn send_feedback(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.means.feedback.clone() else {
            return;
        };
        let Some(form) = self.feedback.as_mut() else {
            return;
        };
        if form.sending || form.sent {
            return;
        }
        let message = form.message.read(cx).value().trim().to_string();
        if message.is_empty() {
            form.said = Some(MESSAGE_WANTED.to_string());
            cx.notify();
            return;
        }
        let email = form.email.read(cx).value().trim().to_string();
        form.sending = true;
        form.said = None;
        let form_id = form.message.entity_id();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { feedback::send(&project, &message, &email) })
                .await;
            this.update(cx, |this, cx| {
                // A form that was shut meanwhile, or shut and opened again,
                // has nothing to be told.
                let Some(form) = this
                    .feedback
                    .as_mut()
                    .filter(|form| form.message.entity_id() == form_id)
                else {
                    return;
                };
                form.sending = false;
                match answer {
                    Ok(()) => {
                        form.sent = true;
                        // Gone with the card's fields: nothing of it stays.
                        let message = form.message.clone();
                        let email = form.email.clone();
                        set_textarea_value(this.handle, &message, String::new(), cx);
                        set_input_value(this.handle, &email, String::new(), cx);
                        // The fields held the focus and are not drawn
                        // any more: keep focus inside the dialog so esc
                        // shuts it and the window behind keeps no keys.
                        let (focus, handle) = (form.thanks_focus.clone(), this.handle);
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                        });
                    }
                    Err(why) => form.said = Some(feedback::not_sent(&why)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The form over the window as the kit's Dialog: the message, the email,
    /// what is sent said plainly under them, and Cancel and Send. A send that
    /// did not go says why in red under that, with the fields as they were;
    /// one that went leaves the card to say thanks, with Close. A press
    /// outside it shuts it only while it holds nothing that is typed, which
    /// would be gone.
    pub(crate) fn feedback_dialog(
        &self,
        dialog: Dialog,
        form: &Feedback,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
        cx: &App,
    ) -> Dialog {
        let close_weak = weak.clone();
        let typed = !form.message.read(cx).value().trim().is_empty()
            || !form.email.read(cx).value().trim().is_empty();
        let dialog = dialog
            .w(rems(28.).to_pixels(window.rem_size()))
            .title("Send Feedback")
            .close_button(false)
            .overlay_closable(form.sent || !typed)
            .keyboard(true)
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                let _ = close_weak.update(cx, |this, cx| this.shut_feedback(window, cx));
            });
        if form.sent {
            let thanks_focus = form.thanks_focus.clone();
            let button_weak = weak;
            return dialog
                .content(move |content, _, _| {
                    content.child(
                        div()
                            .debug_selector(|| "feedback card".to_string())
                            .track_focus(&thanks_focus)
                            .text_size(rems(TYPE_BODY))
                            .child(
                                div()
                                    .debug_selector(|| "feedback thanks".to_string())
                                    .child(THANKS),
                            ),
                    )
                })
                .footer(
                    DialogFooter::new().child(
                        button_bezel("feedback close", "Close")
                            .tab_stop(false)
                            .on_click(move |_, window, cx| {
                                let _ = button_weak
                                    .update(cx, |this, cx| this.shut_feedback(window, cx));
                            }),
                    ),
                );
        }
        let blank = form.message.read(cx).value().trim().is_empty();
        let send = match form.sending {
            true => "Sending…",
            false => SEND_WORDS,
        };
        let send_weak = weak.clone();
        let click = (!form.sending && !blank).then_some(
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = send_weak.update(cx, |this, cx| this.send_feedback(cx));
            },
        );
        let cancel_weak = weak;
        let message = form.message.clone();
        let email = form.email.clone();
        let said = form.said.clone();
        dialog
            .content(move |content, _, _| {
                content.child(
                    div()
                        .debug_selector(|| "feedback card".to_string())
                        .flex()
                        .flex_col()
                        .gap_4()
                        .pt_2()
                        .text_size(rems(TYPE_BODY))
                        .child(feedback_field(
                            MESSAGE_WORDS,
                            "feedback message",
                            // `TextareaState::submit_on_enter` propagates
                            // `Enter` after emitting `PressEnter`; consuming
                            // it here keeps gpui from falling through to text
                            // input and inserting a line break.
                            div()
                                .on_action(|_: &Enter, _, _| {})
                                .child(kit_textarea(&message)),
                        ))
                        .child(feedback_field(
                            EMAIL_WORDS,
                            "feedback email",
                            div().child(kit_input(&email)),
                        ))
                        .child(
                            div()
                                .debug_selector(|| "feedback plain".to_string())
                                .text_color(palette.faint)
                                .child(feedback::PLAIN),
                        )
                        .children(
                            said.clone()
                                .map(|said| fault_line("feedback said", said, palette)),
                        ),
                )
            })
            .footer(
                DialogFooter::new()
                    .child(
                        button_bezel("feedback cancel", "Cancel")
                            .tab_stop(false)
                            .on_click(move |_, window, cx| {
                                let _ = cancel_weak
                                    .update(cx, |this, cx| this.shut_feedback(window, cx));
                            }),
                    )
                    .child(
                        button_filled("feedback send", send)
                            .disabled(click.is_none())
                            .tab_stop(false)
                            .when_some(click, |el, click| el.on_click(click)),
                    ),
            )
    }
}

/// A field of the form under its words.
fn feedback_field(words: &'static str, selector: &'static str, field: Div) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(div().text_size(rems(TYPE_LABEL)).child(words))
        .child(field.debug_selector(move || selector.to_string()))
}
