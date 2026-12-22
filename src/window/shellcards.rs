//! The Shell cards switch in the Yard view's Agents & you (`yard.rs`'s
//! `agents_you_page`), in a group of its own: whether the yardmaster may
//! file a card that runs one shell command on the yard's machine. It stands as the yard tells it
//! (`Model::shell_cards`), for the operator's window alone, since the yard
//! tells it to no one else. Off goes at once; on is weighty, so the switch
//! opens the popover that asks first (`agents::confirm_popover`), floated at
//! the switch by `agents::kit_hang`, and only its Turn on sends `SetSwitch`
//! with `weighed`. A yard at an address that tells the setting turns it
//! the same way: the yard serves `SetSwitch` on its listener to a device
//! of the operator, so the switch goes by the call wherever the window
//! reaches the yard from. One that does not tell it keeps its read-only row.

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*};

use super::Footplate;
use super::agents::{CONFIRM_TALL, Question, confirm_popover, kit_hang, switch_control};
use super::chrome::{fault_line, field_row, noted, setting_help, under_row};
use super::state::SwitchFor;
use super::ui::{group, setting_note};
use crate::model::{SHELL_CARDS, SHELL_CARDS_SENTENCE};
use crate::theme::Palette;

/// The key the switch's place is kept by among the window's floated panels.
const SPOT: &str = "shell cards switch spot";

/// The row's label.
pub(crate) const NAME: &str = "Shell cards";

impl Footplate {
    /// Its group on Agents & you, or none where it is not drawn
    /// ([`Footplate::shell_cards_shown`]). A yard at an address that told the
    /// setting has a live switch too; one that did not keeps its read-only
    /// state, with where it is changed. The sentence stays under the switch,
    /// since it is what the switch is turned on under.
    pub(crate) fn shell_cards_row(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let on = self.shell_cards_shown()?;
        let model = self.model.as_ref()?;
        let can_turn = match self.switch_for() {
            SwitchFor::Near(_) => true,
            SwitchFor::Far => model.shell_cards().is_some(),
            SwitchFor::NoHome => false,
        };
        let control = if can_turn {
            let switch = switch_control(
                "shell cards switch".to_string(),
                on,
                match on {
                    true => "Turn Off".to_string(),
                    false => "Turn On…".to_string(),
                },
                Some(cx.listener(move |this, _: &bool, window, cx| {
                    // The kit's Switch focuses itself on a click: the
                    // window's keys go back to the window.
                    window.focus(&this.focus, cx);
                    this.shell_cards_pull(cx);
                })),
            );
            let popover = self.shell_cards_confirm.then(|| {
                confirm_popover(
                    Question::new(
                        "shell cards confirm".to_string(),
                        SHELL_CARDS_SENTENCE.to_string(),
                        self.panel_spots.hang(SPOT, CONFIRM_TALL),
                    ),
                    "turn on",
                    "Turn On",
                    false,
                    palette,
                    cx,
                    Footplate::shell_cards_cancel,
                    |this, cx| this.shell_cards_turn(true, cx),
                )
            });
            kit_hang(
                div().flex_none().child(switch),
                SPOT.to_string(),
                &self.panel_spots,
                popover,
            )
            .into_any_element()
        } else {
            div()
                .debug_selector(|| "shell cards state".to_string())
                .flex_none()
                .child(match on {
                    true => "On",
                    false => "Off",
                })
                .into_any_element()
        };
        let help = match (self.shell_cards_busy, can_turn) {
            (Some(turning), _) => Some(setting_help(
                "shell cards busy",
                match turning {
                    true => "Turning on\u{2026}",
                    false => "Turning off\u{2026}",
                },
                palette,
            )),
            (None, false) => Some(setting_help(
                "shell cards where",
                format!(
                    "Changed on {}, with yardr settings set {SHELL_CARDS}",
                    self.yard
                ),
                palette,
            )),
            (None, true) => None,
        };
        let row = field_row("shell cards", NAME, help, control, (true, false), palette);
        let sentence = setting_note("shell cards sentence", SHELL_CARDS_SENTENCE, palette);
        Some(
            group("shell cards group", palette)
                .child(noted(row))
                .children(model.shell_cards_said().map(|said| {
                    under_row(fault_line("shell cards said", said.to_string(), palette))
                }))
                .child(under_row(sentence)),
        )
    }

    /// Where the switch stands, where its row is drawn: for the operator's
    /// window, on an entry that names a yard home, and not while the yard is
    /// away, since what the yard last told may no longer stand.
    pub(crate) fn shell_cards_shown(&self) -> Option<bool> {
        let model = self.model.as_ref()?;
        let drawn = model.shell_cards_offered()
            && self.down.is_none()
            && !matches!(self.switch_for(), SwitchFor::NoHome);
        drawn.then(|| model.shell_cards().unwrap_or(false))
    }

    /// A press on the switch: on turns off at once; off asks first, and
    /// sends nothing until the popover's Turn on. Nothing while a change is
    /// underway.
    pub(crate) fn shell_cards_pull(&mut self, cx: &mut Context<Self>) {
        if self.shell_cards_busy.is_some() {
            return;
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let can_turn = match self.switch_for() {
            SwitchFor::Near(_) => true,
            SwitchFor::Far => model.shell_cards().is_some(),
            SwitchFor::NoHome => false,
        };
        if !model.shell_cards_offered() || !can_turn {
            return;
        }
        match model.shell_cards().unwrap_or(false) {
            true => self.shell_cards_turn(false, cx),
            // A press on the switch with the popover open first shuts it
            // as a press outside it, then opens it again here: it stays.
            false => {
                self.shell_cards_confirm = true;
                cx.notify();
            }
        }
    }

    /// The popover's Cancel, esc, or a press outside it: nothing is sent.
    pub(crate) fn shell_cards_cancel(&mut self, cx: &mut Context<Self>) {
        self.shell_cards_confirm = false;
        cx.notify();
    }

    /// Sends the switch's change: on with `weighed`, which only the
    /// popover's Turn on calls for, off with none. The switch then stands
    /// as the yard answers it; a refusal, or no answer, is said under the
    /// row and the switch stays as it was told.
    pub(crate) fn shell_cards_turn(&mut self, on: bool, cx: &mut Context<Self>) {
        self.shell_cards_confirm = false;
        if self.shell_cards_busy.is_some() {
            return;
        }
        self.shell_cards_busy = Some(on);
        cx.notify();
        self.ask(
            cx,
            move |client, me| client.set_switch(SHELL_CARDS, on, me, on),
            move |this, changed, cx| {
                this.shell_cards_busy = None;
                if let Some(model) = this.model.as_mut() {
                    match changed {
                        Ok(change) => model.shell_cards_set(&change),
                        Err(err) => model.shell_cards_refused(&err),
                    }
                }
                cx.notify();
            },
        );
    }
}
