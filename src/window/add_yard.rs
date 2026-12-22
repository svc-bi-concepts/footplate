//! A yard that is asked for, over the window: adding one more, pairing this
//! device with one, or signing in to one, each the kit's Dialog with the
//! fields it wants, what came of the last try and what is kept where. The
//! ways to add one stand over its fields as a choice of three (two where the
//! system has no yard of its own). What the fields send is `yards.rs`'s, and
//! another name for a yard is typed in its own row of the settings.

use gpui::{Context, Div, Entity, Focusable as _, WeakEntity, Window, div, prelude::*, rems};
use gpui_kit::component::{
    Disableable as _,
    button::Button,
    dialog::{Dialog, DialogFooter},
    input::InputState,
};

use super::Footplate;
use super::chrome::LeaveStep;
use super::layer::Layer;
use super::state::Adding;
use super::ui::{
    MarkShape, button_bezel, button_filled, button_plain, input as kit_input, segmented,
    setting_note, status_mark,
};
use crate::model::Notice;
use crate::settings::Section;
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL};

/// How wide the dialog is where the window has the room, in rems.
const FORM_WIDE: f32 = 30.;

/// What an operator's pairing code is and what it seals, under the field it
/// is typed in.
const OPERATOR: &str = "The yard's operator opens a pairing on the yard's own screen. Paste the full QR, including its fourth field, to seal this device. At a hosted yard, its own-screen code, typed or read aloud, seals it through a PAKE the edge cannot read. A code from the edge's own page is known to it, and does not seal this device.";

/// What is asked for a yard, beside the ways to add one: its title, which
/// yard it is about where it is one of the list, its fields, the button that
/// sends them, and what is asked for and where it is kept.
struct YardForm {
    title: &'static str,
    about: Option<(&'static str, String)>,
    fields: Vec<(&'static str, Entity<InputState>)>,
    act: (&'static str, &'static str),
    help: String,
}

/// The ways to add a yard, each its selector, its words and what it asks
/// for. A yard of this machine is reached by its socket, which Windows has
/// not (`unix`), so the first is left out there.
fn ways(unix: bool) -> Vec<(&'static str, &'static str, Adding)> {
    [
        ("add near", "On This Machine", Adding::Near),
        ("add far", "At an Address", Adding::Far),
        ("add hosted", "Hosted", Adding::Hosted),
    ]
    .into_iter()
    .filter(|(_, _, way)| unix || *way != Adding::Near)
    .collect()
}

/// The way the dialog opens at: a yard of this machine where it has one and
/// the list has not (`listed`), else one at an address. This run's own yard
/// is most often listed already.
fn first_way(unix: bool, listed: bool) -> Adding {
    match unix && !listed {
        true => Adding::Near,
        false => Adding::Far,
    }
}

/// Whether what is asked for a yard stands in the dialog: all of it but
/// another name, which is typed in the yard's own row.
pub(crate) fn in_dialog(adding: Option<&Adding>) -> bool {
    adding.is_some_and(|adding| !matches!(adding, Adding::Rename(_)))
}

impl Footplate {
    /// "Add Yard…", from wherever it is asked: the dialog stands over the
    /// window at the way most likely meant. One that stands already is left
    /// as it is, and so is the Feedback form with what is typed in it. The
    /// one yard the environment names has no list to add to: the settings
    /// say so.
    pub(crate) fn open_add_yard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switching = None;
        cx.notify();
        if self.env.yard.is_some() {
            if !self.settings_open {
                self.toggle_settings(window, cx);
            }
            self.pick_section(Section::Yards, cx);
            return;
        }
        if self.form_over() {
            return;
        }
        self.about = None;
        let listed = self.settings.yards.iter().any(|yard| {
            !yard.is_far()
                && (yard.socket.is_empty() || std::path::Path::new(&yard.socket) == self.env.socket)
        });
        self.add_yard(first_way(cfg!(unix), listed), window, cx);
    }

    /// A yard is to be added the way `adding` says: its fields are asked
    /// for, with the focus in its name. What is typed of a name or an
    /// address stays where another way is taken, and nothing secret does. A
    /// yard of this machine starts at this run's socket: the path to change
    /// for another home's yard.
    pub(crate) fn add_yard(&mut self, adding: Adding, window: &mut Window, cx: &mut Context<Self>) {
        if self.env.yard.is_some() || self.asking_again(window, cx) {
            return;
        }
        let again = in_dialog(self.adding.as_ref());
        self.ask_yard(adding, &self.yard_name.clone(), window, cx);
        let empties = [&self.yard_name, &self.address, &self.edge_yard, &self.email];
        let secrets = [&self.code, &self.password];
        for field in empties.into_iter().filter(|_| !again).chain(secrets) {
            field.update(cx, |input, cx| input.set_value("", window, cx));
        }
        let socket = self.env.socket.to_string_lossy().into_owned();
        self.socket
            .update(cx, |input, cx| input.set_value(&socket, window, cx));
    }

    /// The dialog stands with what `adding` asks for, the focus in `field`,
    /// and nothing said of a try before it. The keys go back where they were
    /// as it shuts.
    pub(crate) fn ask_yard(
        &mut self,
        adding: Adding,
        field: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.shut_menu();
        // The keys go back to what Go To… stood over, not to its field.
        self.shut_go_to(window, cx);
        if self.adding_back.is_none() {
            self.adding_back = window.focused(cx);
        }
        self.adding = Some(adding);
        self.yard_said = None;
        window.focus(&field.focus_handle(cx), cx);
        cx.notify();
    }

    /// Whether a pairing or a sign-in is on its way, which one more is held
    /// for, as are a yard's other name, its removal and, while a yard is
    /// paired, another yard. Its dialog stands again where it was closed, so
    /// that the press says what it waits for, and what comes of it.
    pub(crate) fn asking_again(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.pairing && !self.signing_in {
            return false;
        }
        if !in_dialog(self.adding.as_ref())
            && let Some(asked) = self.yard_asking.clone()
        {
            let field = match asked {
                Adding::Again(_) => self.code.clone(),
                Adding::SignInAgain(_) => self.email.clone(),
                _ => self.yard_name.clone(),
            };
            self.ask_yard(asked, &field, window, cx);
        }
        true
    }

    /// What was asked for a yard is asked for no longer, and what was typed
    /// of it that is secret is gone. A pairing or a sign-in on its way is not
    /// recalled: the yard opens where it comes to one.
    pub(crate) fn leave_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.yard_said = None;
        self.adding = None;
        for field in [&self.code, &self.password] {
            field.update(cx, |input, cx| input.set_value("", window, cx));
        }
        // The line is not there while the yard's own screen says why it is
        // away: the window has the keys then.
        let lineless = self.down.is_some() && !self.reconnecting();
        let line = self.line.focus_handle(cx);
        if (self.adding_back.as_ref()).is_none_or(|back| lineless && *back == line) {
            self.adding_back = Some(self.focus.clone());
        }
        cx.notify();
    }

    /// Whether the dialog stands, or the Feedback form: a sheet that takes
    /// the keys, so that none of them is for what stands under it.
    pub(crate) fn form_over(&self) -> bool {
        self.stands(&[Layer::Feedback, Layer::Adding])
    }

    /// What a pairing, a sign-in or a yard's going came to: said at the
    /// fields, in the settings' yards or, for a fault, on the screen of a
    /// yard that is away; where none of them is in view, over the window. An
    /// answer that opens a yard is told after that, since what is said over
    /// the window is the open yard's.
    pub(crate) fn yard_came_to(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let settings = self.settings_open && self.settings.section == Section::Yards;
        let away = self.down.is_some()
            && !self.reconnecting()
            && !self.sheet_open()
            && self.first_run.is_none();
        self.yard_said = Some(notice.text.clone());
        if !in_dialog(self.adding.as_ref()) && !settings && !(away && notice.fault) {
            self.say_in(self.session, notice, cx);
        }
        cx.notify();
    }

    /// The keys are the dialog's while it stands, whatever the window under
    /// it did with them, and go back where they were once it has shut.
    /// Called at the start of each frame.
    pub(crate) fn sync_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !in_dialog(self.adding.as_ref()) {
            if let Some(back) = self.adding_back.take() {
                // What had the keys may be gone since, as the menu is that
                // the dialog was asked for from: the window has them then.
                let there =
                    back == self.line.focus_handle(cx) || self.focus.contains(&back, window);
                window.focus(if there { &back } else { &self.focus }, cx);
            }
            return;
        }
        // About stands in the dialog's place, and no field is drawn under it:
        // the window has the keys, so that Esc shuts it.
        if self.about.is_some() {
            if !self.focus.is_focused(window) {
                window.focus(&self.focus, cx);
            }
            return;
        }
        let under = [self.focus.clone(), self.line.focus_handle(cx)];
        if self.feedback.is_none()
            && (window.focused(cx).is_none() || under.iter().any(|at| at.is_focused(window)))
            && let Some((_, field)) = self
                .yard_form()
                .and_then(|form| form.fields.first().cloned())
        {
            window.focus(&field.focus_handle(cx), cx);
        }
    }

    /// What the dialog asks for, or none where nothing is asked for in it.
    fn yard_form(&self) -> Option<YardForm> {
        let name = ("name", self.yard_name.clone());
        let address = ("address", self.address.clone());
        let code = ("code", self.code.clone());
        let email = ("email", self.email.clone());
        let password = ("password", self.password.clone());
        let pair = match self.pairing {
            true => ("yard pair", "Asking the Yard…"),
            false => ("yard pair", "Pair"),
        };
        let sign = match self.signing_in {
            true => ("yard sign in", "Signing In…"),
            false => ("yard sign in", "Sign In"),
        };
        Some(match self.adding.as_ref()? {
            Adding::Near => YardForm {
                title: "Add Yard",
                about: None,
                fields: vec![name, ("socket", self.socket.clone())],
                act: ("yard pair", "Add Yard"),
                help: "A yard of this machine is reached by its socket: no token or pairing. This field starts at this run's socket; change it to another home's yard socket (<its home>/.yardr/yard.sock).".to_string(),
            },
            Adding::Far => YardForm {
                title: "Add Yard",
                about: None,
                fields: vec![name, address, code],
                act: pair,
                help: "This form pairs directly with an address. A typed code goes to that address; a QR with a fourth field seals it and pins the yard's key. For a hosted yard, use its sign-in flow instead: a code from the yard's own screen can be typed or read aloud through a PAKE. A member code from the edge's page is known to it and does not seal this device. With no name it is called by its address's host. The device's token is kept in a file of this yard's own beside the settings, for you alone, and never with the settings.".to_string(),
            },
            Adding::Hosted => YardForm {
                title: "Add Yard",
                about: None,
                fields: vec![name, address, ("yard", self.edge_yard.clone()), email, password],
                act: sign,
                help: "The edge's one origin, as the ready page shows it, which of the account's yards there, and the Kratos account's email and password. Empty is the account's own yard. Signing in keeps the session in a file of this yard's own beside the settings, for you alone, and never with the settings; pairing the device comes next with the full QR from the yard's own screen.".to_string(),
            },
            Adding::Again(name) => {
                let (about, help) = self.pairing_words(name);
                YardForm {
                    title: "Pair This Device",
                    about: Some(("yard again for", about)),
                    fields: vec![code],
                    act: pair,
                    help,
                }
            }
            Adding::SignInAgain(name) => {
                let listed = self.settings.yard(name);
                let address = listed.map(|yard| yard.address.clone()).unwrap_or_default();
                let session = match self
                    .env
                    .session_of(&self.settings, name, self.kept.as_deref())
                {
                    Ok(Some(file)) => format!(
                        "The session is kept in {}, for you alone, and never with the settings.",
                        file.display()
                    ),
                    Ok(None) => format!("The yard {name} is no hosted yard."),
                    Err(why) => why,
                };
                YardForm {
                    title: "Sign In",
                    about: Some((
                        "yard sign in for",
                        format!("A sign-in for {name}, at {address}"),
                    )),
                    fields: vec![email, password],
                    act: sign,
                    help: format!("The Kratos account's email and password. {session}"),
                }
            }
            Adding::Rename(_) => return None,
        })
    }

    /// Which yard a pairing's code is for, and what it seals and where its
    /// token is kept. A member pairs from the QR the operator opened on the
    /// yard's own screen: the edge's own pairing page can read or rewrite a
    /// code, so it cannot establish the pinned key.
    fn pairing_words(&self, name: &str) -> (String, String) {
        let (whose, address) = match &self.env.yard {
            Some(address) => ("the yard".to_string(), address.clone()),
            None => {
                let listed = self.settings.yard(name);
                let address = listed.map(|yard| yard.address.clone());
                (name.to_string(), address.unwrap_or_default())
            }
        };
        let token = match self
            .env
            .token_of(&self.settings, name, self.kept.as_deref())
        {
            Ok(file) => format!(
                "The device's token is kept in {}, for you alone, and never with the settings.",
                file.display()
            ),
            Err(why) => why,
        };
        let member = self
            .settings
            .yard(name)
            .filter(|_| self.env.yard.is_none())
            .filter(|yard| yard.member().is_some());
        match member {
            Some(yard) => (
                format!("Pair this device with {}, at {address}", yard.title()),
                format!(
                    "Pairing from this page cannot seal the app: the edge reads the code it gives a member, so a typed code does not seal this device. Ask the yard's operator to open a pairing QR on the yard's own screen, then paste the full QR here. {token}"
                ),
            ),
            None => (
                format!("A code for {whose}, at {address}"),
                format!("{OPERATOR} {token}"),
            ),
        }
    }

    /// What is asked for a yard, over the window as the kit's Dialog: the
    /// ways to add one, the fields of the one taken, what came of the last
    /// try under them, where a person looks once the button is pressed, and
    /// the help under that. Where the window is too low they scroll, and the
    /// buttons stay. A press outside it shuts nothing: what is typed in it
    /// would be gone.
    pub(crate) fn yard_dialog(
        &self,
        dialog: Dialog,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
    ) -> Dialog {
        let Some(form) = self.yard_form() else {
            return dialog;
        };
        let busy = self.pairing || self.signing_in;
        let offered = ways(cfg!(unix));
        let taken = (offered.iter()).position(|(_, _, way)| self.adding.as_ref() == Some(way));
        let choice = taken.map(|taken| {
            let segments: Vec<_> = (offered.iter())
                .map(|(code, label, _)| (*code, *label, None))
                .collect();
            let weak = weak.clone();
            div().flex().child(segmented(
                "add ways",
                &segments,
                taken,
                move |at, window, cx| {
                    let way = offered[*at].2.clone();
                    let _ = weak.update(cx, |this, cx| {
                        if this.adding.as_ref() != Some(&way) {
                            this.add_yard(way, window, cx)
                        }
                    });
                },
            ))
        });
        let said = (self.yard_said.as_ref()).map(|said| self.yard_told(said, palette));
        let body =
            div()
                .debug_selector(|| "yard form".to_string())
                .w_full()
                .flex()
                .flex_col()
                .gap_4()
                .pt_1()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.text)
                .children(choice)
                .children(form.about.map(|(code, words)| {
                    div().debug_selector(move || code.to_string()).child(words)
                }))
                .child(
                    div().flex().flex_col().gap_2().children(
                        form.fields
                            .iter()
                            .map(|(name, field)| yard_field(name, field)),
                    ),
                )
                .children(said)
                .child(yard_help(form.help, palette));
        let (id, label) = form.act;
        let submit = weak.clone();
        let cancel = weak.clone();
        dialog
            .w(rems(FORM_WIDE).to_pixels(window.rem_size()))
            .title(form.title)
            .close_button(false)
            .overlay_closable(false)
            .keyboard(true)
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.perform_leave(LeaveStep::Adding, window, cx)
                });
            })
            .child(body)
            .footer(
                DialogFooter::new()
                    .child(yard_cancel(busy).on_click(move |_, window, cx| {
                        let _ = cancel.update(cx, |this, cx| {
                            this.perform_leave(LeaveStep::Adding, window, cx)
                        });
                    }))
                    .child(button_filled(id, label).disabled(busy).on_click(
                        move |_, window, cx| {
                            let _ = submit.update(cx, |this, cx| this.submit_yard(window, cx));
                        },
                    )),
            )
    }

    /// What came of the last change to the yards: a refusal with the mark of
    /// one, while the fields it is about stand.
    pub(crate) fn yard_told(&self, said: &str, palette: Palette) -> Div {
        let refused = self.adding.is_some() && !said.starts_with("Signed in as ");
        div()
            .flex()
            .items_start()
            .gap_2()
            .text_size(rems(TYPE_BODY))
            .children(refused.then(|| {
                super::yards::on_first_line(TYPE_BODY).child(status_mark(
                    MarkShape::Triangle,
                    palette.warn,
                    palette,
                ))
            }))
            .child(
                div()
                    .debug_selector(|| "yard said".to_string())
                    .min_w_0()
                    .child(said.to_string()),
            )
    }
}

/// The button that leaves a yard's fields, as Esc does. While a pairing or a
/// sign-in is away it recalls nothing, and says no more than it does.
fn yard_cancel(busy: bool) -> Button {
    button_bezel(
        "yard cancel",
        match busy {
            true => "Close",
            false => "Cancel",
        },
    )
}

/// How wide the names of a yard's fields stand, so that the fields share a
/// left edge, and what is under them with it.
const YARD_NAMES: f32 = 4.5;

/// A field of a yard that is asked for, with its name beside it: in the
/// dialog, or in the renamed row with its form.
pub(crate) fn yard_field(name: &'static str, field: &Entity<InputState>) -> Div {
    let label = match name {
        "name" => "Name",
        "socket" => "Socket",
        "address" => "Address",
        "code" => "Code",
        "yard" => "Yard",
        "email" => "Email",
        "password" => "Password",
        other => other,
    };
    let control = div()
        .flex_1()
        .min_w_0()
        .debug_selector(move || format!("yard {name}"))
        .child(kit_input(field));
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_LABEL))
        .child(div().w(rems(YARD_NAMES)).flex_none().child(label))
        .child(control)
}

/// The buttons under a yard's new name, on the field's left edge: the act,
/// which Enter in the field is too, and Cancel, which Esc is. Disabled while
/// a pairing or a sign-in is away.
pub(crate) fn yard_submit(
    text: &'static str,
    id: &'static str,
    busy: bool,
    cx: &mut Context<Footplate>,
) -> Div {
    div()
        .pl(rems(YARD_NAMES + 0.5))
        .flex()
        .gap_2()
        .child(
            button_filled(id, text)
                .disabled(busy)
                .on_click(cx.listener(|this, _, window, cx| this.submit_yard(window, cx))),
        )
        .child(
            button_plain("yard cancel", "Cancel")
                .disabled(busy)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.perform_leave(LeaveStep::Adding, window, cx)
                })),
        )
}

/// The help under a yard's fields: what is asked for and where it is kept,
/// always whole.
pub(crate) fn yard_help(text: String, palette: Palette) -> Div {
    setting_note("yard help", text, palette)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows has no yard of its own, so no way to one is offered there.
    #[test]
    fn the_ways_to_add_a_yard_are_each_system_s_own() {
        let labels = |unix| {
            ways(unix)
                .into_iter()
                .map(|(_, l, _)| l)
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(true), ["On This Machine", "At an Address", "Hosted"]);
        assert_eq!(labels(false), ["At an Address", "Hosted"]);
    }

    /// The dialog opens at a way that is offered, and at this machine's only
    /// where its yard is not listed already.
    #[test]
    fn the_dialog_opens_at_the_way_most_likely_meant() {
        for (unix, listed, way) in [
            (true, true, Adding::Far),
            (true, false, Adding::Near),
            (false, true, Adding::Far),
            (false, false, Adding::Far),
        ] {
            assert_eq!(first_way(unix, listed), way);
            assert!(ways(unix).iter().any(|(_, _, offered)| *offered == way));
        }
    }

    /// Another name is typed in the yard's own row, and all else over the
    /// window.
    #[test]
    fn only_a_new_name_is_asked_for_in_its_row() {
        assert!(!in_dialog(None));
        assert!(!in_dialog(Some(&Adding::Rename("far".into()))));
        for asked in [
            Adding::Near,
            Adding::Far,
            Adding::Hosted,
            Adding::Again("far".into()),
            Adding::SignInAgain("far".into()),
        ] {
            assert!(in_dialog(Some(&asked)), "{asked:?}");
        }
    }
}
