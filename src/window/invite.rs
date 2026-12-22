//! The Teammates pane's Invite form: a name, an address, a role and, for a
//! member, whether they may write to the crew, floating from the pane's
//! Invite… button (look.md's float, by `agents::kit_hang`). The form words
//! nothing itself: under its fields stand the invite card's own sentences,
//! which `InviteTeammate` answers with `preview` on every change, the newest
//! answer kept by a count of the asks. Review… files the card
//! (`InviteTeammate` without `preview`) and opens it in Decide once the queue
//! holds it, where its approval is the card's own.

use std::time::Duration;

use gpui::{
    Context, Div, Entity, Focusable, FontWeight, InteractiveElement, MouseDownEvent, ParentElement,
    Styled, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _,
    input::{InputEvent, InputState},
};

use super::Footplate;
use super::agents::{EDIT_LABEL, EDIT_TALL, form, kit_hang, popped, switch_control};
use super::keys::{MAC, spell};
use super::metrics::grown;
use super::ui::{self, input as kit_input, set_input_value, tip_of, tipped};
use crate::api::Invite;
use crate::model::{self, Effect, Selected, Width};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_SECTION};

/// How long the form stands still before its preview is asked.
pub(crate) const PREVIEW_PAUSE: Duration = Duration::from_millis(250);

/// How wide the form floats.
const INVITE_WIDE: f32 = 420.;

/// What the form's two roles are called, as the card's `--role` names them,
/// with the selectors and the words of their segments.
const ROLES: [(&str, &str, &str); 2] = [
    ("member", "teammates invite member", "Member"),
    ("operator", "teammates invite operator", "Operator"),
];

/// The selector the form, and the Invite button it floats from, stand under.
pub(crate) const INVITE_SPOT: &str = "teammates invite";

/// The Invite form while it stands open, for the yard it was opened in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InviteDraft {
    /// The following session it was opened in: what it files is that yard's.
    pub session: u64,
    /// `member` or `operator`; a member by default, as the card's is.
    pub role: &'static str,
    /// Whether a member may write to the crew; no by default, as the card's.
    pub crew_talk: bool,
    /// The count of previews asked: an answer to an older one is dropped.
    pub asked: u64,
    /// A preview is with the yard and not answered yet.
    pub asking: bool,
    /// The card's sentences, as the newest preview answered them.
    pub does: Vec<String>,
    /// The newest preview's refusal, in the yard's words.
    pub preview_refused: Option<String>,
    /// The filing is with the yard and not answered yet: no second goes.
    pub filing: bool,
    /// What the last Review that filed nothing says, at the form's foot.
    pub not_filed: Option<String>,
}

impl InviteDraft {
    fn new(session: u64) -> Self {
        InviteDraft {
            session,
            role: ROLES[0].0,
            crew_talk: false,
            asked: 0,
            asking: false,
            does: Vec::new(),
            preview_refused: None,
            filing: false,
            not_filed: None,
        }
    }
}

/// The invite the form holds: the name and address trimmed, and crew-talk
/// for a member alone, since an operator always may. None while the name or
/// the address is empty, which the yard is not asked about.
pub(crate) fn invite_of(name: &str, email: &str, role: &str, crew_talk: bool) -> Option<Invite> {
    let (name, email) = (name.trim(), email.trim());
    if name.is_empty() || email.is_empty() {
        return None;
    }
    Some(Invite {
        name: name.to_string(),
        email: email.to_string(),
        role: role.to_string(),
        crew_talk: role == "member" && crew_talk,
    })
}

/// The form's two fields, made once with the window: Enter in either
/// reviews, and each change asks the preview again.
pub(crate) fn invite_fields(
    window: &mut Window,
    cx: &mut Context<Footplate>,
) -> (Entity<InputState>, Entity<InputState>) {
    let field = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Footplate>| {
        let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        cx.subscribe_in(
            &state,
            window,
            |this: &mut Footplate, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.review_invite(cx),
                InputEvent::Change => this.preview_invite(cx),
                _ => {}
            },
        )
        .detach();
        state
    };
    (
        field("eve", window, cx),
        field("eve@example.net", window, cx),
    )
}

impl Footplate {
    /// Opens the Invite form, empty, with the focus in its name: on the
    /// Teammates pane alone, of the operator's window.
    pub(crate) fn open_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.people_shown() == Some(Selected::Teammates)
            && (self.model.as_ref()).is_some_and(|m| m.is_operator() && !m.teammates_too_old());
        if !shown || self.invite.is_some() {
            return;
        }
        self.invite = Some(InviteDraft::new(self.session));
        window.focus(&self.invite_name.focus_handle(cx), cx);
        cx.notify();
    }

    /// Shuts the Invite form with nothing filed, and forgets what was
    /// typed. The keys go back to the window.
    pub(crate) fn shut_invite(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.invite.take().is_none() {
            return;
        }
        set_input_value(self.handle, &self.invite_name, String::new(), cx);
        set_input_value(self.handle, &self.invite_email, String::new(), cx);
        if let Some(window) = window {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The invite the form holds now, if it holds a name and an address.
    fn invite_typed(&self, cx: &Context<Self>) -> Option<Invite> {
        let draft = self.invite.as_ref()?;
        invite_of(
            &self.invite_name.read(cx).value(),
            &self.invite_email.read(cx).value(),
            draft.role,
            draft.crew_talk,
        )
    }

    /// Picks the role, and asks the preview again.
    pub(crate) fn pick_invite_role(&mut self, role: &'static str, cx: &mut Context<Self>) {
        if let Some(draft) = self.invite.as_mut() {
            draft.role = role;
        }
        self.preview_invite(cx);
    }

    /// Turns a member's crew-talk, and asks the preview again.
    pub(crate) fn turn_invite_crew_talk(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(draft) = self.invite.as_mut() {
            draft.crew_talk = on;
        }
        self.preview_invite(cx);
    }

    /// Asks the yard for the card's sentences for what the form holds now,
    /// filing nothing, once the form has stood still for [`PREVIEW_PAUSE`]:
    /// a word typed asks once, not once a letter. An older ask's answer is
    /// dropped when it comes. With no name or no address typed nothing is
    /// asked and nothing stands.
    pub(crate) fn preview_invite(&mut self, cx: &mut Context<Self>) {
        let typed = self.invite_typed(cx).is_some();
        let Some(draft) = self.invite.as_mut() else {
            return;
        };
        draft.asked += 1;
        draft.not_filed = None;
        if !typed {
            draft.asking = false;
            draft.does.clear();
            draft.preview_refused = None;
            cx.notify();
            return;
        }
        draft.asking = true;
        let asked = draft.asked;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PREVIEW_PAUSE).await;
            this.update(cx, |this, cx| this.send_preview(asked, cx))
                .ok();
        })
        .detach();
    }

    /// Sends the preview `asked` stood for, if nothing changed since.
    fn send_preview(&mut self, asked: u64, cx: &mut Context<Self>) {
        let invite = self.invite_typed(cx);
        let Some((draft, invite)) = self
            .invite
            .as_ref()
            .filter(|draft| draft.asked == asked)
            .zip(invite)
        else {
            return;
        };
        let session = draft.session;
        self.ask_in(
            session,
            cx,
            move |client, me| client.invite_teammate(&invite, true, me),
            move |this, answered, cx| {
                let Some(draft) = (this.invite.as_mut())
                    .filter(|draft| draft.session == session && draft.asked == asked)
                else {
                    return;
                };
                draft.asking = false;
                match answered {
                    Ok(preview) => {
                        draft.does = preview.does;
                        draft.preview_refused = None;
                    }
                    Err(err) => {
                        draft.does.clear();
                        draft.preview_refused = Some(err.to_string());
                    }
                }
                cx.notify();
            },
        );
    }

    /// Files the invite card for what the form holds, and opens it in
    /// Decide once the queue holds it; the form shuts. A refusal stays at
    /// the form's foot in the yard's words, and a call that ended without
    /// an answer reads the queue again and is never said to be filed or
    /// not. Nothing underway is filed twice.
    pub(crate) fn review_invite(&mut self, cx: &mut Context<Self>) {
        let invite = self.invite_typed(cx);
        let Some(draft) = self.invite.as_mut() else {
            return;
        };
        let Some(invite) = invite else {
            return;
        };
        if draft.filing {
            return;
        }
        draft.filing = true;
        draft.not_filed = None;
        let session = draft.session;
        cx.notify();
        let name = invite.name.clone();
        self.ask_in(
            session,
            cx,
            move |client, me| client.invite_teammate(&invite, false, me),
            move |this, filed, cx| {
                let open = this.invite.as_ref().is_some_and(|d| d.session == session);
                match filed {
                    Ok(filed) => {
                        if open {
                            this.shut_invite(None, cx);
                        }
                        this.done_in(session, model::invited_line(&name, &filed), cx);
                        this.change_in(session, cx, |m| m.invite_filed(&filed.bead, filed.ask));
                        this.invite_card_in(session, cx);
                    }
                    Err(err) => {
                        if let Some(draft) = this.invite.as_mut().filter(|_| open) {
                            draft.filing = false;
                            draft.not_filed = Some(model::not_filed(&err));
                        }
                        if model::filing_unknown(&err) {
                            this.run_in(session, vec![Effect::Asks(Width::Open)], cx);
                        }
                        cx.notify();
                    }
                }
            },
        );
    }

    /// Opens in Decide the invite card Review filed, once the open asks of
    /// the yard of the following `session` hold it, as a press on its row
    /// would. Only while the Teammates pane still shows: a person who went
    /// elsewhere meanwhile is not taken from there, and the pane's line
    /// says where the card stands.
    pub(crate) fn invite_card_in(&mut self, session: u64, cx: &mut Context<Self>) {
        if session != self.session {
            return;
        }
        let shown = self.people_shown() == Some(Selected::Teammates);
        let Some(model) = self.model.as_mut() else {
            return;
        };
        if !shown {
            model.drop_invite_card();
            return;
        }
        if let Some((bead, ask)) = model.invite_card_ready() {
            self.open_card(bead, ask, cx);
            // It opens as the yard files it, whatever is pressed then.
            self.card_shows(cx);
            self.filed_from = Some(crate::model::Show::Teammates);
        }
    }

    /// The debug build's teammates-invite shot: the Invite form open over
    /// the Teammates pane, eve typed as a member, and its preview asked.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::env::var("FOOTPLATE_SHOT").as_deref() != Ok("teammates-invite")
            || self.invite.is_some()
        {
            return;
        }
        self.open_invite(window, cx);
        if self.invite.is_none() {
            return;
        }
        self.invite_name
            .update(cx, |field, cx| field.set_value("eve", window, cx));
        self.invite_email.update(cx, |field, cx| {
            field.set_value("eve@example.net", window, cx)
        });
        self.preview_invite(cx);
    }

    /// The Invite button of the Teammates pane's head, with the form
    /// floating from it while it stands open.
    pub(crate) fn invite_control(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let button = tipped(
            ui::button_bezel(INVITE_SPOT, "Invite\u{2026}"),
            INVITE_SPOT,
            tip_of("Invite Teammate", Some(spell("n", MAC))),
        )
        .tab_stop(false)
        .on_click(cx.listener(|this, _, window, cx| this.open_invite(window, cx)));
        let panel = self
            .invite
            .as_ref()
            .filter(|draft| draft.session == self.session)
            .map(|draft| self.invite_panel(draft, palette, cx));
        kit_hang(
            div().flex_none().child(button),
            INVITE_SPOT.to_string(),
            &self.panel_spots,
            panel,
        )
    }

    /// The Invite form on the kit's popover surface: the name and the
    /// address, the role as the kit's segmented control, a member's
    /// crew-talk as the kit's switch, then the card's sentences as the
    /// newest preview answered them (or its refusal, in red), and at its foot
    /// what the last Review that filed nothing says, Cancel and Review. A
    /// press outside it shuts it with nothing filed.
    fn invite_panel(&self, draft: &InviteDraft, palette: Palette, cx: &mut Context<Self>) -> Div {
        let field = |label: &'static str, control: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .child(
                    grown(EDIT_LABEL)
                        .debug_selector(move || format!("teammates invite label {label}"))
                        .flex_none()
                        .text_size(rems(TYPE_LABEL))
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(control))
        };
        let input = |selector: &'static str, state: &Entity<InputState>| {
            div()
                .debug_selector(move || selector.to_string())
                .child(kit_input(state))
                .into_any_element()
        };
        let roles = ui::segmented(
            "teammates invite role",
            &ROLES.map(|(_, selector, word)| (selector, word, None)),
            (ROLES.iter().position(|(role, _, _)| *role == draft.role)).unwrap_or(0),
            cx.listener(|this, at: &usize, _, cx| {
                if let Some((role, _, _)) = ROLES.get(*at) {
                    this.pick_invite_role(role, cx)
                }
            }),
        )
        .into_any_element();
        let mut lines = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .px_3p5()
            .pt_2p5()
            .pb_3()
            .child(field(
                "Name",
                input("teammates invite name", &self.invite_name),
            ))
            .child(field(
                "Address",
                input("teammates invite email", &self.invite_email),
            ))
            .child(field("Role", div().flex().child(roles).into_any_element()));
        if draft.role == "member" {
            let on = draft.crew_talk;
            let switch = switch_control(
                "teammates invite crew talk".to_string(),
                on,
                String::new(),
                Some(cx.listener(move |this, _: &bool, window, cx| {
                    // The switch takes focus from the fields: the window
                    // keeps the keys, so that esc still shuts.
                    window.focus(&this.focus, cx);
                    this.turn_invite_crew_talk(!on, cx);
                })),
            );
            lines = lines.child(field(
                "Crew Talk",
                div().flex().child(switch).into_any_element(),
            ));
        }
        let mut said = div()
            .debug_selector(|| "teammates invite does".to_string())
            .flex()
            .flex_col()
            .gap_1()
            .text_size(rems(TYPE_BODY));
        if let Some(refused) = &draft.preview_refused {
            said = said.child(
                div()
                    .debug_selector(|| "teammates invite refused".to_string())
                    .text_color(palette.warn)
                    .child(refused.clone()),
            );
        } else {
            for (place, line) in draft.does.iter().enumerate() {
                said = said.child(
                    div()
                        .debug_selector(move || format!("teammates invite does {place}"))
                        .text_color(match draft.asking {
                            true => palette.faint,
                            false => palette.text,
                        })
                        .child(line.clone()),
                );
            }
        }
        let lines = lines.child(said);
        let typed = !self.invite_name.read(cx).value().trim().is_empty()
            && !self.invite_email.read(cx).value().trim().is_empty();
        let cancel = ui::focus_ring(
            ui::button_bezel("teammates invite cancel", "Cancel"),
            palette,
        )
        .on_click(cx.listener(|this, _, window, cx| this.shut_invite(Some(window), cx)));
        let review = ui::focus_ring(
            ui::button_filled("teammates invite review", "Review\u{2026}"),
            palette,
        )
        .disabled(!typed || draft.filing)
        .loading(draft.filing)
        .on_click(cx.listener(|this, _, _, cx| this.review_invite(cx)));
        let hang = self.panel_spots.hang(INVITE_SPOT, EDIT_TALL);
        let foot = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1p5()
            .px_3p5()
            .py_2p5()
            .border_t_1()
            .border_color(palette.line)
            .children(draft.not_filed.clone().map(|words| {
                div()
                    .id("not filed")
                    .debug_selector(|| "teammates invite not filed".to_string())
                    .flex_none()
                    .max_h(hang.most.height * 0.5)
                    .overflow_y_scroll()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.warn)
                    .child(words)
            }))
            .child(
                div()
                    .pt_0p5()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(cancel)
                    .child(review),
            );
        let title = div()
            .debug_selector(|| "teammates invite title".to_string())
            .flex_none()
            .px_3p5()
            .pt_3()
            .text_size(rems(TYPE_SECTION))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Invite Teammate");
        let el = form(div())
            .debug_selector(|| "teammates invite panel".to_string())
            .occlude()
            .w(px(INVITE_WIDE))
            .flex()
            .flex_col()
            .text_size(rems(TYPE_LABEL))
            .text_color(palette.text)
            .font_weight(FontWeight::NORMAL)
            .on_mouse_down_out(
                cx.listener(|this, _: &MouseDownEvent, _, cx| this.shut_invite(None, cx)),
            )
            .child(title)
            .child(lines.id("lines").min_h_0().overflow_y_scroll())
            .child(foot);
        popped(el, "teammates invite panel", hang, palette, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form asks the yard nothing while the name or the address is
    /// empty; what it sends is trimmed, and an operator always may write to
    /// the crew, so crew-talk is sent for a member alone.
    #[test]
    fn the_invite_is_what_the_form_holds_trimmed_and_crew_talk_is_a_member_s() {
        assert_eq!(invite_of("", "eve@example.net", "member", false), None);
        assert_eq!(invite_of("eve", "  ", "member", false), None);
        assert_eq!(
            invite_of(" eve ", " eve@example.net ", "member", true),
            Some(Invite {
                name: "eve".into(),
                email: "eve@example.net".into(),
                role: "member".into(),
                crew_talk: true,
            })
        );
        assert_eq!(
            invite_of("eve", "eve@example.net", "operator", true).map(|i| i.crew_talk),
            Some(false)
        );
        // A new form is a member's with no crew-talk, as the card's
        // defaults are.
        let draft = InviteDraft::new(3);
        assert_eq!((draft.role, draft.crew_talk), ("member", false));
    }
}
