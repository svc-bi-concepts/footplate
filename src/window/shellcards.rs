//! The yard's switches in the Yard view's Agents & You (`yard.rs`'s
//! `agents_you_page`), each a row of one group, drawn from one row of
//! `model::YARD_SWITCHES`: Shell cards and General cards, whether the
//! yardmaster may file a card that runs one shell command on the yard's
//! machine, or a yardr command with no card of its own; and Upgrade
//! notices, whether the yard mails of a new release. Each stands as the
//! yard tells it (`Model::switch_offered`), for the operator's window alone,
//! since the yard tells it to no one else. Off goes at once, and so does on
//! where it is not weighty; where it is, the switch opens the popover that
//! asks first (`agents::confirm_popover`), floated at the switch by
//! `agents::kit_hang`, and only its Turn On sends `SetSwitch` with
//! `weighed`. A yard at an address that tells a setting turns it the same
//! way: the yard serves `SetSwitch` on its listener to a device of the
//! operator, so the switch goes by the call wherever the window reaches the
//! yard from. A key the yard does not tell is one nobody has set on a yard
//! of this machine, and stands at the yard's default; at an address the
//! yard is from before the switch and has no row for it, but for Shell
//! cards, whose row is then read-only.

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*};

use super::Footplate;
use super::agents::{CONFIRM_TALL, Question, confirm_popover, kit_hang, switch_control};
use super::chrome::{fault_line, field_row, noted, setting_help, under_row};
use super::state::SwitchFor;
use super::ui::{group, setting_note};
use super::words::capital;
use crate::model::{YARD_SWITCHES, YardSwitch};
use crate::theme::Palette;

impl Footplate {
    /// The group of the yard's switches on Agents & You, or none where no
    /// row of it is drawn ([`Footplate::yard_switches_shown`]).
    pub(crate) fn yard_switches_group(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let switches = self.yard_switches_shown();
        (!switches.is_empty()).then(|| {
            group("yard switches group", palette).children(
                (switches.into_iter().enumerate()).map(|(at, (switch, on))| {
                    self.yard_switch_row(switch, on, at == 0, palette, cx)
                }),
            )
        })
    }

    /// The row of `switch`, which stands `on` or off. A yard at an address
    /// that told the setting has a live switch too; one that did not keeps
    /// its read-only state, with where it is changed. The sentence stays
    /// under the switch, since it is what the switch is turned on under.
    fn yard_switch_row(
        &self,
        switch: &'static YardSwitch,
        on: bool,
        first: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        // What the row and its pieces are found by: "shell cards".
        let selector = switch.name.to_lowercase();
        let part = |part: &str| format!("{selector} {part}");
        let can_turn = self.yard_switch_turns(switch);
        let control = if can_turn {
            let control = switch_control(
                part("switch"),
                on,
                match (on, switch.asks) {
                    (true, _) => "Turn Off".to_string(),
                    (false, true) => "Turn On…".to_string(),
                    (false, false) => "Turn On".to_string(),
                },
                Some(cx.listener(move |this, _: &bool, window, cx| {
                    // The kit's Switch focuses itself on a click: the
                    // window's keys go back to the window.
                    window.focus(&this.focus, cx);
                    this.yard_switch_pull(switch, cx);
                })),
            );
            let spot = part("switch spot");
            let popover = (self.yard_switch_confirm == Some(switch.key)).then(|| {
                confirm_popover(
                    Question::new(
                        part("confirm"),
                        switch.sentence.to_string(),
                        self.panel_spots.hang(&spot, CONFIRM_TALL),
                    ),
                    "turn on",
                    "Turn On",
                    false,
                    palette,
                    cx,
                    Footplate::yard_switch_cancel,
                    move |this, cx| this.yard_switch_turn(switch, true, cx),
                )
            });
            kit_hang(
                div().flex_none().child(control),
                spot,
                &self.panel_spots,
                popover,
            )
            .into_any_element()
        } else {
            let state = part("state");
            div()
                .debug_selector(move || state)
                .flex_none()
                .child(match on {
                    true => "On",
                    false => "Off",
                })
                .into_any_element()
        };
        let help = match (self.yard_switch_busy.get(switch.key), can_turn) {
            (Some(turning), _) => Some(setting_help(
                &part("busy"),
                match turning {
                    true => "Turning on\u{2026}",
                    false => "Turning off\u{2026}",
                },
                palette,
            )),
            (None, false) => Some(setting_help(
                &part("where"),
                format!(
                    "Changed on {}, with yardr settings set {}",
                    self.yard, switch.key
                ),
                palette,
            )),
            (None, true) => None,
        };
        let row = field_row(
            &selector,
            switch.name,
            help,
            control,
            (first, false),
            palette,
        );
        let said = (self.model.as_ref()).and_then(|model| model.switch_said(switch.key));
        div()
            .w_full()
            .child(noted(row))
            .children(said.map(|said| under_row(fault_line(&part("said"), capital(said), palette))))
            .child(under_row(setting_note(
                &part("sentence"),
                switch.sentence,
                palette,
            )))
    }

    /// The switches whose rows are drawn, in the table's order, each with
    /// where it stands.
    pub(crate) fn yard_switches_shown(&self) -> Vec<(&'static YardSwitch, bool)> {
        YARD_SWITCHES
            .iter()
            .filter_map(|switch| Some((switch, self.yard_switch_shown(switch)?)))
            .collect()
    }

    /// Where `switch` stands, where its row is drawn: for the
    /// operator's window, on an entry that names a yard home, and not while
    /// the yard is away, since what the yard last told may no longer stand.
    pub(crate) fn yard_switch_shown(&self, switch: &YardSwitch) -> Option<bool> {
        let near = match self.switch_for() {
            SwitchFor::Near(_) => true,
            SwitchFor::Far => false,
            SwitchFor::NoHome => return None,
        };
        if self.down.is_some() {
            return None;
        }
        self.model.as_ref()?.switch_offered(switch, near)
    }

    /// Whether this window turns `switch`: on a yard of this machine, and
    /// on one at an address that told its key.
    fn yard_switch_turns(&self, switch: &YardSwitch) -> bool {
        match self.switch_for() {
            SwitchFor::Near(_) => true,
            SwitchFor::Far => {
                (self.model.as_ref()).is_some_and(|model| model.switch_told(switch.key).is_some())
            }
            SwitchFor::NoHome => false,
        }
    }

    /// A press on `switch`: it turns at once, but for an on that asks
    /// first, which sends nothing until the popover's Turn On. Nothing
    /// while a change of it is underway.
    pub(crate) fn yard_switch_pull(&mut self, switch: &'static YardSwitch, cx: &mut Context<Self>) {
        if self.yard_switch_busy.contains_key(switch.key) || !self.yard_switch_turns(switch) {
            return;
        }
        let Some(on) = self.yard_switch_shown(switch) else {
            return;
        };
        match !on && switch.asks {
            // A press on the switch with the popover open first shuts it
            // as a press outside it, then opens it again here: it stays.
            true => {
                self.yard_switch_confirm = Some(switch.key);
                cx.notify();
            }
            false => self.yard_switch_turn(switch, !on, cx),
        }
    }

    /// The popover's Cancel, esc, or a press outside it: nothing is sent.
    pub(crate) fn yard_switch_cancel(&mut self, cx: &mut Context<Self>) {
        self.yard_switch_confirm = None;
        cx.notify();
    }

    /// Sends the change of `switch`: with `weighed` for an on that asks
    /// first, which only the popover's Turn On calls for, and else with
    /// none. The switch then stands as the yard answers it; a refusal, or
    /// no answer, is said under the row and the switch stays as it was told.
    pub(crate) fn yard_switch_turn(
        &mut self,
        switch: &'static YardSwitch,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        self.yard_switch_confirm = None;
        if self.yard_switch_busy.contains_key(switch.key) {
            return;
        }
        self.yard_switch_busy.insert(switch.key, on);
        cx.notify();
        self.ask(
            cx,
            move |client, me| client.set_switch(switch.key, on, me, on && switch.asks),
            move |this, changed, cx| {
                this.yard_switch_busy.remove(switch.key);
                if let Some(model) = this.model.as_mut() {
                    match changed {
                        Ok(change) => model.switch_set(switch, change.is),
                        Err(err) => model.switch_refused(switch, on, &err),
                    }
                }
                cx.notify();
            },
        );
    }
}
