//! What a person can put right without a terminal where the window shows the
//! command for it: a crew member that is not running, the yard's web view, a
//! grant that is taken back, and a linked yard that is sent no mail. For a
//! yard of this machine the button runs that command by the switch's yardr, as
//! the operator. A yard at an address takes none of them from here: its
//! yardmaster is asked, where one can answer, and the command stays to copy
//! where not.
use gpui::{Context, Div, ParentElement as _, Styled as _, div};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::Button;

use super::Footplate;
use super::build;
use super::ui::{self, button_bezel};
use crate::model;
use crate::theme::Palette;

/// One thing to put right.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mend {
    /// Starts a crew member, one that was given up on too.
    Crew(String),
    /// Starts the yard's web view, as the window's user, so that what opens
    /// there is theirs to act in.
    WebView,
    /// Opens the web view in this machine's browser as the window's user,
    /// which gives the browser the view's cookie: it is served no page of
    /// theirs before.
    Browser,
    /// Takes one call of a source back from its holder.
    Grant {
        source: String,
        call: String,
        crew: String,
        group: String,
        as_user: String,
    },
    /// Lets mail through to a linked yard.
    PeerMail(String),
}

impl Mend {
    /// The one `command` names, of those the model says beside a mail or a
    /// conversation: a crew member that stopped or failed to start is
    /// started, whichever of the two it is.
    pub(crate) fn of(command: &str) -> Option<Self> {
        let words: Vec<&str> = command.split(' ').collect();
        match words.as_slice() {
            ["yardr", "crew", "start" | "show", name] => Some(Mend::Crew(name.to_string())),
            ["yardr", "peer", "allow", peer, "--send", "mail"] => {
                Some(Mend::PeerMail(peer.to_string()))
            }
            _ => None,
        }
    }

    /// The command's words, and the names it is given.
    fn command(&self, me: &str) -> (Vec<String>, Vec<String>) {
        let all = |of: &[&str]| of.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        match self {
            Mend::Crew(name) => (all(&["crew", "start"]), vec![name.clone()]),
            Mend::WebView => (all(&["web", "start", &format!("--as={me}")]), Vec::new()),
            Mend::Browser => (all(&["web", "open"]), Vec::new()),
            Mend::Grant {
                source,
                call,
                crew,
                group,
                as_user,
            } => {
                let mut words = all(&["source", "revoke"]);
                words.push(match crew.is_empty() {
                    false => format!("--crew={crew}"),
                    true => format!("--group={group}"),
                });
                if !as_user.is_empty() {
                    words.push(format!("--as={as_user}"));
                }
                (words, vec![source.clone(), call.clone()])
            }
            Mend::PeerMail(peer) => (all(&["peer", "allow", "--send=mail"]), vec![peer.clone()]),
        }
    }

    /// What the toast says once it is done.
    fn done(&self) -> String {
        match self {
            Mend::Crew(name) => format!("{name} is starting"),
            Mend::WebView => "The web view is started".to_string(),
            Mend::Browser => "This browser may open the yard’s pages now".to_string(),
            Mend::Grant { source, call, .. } => {
                format!("{} may not call {source}’s {call} any more", self.holder())
            }
            Mend::PeerMail(peer) => format!("Mail to {peer} is allowed"),
        }
    }

    fn failed(&self) -> String {
        match self {
            Mend::Crew(name) => format!("{name} was not started"),
            Mend::WebView => "The web view was not started".to_string(),
            Mend::Browser => "The browser was not let in".to_string(),
            Mend::Grant { source, call, .. } => format!("{source}’s {call} was not taken back"),
            Mend::PeerMail(peer) => format!("Mail to {peer} is not allowed yet"),
        }
    }

    fn holder(&self) -> &str {
        match self {
            Mend::Grant { crew, group, .. } if crew.is_empty() => group,
            Mend::Grant { crew, .. } => crew,
            _ => "",
        }
    }

    /// What the yardmaster of a yard at an address is asked; none where it is
    /// not theirs to do.
    fn asked(&self) -> Option<String> {
        match self {
            Mend::Grant {
                source,
                call,
                as_user,
                ..
            } => {
                let as_user = match as_user.is_empty() {
                    true => String::new(),
                    false => format!(" as {as_user}"),
                };
                Some(format!(
                    "Please take the call {call} of the source {source}{as_user} back from {}.",
                    self.holder()
                ))
            }
            Mend::PeerMail(peer) => Some(format!(
                "Please ask me on a card to let mail from this yard through to the linked yard {peer}."
            )),
            Mend::Crew(name) if name != model::YARDMASTER => {
                Some(format!("Please start the crew member {name}."))
            }
            Mend::Crew(_) | Mend::WebView | Mend::Browser => None,
        }
    }
}

impl Footplate {
    /// The button that puts `what` right, called `label`: here, or by the
    /// yardmaster. None where neither can, and for anyone but the operator.
    pub(crate) fn mend_button(
        &self,
        selector: String,
        label: &'static str,
        what: Mend,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let model = self.model.as_ref().filter(|model| model.is_operator())?;
        if self.switch_yardr().is_some() {
            let busy = self.mending.is_some();
            let label = match self.mending.as_ref() == Some(&what) {
                true => "One Moment…",
                false => label,
            };
            return Some(
                button_bezel(selector, label)
                    .disabled(busy || self.reconnecting())
                    .on_click(cx.listener(move |this, _, _, cx| this.mend(what.clone(), cx))),
            );
        }
        // One of this machine whose yardr is not found yet is asked nothing.
        let far = matches!(self.switch_for(), super::state::SwitchFor::Far);
        let words = what.asked().filter(|_| far)?;
        if !model.can_write(model::YARDMASTER) || self.yardmaster_line().is_none() {
            return None;
        }
        Some(
            button_bezel(selector, build::ASK_YARDMASTER)
                .disabled(self.reconnecting())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.ask_yardmaster_for(&words, window, cx)
                })),
        )
    }

    fn mend(&mut self, what: Mend, cx: &mut Context<Self>) {
        let (Some(mut yardr), Some(model)) = (self.switch_yardr(), self.model.as_ref()) else {
            return;
        };
        if self.mending.is_some() {
            return;
        }
        let me = model.me().to_string();
        yardr.actor = Some(me.clone());
        self.grant_asked = None;
        self.mending = Some(what.clone());
        cx.notify();
        let (words, names) = what.command(&me);
        let session = self.session;
        self.ask_in(
            session,
            cx,
            move |_, _| {
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                yardr.mend(&words, &names)
            },
            move |this, answer, cx| {
                let open = this.session == session;
                if open {
                    this.mending = None;
                }
                let notice = match &answer {
                    Ok(()) => model::Notice::done(what.done()),
                    Err(why) => model::Notice::fault(format!(
                        "{}: {}.",
                        what.failed(),
                        why.trim_end_matches('.')
                    )),
                };
                this.say_in(session, notice, cx);
                match what {
                    // The rest the yard tells by its own events.
                    Mend::WebView if open => {
                        this.view_up = super::rail::ViewUp::Unknown;
                        this.pages.view_as = super::pages::ViewAs::Unasked;
                        this.view_probe(cx);
                        this.ask_view_as(cx);
                    }
                    Mend::Grant { .. } => {
                        this.change_in(session, cx, |_| vec![model::Effect::Grants])
                    }
                    Mend::PeerMail(_) => {
                        this.change_in(session, cx, |_| vec![model::Effect::Peers])
                    }
                    _ => {}
                }
                cx.notify();
            },
        );
    }

    /// Take Back… on a grant, and the question it opens in the row: a grant
    /// comes back only by a card of its own.
    pub(crate) fn grant_controls(
        &self,
        named: &str,
        what: Mend,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let row = div().flex_none().flex().items_center().gap_2();
        if self.switch_yardr().is_none() {
            let ask = self.mend_button(format!("{named} take"), "Take Back…", what, cx)?;
            return Some(row.child(ui::in_row(ask)));
        }
        let (model, busy) = (self.model.as_ref()?, self.mending.is_some());
        if !model.is_operator() {
            return None;
        }
        if self.grant_asked.as_ref() != Some(&what) {
            return Some(
                row.child(
                    ui::in_row(button_bezel(format!("{named} take"), "Take Back…"))
                        .disabled(busy || self.reconnecting())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.grant_asked = Some(what.clone());
                            cx.notify();
                        })),
                ),
            );
        }
        Some(
            row.child(
                ui::in_row(button_bezel(format!("{named} keep"), "Cancel")).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.grant_asked = None;
                        cx.notify();
                    },
                )),
            )
            .child(
                ui::in_row(ui::button_danger(
                    format!("{named} take now"),
                    "Take Back",
                    palette,
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.mend(what.clone(), cx))),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_mends_is_known_by_its_words() {
        for (command, mend) in [
            ("yardr crew start clerk", Some(Mend::Crew("clerk".into()))),
            ("yardr crew show clerk", Some(Mend::Crew("clerk".into()))),
            (
                "yardr peer allow north --send mail",
                Some(Mend::PeerMail("north".into())),
            ),
            ("yardr inbox", None),
        ] {
            assert_eq!(Mend::of(command), mend, "{command}");
        }
    }

    #[test]
    fn a_grant_is_taken_back_from_the_one_who_holds_it() {
        let grant = |crew: &str, group: &str, as_user: &str| Mend::Grant {
            source: "crm".into(),
            call: "send".into(),
            crew: crew.into(),
            group: group.into(),
            as_user: as_user.into(),
        };
        let (words, names) = grant("clerk", "", "ada").command("jo");
        assert_eq!(words, ["source", "revoke", "--crew=clerk", "--as=ada"]);
        assert_eq!(names, ["crm", "send"]);
        let (words, _) = grant("", "builders", "").command("jo");
        assert_eq!(words, ["source", "revoke", "--group=builders"]);
        assert_eq!(
            grant("", "builders", "").asked().as_deref(),
            Some("Please take the call send of the source crm back from builders.")
        );
        // The yardmaster cannot start itself.
        assert_eq!(Mend::Crew(model::YARDMASTER.into()).asked(), None);
        assert_eq!(Mend::WebView.command("jo").0, ["web", "start", "--as=jo"]);
    }
}
