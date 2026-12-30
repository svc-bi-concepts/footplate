//! The Feedback form over the window: a message, an email if the person
//! would like an answer, the plain line of what is sent, and the button that
//! sends it (feedback.rs) off the window's thread. It stands where the About
//! card does, over whatever shows, and shuts with esc, its Cancel or a click
//! outside it; what is typed in it is kept nowhere, so shutting it loses it.

use gpui::{
    App, ClickEvent, Context, Entity, FocusHandle, WeakEntity, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _,
    button::{Button, ButtonVariants as _},
    dialog::{Dialog, DialogFooter},
    input::{Enter, InputEvent, InputState, TextareaState},
    tooltip::Tooltip,
};

use super::Footplate;
use super::ask::SEND_WORDS;
use super::metrics::{RAIL_LABEL, RAIL_TILE};
use super::state::Left;
use super::ui::{
    input as kit_input, set_input_value, set_textarea_value, textarea as kit_textarea,
};
use crate::feedback;
use crate::theme::Palette;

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
        let back = window.focused(cx);
        let thanks_focus = cx.focus_handle();
        self.feedback = Some(Feedback {
            message,
            email,
            sending: false,
            said: None,
            sent: false,
            back,
            thanks_focus,
        });
        cx.notify();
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
                        // Under the About card the thanks are not drawn
                        // either: the card has the keys until it is shut,
                        // which hands them to the form.
                        if this.about.is_none() {
                            let (focus, handle) = (form.thanks_focus.clone(), this.handle);
                            cx.defer(move |cx| {
                                let _ = handle.update(cx, |_, window, cx| window.focus(&focus, cx));
                            });
                        }
                    }
                    Err(why) => form.said = Some(feedback::not_sent(&why)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The rail's Feedback, above the settings' gear, where feedback is
    /// offered: its word alone, in the size of the labels under the other
    /// tiles. It opens a form and is no place of the window, so it has no
    /// icon as those have, and takes the height of its label and no more:
    /// the foot does not scroll, and what it takes the tiles over it lose.
    pub(crate) fn feedback_tile(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("feedback")
            .debug_selector(|| "feedback tile".to_string())
            .role(gpui::Role::Button)
            .aria_label("Send feedback to yardr")
            .w(px(RAIL_TILE))
            .rounded_md()
            .flex()
            .items_center()
            .justify_center()
            .py(px(4.))
            .mb(px(4.))
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .when(self.feedback.is_some(), |el| el.bg(palette.open))
            .on_click(cx.listener(|this, _, window, cx| this.show_feedback(window, cx)))
            .tooltip(|window, cx| Tooltip::new("Send feedback to yardr").build(window, cx))
            .child(
                div()
                    .debug_selector(|| "feedback tile label".to_string())
                    .flex_none()
                    .text_size(px(RAIL_LABEL))
                    .line_height(px(12.))
                    .text_color(palette.faint)
                    .child("Feedback"),
            )
    }

    /// The form over the window as the kit's Dialog: the message, the email,
    /// what is sent said plainly under them, and Cancel and Send. A send that
    /// did not go says why in red under that, with the fields as they were;
    /// one that went leaves the card to say thanks, with Close.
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
        let dialog = dialog
            .w(rems(28.).to_pixels(window.rem_size()))
            .title("Feedback")
            .close_button(false)
            .overlay_closable(true)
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
                            .child(
                                div()
                                    .debug_selector(|| "feedback thanks".to_string())
                                    .child(THANKS),
                            ),
                    )
                })
                .footer(
                    DialogFooter::new().child(
                        Button::new("feedback close")
                            .outline()
                            .label("Close (esc)")
                            .debug_selector(|| "feedback close".to_string())
                            .tab_stop(false)
                            .on_click(move |_, window, cx| {
                                let _ = button_weak
                                    .update(cx, |this, cx| this.shut_feedback(window, cx));
                            }),
                    ),
                );
        }
        let blank = form.message.read(cx).value().trim().is_empty();
        let send = match (form.sending, blank) {
            (true, _) => "Sending…".to_string(),
            _ => SEND_WORDS.to_string(),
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
                        .gap_3()
                        .child(feedback_field(
                            MESSAGE_WORDS,
                            "feedback message",
                            &message,
                            palette,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_sm().text_color(palette.faint).child(EMAIL_WORDS))
                                .child(
                                    div()
                                        .debug_selector(|| "feedback email".to_string())
                                        .child(kit_input(&email)),
                                ),
                        )
                        .child(
                            div()
                                .debug_selector(|| "feedback plain".to_string())
                                .pr_4()
                                .text_sm()
                                .text_color(palette.faint)
                                .child(feedback::PLAIN),
                        )
                        .when_some(said.clone(), |el, said| {
                            el.child(
                                div()
                                    .debug_selector(|| "feedback said".to_string())
                                    .text_sm()
                                    .text_color(palette.warn)
                                    .child(said),
                            )
                        }),
                )
            })
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("feedback cancel")
                            .outline()
                            .label("Cancel (esc)")
                            .debug_selector(|| "feedback cancel".to_string())
                            .tab_stop(false)
                            .on_click(move |_, window, cx| {
                                let _ = cancel_weak
                                    .update(cx, |this, cx| this.shut_feedback(window, cx));
                            }),
                    )
                    .child(
                        Button::new("feedback send")
                            .primary()
                            .label(send)
                            .debug_selector(|| "feedback send".to_string())
                            .disabled(click.is_none())
                            .tab_stop(false)
                            .when_some(click, |el, click| el.on_click(click)),
                    ),
            )
    }
}

/// The message field of the form with its words over it.
fn feedback_field(
    words: &'static str,
    selector: &'static str,
    line: &Entity<TextareaState>,
    palette: Palette,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().text_color(palette.faint).child(words))
        .child(
            div()
                .debug_selector(move || selector.to_string())
                // `TextareaState::submit_on_enter` propagates `Enter` after
                // emitting `PressEnter`; consuming it here keeps gpui from
                // falling through to text input and inserting a line break.
                .on_action(|_: &Enter, _, _| {})
                .child(kit_textarea(line)),
        )
}
