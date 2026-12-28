//! What a computer with no yard opens on: one question a screen, with no
//! rail, no tiles and no list, until a conversation opens. First the account
//! at my.yardr.dev (1 of 3), signed in to or made, which can wait; then where
//! the yard runs (2 of 3): on this computer, where the first run (firstrun.rs)
//! gets it ready in that row and has the pane from the agents on (3 of 3), or
//! one that exists, by the ways the settings add a yard
//! ([`Footplate::yard_asked`]).
//!
//! The account that is signed in to is held in memory for this run of
//! footplate, and its session is sent to the edge it came from alone. It
//! goes into a file only as a hosted yard is added with it, that yard's own.
//! One that is made here is asked for by a handle and an email. The edge
//! mails a code, which is typed here with a password, and the account is
//! signed in to with that. What was typed and the edge's name of the sign-up
//! stand in memory alone, until the account is signed in to or a yard
//! answers. An edge from before the code mails a link, whose page sets the
//! password, and the sign-in is typed here after.

use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, MouseButton,
    ScrollHandle, Window, div, prelude::*, px, rems,
};
use gpui_kit::component::{
    Disableable as _, Selectable as _,
    button::{Button, ButtonVariants as _},
    input::InputState,
    kbd::Kbd,
    link::Link,
};

use super::edge::{RECOVERY, SIGN_UP};
use super::firstrun::{COLUMN, Step};
use super::providers::{meta_line, turning};
use super::state::Adding;
use super::ui::{band, input as kit_input, kit_link, set_input_value, text_measured};
use super::{AwayDetails, Footplate, GoOn, keys};
use crate::api::{self, Address, SignUpEnd, SignUpStart, SignedIn};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, TYPE_QUESTION};

/// The width of the account's column, in rems: a form of two fields.
const FORM: f32 = 25.;

/// The questions, in their order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum At {
    #[default]
    Account,
    /// The same step's other form: an account is made.
    Make,
    /// The code that was mailed for it, and its password.
    Code,
    /// Where the yard runs.
    Yard,
    /// The ways to a yard that exists.
    Connect,
}

/// What the pane holds before there is a conversation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum First {
    At(At),
    /// The first run, from its agents on.
    Run,
    /// A yard is asked for, and has not answered yet.
    Waiting(&'static str),
}

/// What the account's button came to.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    why: String,
    /// What is offered beside it.
    way: Option<Way>,
}

/// The way on beside what the account's button came to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The edge's own page, where it is not known that this form gets
    /// through.
    Page,
    /// Another code, where the one that was mailed is good no longer.
    Code,
    /// The edge's page that sets a password, where the code can set none.
    Recovery,
}

impl Said {
    fn plain(why: impl Into<String>) -> Said {
        Said {
            why: why.into(),
            way: None,
        }
    }

    fn with(why: impl Into<String>, way: Way) -> Said {
        Said {
            why: why.into(),
            way: Some(way),
        }
    }
}

/// A sign-up whose code was mailed. It has no debug line: the edge's name of
/// it and the code end it together.
struct SignUp {
    handle: String,
    email: String,
    /// The edge's name of it. A new code and a corrected email are asked for
    /// with it, since it holds the handle.
    name: String,
    /// How long the code is good for.
    minutes: u64,
    /// The code, once the edge took it and refused the password: it goes
    /// with the next one.
    taken: Option<String>,
    /// An answer to its end was lost, so the account may be made.
    unsure: bool,
    /// The last end call, kept so a retry is the same call and can sign in
    /// with the password it may have made the account with.
    attempt: Option<EndAttempt>,
}

/// What an end call carried while its answer is uncertain. It has no debug
/// line: both parts are secret until the account is signed in to.
struct EndAttempt {
    code: String,
    password: String,
}

/// The call of a sign-up that is on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Call {
    Start,
    End,
}

/// The handle and the email as the edge takes them, or what is wrong with
/// them: its own rules, held here so that a slip costs none of the few tries
/// an hour has. Capitals are made small, since a handle has none.
fn sign_up_form(handle: &str, email: &str) -> Result<(String, String), &'static str> {
    let handle = handle.trim().to_lowercase();
    let email = email.trim();
    let whole = email.split_once('@').is_some_and(|(name, host)| {
        let dotted = host
            .char_indices()
            .any(|(at, c)| c == '.' && at > 0 && at + 1 < host.len());
        !name.is_empty() && !host.contains('@') && dotted
    });
    if !whole || email.contains(|c: char| c.is_whitespace() || matches!(c, ',' | ';')) {
        return Err("An email address is wanted, such as jo@example.net.");
    }
    let letter = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    if !(3..=20).contains(&handle.len())
        || !handle.starts_with(letter)
        || !handle.chars().all(|c| letter(c) || c == '-')
    {
        return Err(
            "A handle is 3 to 20 lowercase letters, digits and dashes, and starts with no dash.",
        );
    }
    Ok((handle, email.to_string()))
}

/// The code as the edge takes it, or none: six digits, whatever spaces were
/// pasted with them.
fn six_digits(typed: &str) -> Option<String> {
    let code: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    (code.len() == 6 && code.chars().all(|c| c.is_ascii_digit())).then_some(code)
}

const NOT_ASKED: &str = "my.yardr.dev could not be asked.";
const NOT_SAID: &str = "my.yardr.dev has not said that it is done.";
const NO_PASSWORD: &str = "Your address is confirmed, and no password is set yet.";

/// How long to wait before another try: in minutes up to an hour, in hours
/// past it, and never less than the edge asks for.
fn too_many(wait: Option<Duration>) -> Said {
    let when = match wait.map(|wait| wait.as_secs().div_ceil(60)) {
        None => "later".to_string(),
        Some(0 | 1) => "in a minute".to_string(),
        Some(60) => "in an hour".to_string(),
        Some(minutes @ ..60) => format!("in {minutes} minutes"),
        Some(minutes) => format!("in {} hours", minutes.div_ceil(60)),
    };
    Said::plain(format!("Too many tries. Try again {when}."))
}

/// What the edge's answer to the start of a sign-up says to the person, or
/// none where it was taken. Where the call went out and it is not known what
/// came of it, the account may be there: that is no refusal.
fn start_refused(answer: &api::Result<SignUpStart>, handle: &str) -> Option<Said> {
    Some(match answer {
        Ok(SignUpStart::Code { .. } | SignUpStart::Link) => return None,
        Ok(SignUpStart::Shape) => Said::plain("The handle or the email was not taken. Check both."),
        Ok(SignUpStart::Taken) => {
            Said::plain(format!("The handle {handle} is taken. Choose another."))
        }
        Ok(SignUpStart::TooMany(wait)) => too_many(*wait),
        Ok(SignUpStart::Unfinished) | Err(api::Error::Slow { sent: true, .. }) => Said::with(
            format!("{NOT_SAID} Look for its mail before you try again."),
            Way::Page,
        ),
        Err(_) => Said::with(NOT_ASKED, Way::Page),
    })
}

/// What the edge's answer to the end of a sign-up says to the person, or
/// none where the account is made. `taken` is whether the edge took the code
/// before this answer.
fn end_refused(answer: &api::Result<SignUpEnd>, taken: bool) -> Option<Said> {
    Some(match answer {
        Ok(SignUpEnd::Made) => return None,
        Ok(SignUpEnd::Shape) => Said::plain(NO_CODE),
        Ok(SignUpEnd::WrongCode) => Said::plain("That is not the code."),
        Ok(SignUpEnd::Ended) if taken => Said::with(NO_PASSWORD, Way::Recovery),
        Ok(SignUpEnd::Ended) => Said::with("That code has ended. Ask for a new one.", Way::Code),
        Ok(SignUpEnd::Password(why)) if why.is_empty() => {
            Said::plain("That password was not taken. Choose another.")
        }
        Ok(SignUpEnd::Password(why)) => Said::plain(why.clone()),
        Ok(SignUpEnd::TooMany(wait)) => too_many(*wait),
        Ok(SignUpEnd::Unfinished) | Err(api::Error::Slow { sent: true, .. }) => {
            Said::plain(NOT_SAID)
        }
        Err(_) => Said::plain(NOT_ASKED),
    })
}

/// What is wrong with a code that is no code.
const NO_CODE: &str = "The code is the six digits in the mail.";

/// Where the first screens stand.
pub(crate) struct Welcome {
    pub(crate) at: At,
    /// Why the account is not signed in to, or not made.
    said: Option<Said>,
    /// The edge is asked to make an account, and has not answered yet.
    making: Option<Call>,
    /// The sign-up whose code was mailed last.
    sign_up: Option<SignUp>,
    /// The email a sign-up was taken for by an edge from before the code: its
    /// link comes by mail, and the sign-in is next.
    mailed: Option<String>,
    /// The hosted yard that was added on Connect, whose device is paired
    /// there next: it is the open one by then.
    pub(crate) pairs: Option<String>,
    /// A yard was made, added or paired from here, and is asked for the
    /// first time.
    pub(crate) opens: bool,
    /// The switch was read for the open yard, so that one that is only
    /// stopped is known.
    pub(crate) read: bool,
    /// The question that has the keys.
    held: Option<At>,
    focus: FocusHandle,
    /// Where the question is scrolled to, in a window lower than it.
    scroll: ScrollHandle,
}

impl Welcome {
    pub(crate) fn new(focus: FocusHandle) -> Welcome {
        Welcome {
            at: At::default(),
            said: None,
            making: None,
            sign_up: None,
            mailed: None,
            pairs: None,
            opens: false,
            read: false,
            held: None,
            focus,
            scroll: ScrollHandle::new(),
        }
    }

    /// The open yard is another one: it is not known yet what of it runs,
    /// and the ways to a yard were taken from the last.
    pub(crate) fn turned(&mut self) {
        self.read = false;
        if self.at == At::Connect {
            self.at = At::Yard;
        }
    }

    /// The keys go to the question that stands, at the next frame.
    pub(crate) fn hold_again(&mut self) {
        self.held = None;
    }
}

impl Footplate {
    /// What stands in place of the rail, the list and the conversation, or
    /// none once a yard has answered in this run: that one is reconnected to
    /// with its rows on screen. A yard that was not asked yet, or may only
    /// be stopped, is waited for: a person who has one is asked nothing.
    pub(crate) fn first_screen(&self, cx: &App) -> Option<First> {
        if let Some(run) = &self.first_run {
            return Some(match run.read(cx).step {
                Step::Ready => First::At(At::Yard),
                Step::Agents | Step::Start => First::Run,
            });
        }
        self.down.as_ref()?;
        // It answers under a way's fields: they stand until they are left.
        if self.answered_while_adding && self.welcome.at == At::Connect {
            return Some(First::At(At::Connect));
        }
        if self.model.is_some() {
            return None;
        }
        if self.welcome.pairs.as_ref() == Some(&self.yard) {
            return Some(First::At(At::Connect));
        }
        let tried = self.unreached.contains_key(&self.yard);
        if self.welcome.opens && !tried {
            return Some(First::Waiting("Opening the yard"));
        }
        if !self.sets_up_here() {
            return None;
        }
        Some(match tried && (self.welcome.read || !self.switch_reading) {
            true => First::At(self.welcome.at),
            false => First::Waiting("Looking for the yard"),
        })
    }

    /// Whether one of the questions stands, with no first run underway.
    fn asks(&self, cx: &App) -> Option<At> {
        match self.first_screen(cx) {
            Some(First::At(at)) if self.first_run.is_none() => Some(at),
            _ => None,
        }
    }

    /// Before a frame: the keys go to a question as it comes to stand, and
    /// back to the window as the last one goes. A password that is half
    /// typed as a yard answers goes nowhere: not into the line that takes
    /// the screen's place, either.
    pub(crate) fn sync_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.down.is_none() || self.unreached.contains_key(&self.yard) {
            self.welcome.opens = false;
        }
        if self.down.is_none() {
            self.welcome.pairs = None;
            self.welcome.at = At::default();
            self.forget_sign_up(cx);
        }
        let covered = self.sheet_open()
            || self.about.is_some()
            || self.feedback.is_some()
            || self.search.is_some()
            || self.switching.is_some();
        if covered {
            self.welcome.held = None;
            return;
        }
        let at = self.asks(cx);
        // A way's fields that the settings opened are not these screens'.
        if matches!(at, Some(At::Account | At::Make | At::Code | At::Yard)) && self.adding.is_some()
        {
            self.adding = None;
            self.yard_said = None;
        }
        if at == self.welcome.held {
            return;
        }
        let was = std::mem::replace(&mut self.welcome.held, at);
        let email = self.email.focus_handle(cx);
        match at {
            // The email stands from the sign-up: the password is wanted.
            Some(At::Account) if self.welcome.mailed.is_some() || self.welcome.said.is_some() => {
                window.focus(&self.password.focus_handle(cx), cx)
            }
            Some(At::Account | At::Make) => window.focus(&email, cx),
            Some(At::Code) if self.code_taken() => {
                window.focus(&self.password.focus_handle(cx), cx)
            }
            Some(At::Code) => window.focus(&self.mail_code.focus_handle(cx), cx),
            // A way's fields have them while they stand open.
            Some(_) if self.adding.is_some() => {}
            Some(_) => window.focus(&self.welcome.focus.clone(), cx),
            None if was.is_none() || self.first_run.is_some() => {}
            None => {
                let fields = [
                    &self.email,
                    &self.handle_name,
                    &self.mail_code,
                    &self.password,
                ];
                if fields
                    .iter()
                    .any(|field| field.focus_handle(cx).is_focused(window))
                {
                    self.forget_password(cx);
                    window.focus(&self.focus.clone(), cx);
                } else if self.welcome.focus.is_focused(window) {
                    window.focus(&self.line.focus_handle(cx), cx);
                }
            }
        }
    }

    /// Whether what opens a yard now does so from the first screens, with no
    /// settings over them.
    pub(crate) fn opens_first(&self, cx: &App) -> bool {
        !self.settings_open && self.first_run.is_none() && self.first_screen(cx).is_some()
    }

    /// The open yard was made, added or paired from the first screens: it is
    /// waited for, whatever was said of it before. One that could not be
    /// opened says why at once.
    pub(crate) fn opened_first(&mut self) {
        self.welcome.pairs = None;
        if self.client.is_some() {
            self.welcome.opens = true;
            self.unreached.remove(&self.yard);
        }
    }

    fn forget_password(&self, cx: &mut Context<Self>) {
        set_input_value(self.handle, &self.password, String::new(), cx);
    }

    /// Forgets a sign-up and what was typed for it, as the account is signed
    /// in to or a yard answers. The fields of a yard that is added are its
    /// own by then, but for the two that are no yard's.
    fn forget_sign_up(&mut self, cx: &mut Context<Self>) {
        self.welcome.sign_up = None;
        self.welcome.mailed = None;
        let ours = self.adding.is_none();
        for (field, ours) in [
            (&self.handle_name, true),
            (&self.mail_code, true),
            (&self.email, ours),
            (&self.password, ours),
        ] {
            if ours && !field.read(cx).value().is_empty() {
                set_input_value(self.handle, field, String::new(), cx);
            }
        }
    }

    /// Whether the edge took the code that was mailed, and a password is all
    /// that is wanted.
    fn code_taken(&self) -> bool {
        (self.welcome.sign_up.as_ref()).is_some_and(|sign_up| sign_up.taken.is_some())
    }

    /// The code's field is empty, and has the keys at the next frame, or the
    /// password's where the code was taken.
    fn empty_code(&mut self, cx: &mut Context<Self>) {
        set_input_value(self.handle, &self.mail_code, String::new(), cx);
        self.welcome.hold_again();
    }

    /// Goes to the question `at`. What was typed as a password or a code
    /// does not stay behind.
    pub(crate) fn welcome_to(&mut self, at: At, cx: &mut Context<Self>) {
        self.forget_password(cx);
        self.empty_code(cx);
        self.welcome.at = at;
        self.welcome.scroll.set_offset(gpui::Point::default());
        self.welcome.said = None;
        self.yard_said = None;
        self.adding = None;
        cx.notify();
    }

    /// Esc on a question: back to the one before it, and at the first
    /// nothing. Whether it was a question's.
    pub(crate) fn leave_question(&mut self, cx: &mut Context<Self>) -> bool {
        match self.first_screen(cx) {
            None => return false,
            Some(First::At(At::Connect)) => self.welcome_to(At::Yard, cx),
            Some(First::At(At::Code)) => self.welcome_to(At::Make, cx),
            Some(First::At(At::Yard | At::Make)) => self.welcome_to(At::Account, cx),
            Some(_) => {}
        }
        true
    }

    /// Tab on a first screen goes over its fields and controls, since there
    /// is no row to step to. Whether one stands.
    pub(crate) fn step_question(&self, by: isize, window: &mut Window, cx: &mut App) -> bool {
        let stands = self.first_screen(cx).is_some();
        if stands {
            match by > 0 {
                true => window.focus_next(cx),
                false => window.focus_prev(cx),
            }
        }
        stands
    }

    /// Enter in a field of the account, where that is what is asked.
    pub(crate) fn submit_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.asks(cx), Some(At::Account | At::Make | At::Code)) {
            self.welcome_enter(window, cx);
        }
    }

    /// Enter is the question's filled button.
    fn welcome_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.asks(cx) {
            Some(At::Account) => self.sign_in_account(window, cx),
            Some(At::Make) => self.sign_up_account(cx),
            Some(At::Code) => self.end_sign_up(cx),
            Some(At::Yard) => self.set_up_here(window, cx),
            _ => {}
        }
    }

    /// Signs in to the account that is typed.
    fn sign_in_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pairing || self.signing_in {
            return;
        }
        cx.notify();
        let (email, password) = match self.typed_account(window, cx) {
            Ok(typed) => typed,
            Err(why) => return self.account_refused(Said::plain(why)),
        };
        self.sign_in_with(email, password, cx, |this, err, cx| {
            this.forget_password(cx);
            // Its form may have been left meanwhile.
            if this.welcome.at == At::Account {
                this.account_refused(Said::plain(err.to_string()));
            }
        });
    }

    /// Signs in to the account, and goes on to where the yard runs. What
    /// the edge answers is held here and written nowhere; the password is
    /// sent and then stands nowhere. `failed` hears why it was not signed in
    /// to.
    fn sign_in_with(
        &mut self,
        email: String,
        password: String,
        cx: &mut Context<Self>,
        failed: impl FnOnce(&mut Self, api::Error, &mut Context<Self>) + 'static,
    ) {
        self.welcome.said = None;
        self.signing_in = true;
        let edge = self.means.edge.clone();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let edge = Address::parse(&edge).map_err(api::Error::Protocol)?;
                    api::sign_in(&edge, &email, &password)
                })
                .await;
            this.update(cx, |this, cx| {
                this.signing_in = false;
                cx.notify();
                match answer {
                    Ok(signed) => {
                        this.forget_sign_up(cx);
                        this.account = Some(signed);
                        if matches!(this.welcome.at, At::Account | At::Make | At::Code) {
                            this.welcome_to(At::Yard, cx);
                        }
                    }
                    Err(err) => failed(this, err, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Whether the edge has not answered what the account's forms asked last:
    /// nothing more is asked until it has.
    pub(crate) fn asking_account(&self) -> bool {
        self.welcome.making.is_some() || self.signing_in
    }

    /// The edge's name of the sign-up whose code was mailed last.
    #[cfg(test)]
    pub(crate) fn sign_up_name(&self) -> Option<String> {
        (self.welcome.sign_up.as_ref()).map(|sign_up| sign_up.name.clone())
    }

    /// Asks the edge for the account that is typed.
    fn sign_up_account(&mut self, cx: &mut Context<Self>) {
        if self.asking_account() {
            return;
        }
        cx.notify();
        let typed = sign_up_form(
            &self.handle_name.read(cx).value(),
            &self.email.read(cx).value(),
        );
        let (name, email) = match typed {
            Ok(typed) => typed,
            Err(why) => return self.account_refused(Said::plain(why)),
        };
        // The field says the handle that is asked for.
        if *self.handle_name.read(cx).value() != name {
            set_input_value(self.handle, &self.handle_name, name.clone(), cx);
        }
        self.start_sign_up(name, email, cx);
    }

    /// Asks for another code, for the account the last one was for.
    fn new_code(&mut self, cx: &mut Context<Self>) {
        if self.asking_account() {
            return;
        }
        if let Some(sign_up) = &self.welcome.sign_up {
            let (handle, email) = (sign_up.handle.clone(), sign_up.email.clone());
            self.start_sign_up(handle, email, cx);
        }
    }

    /// Asks the edge to make an account, once, and goes on to its code where
    /// it was taken, or to the sign-in where an older edge mails a link.
    /// What was typed stays where it was not.
    fn start_sign_up(&mut self, handle: String, email: String, cx: &mut Context<Self>) {
        cx.notify();
        self.welcome.said = None;
        self.welcome.making = Some(Call::Start);
        let edge = self.means.edge.clone();
        let last = (self.welcome.sign_up.as_ref()).map(|sign_up| sign_up.name.clone());
        cx.spawn(async move |this, cx| {
            let form = (handle.clone(), email.clone());
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let edge = Address::parse(&edge).map_err(api::Error::Protocol)?;
                    api::sign_up_start(&edge, &form.0, &form.1, last.as_deref())
                })
                .await;
            this.update(cx, |this, cx| {
                this.welcome.making = None;
                cx.notify();
                let at = this.welcome.at;
                let said = start_refused(&answer, &handle);
                match (answer, said) {
                    (Ok(SignUpStart::Code { signup, minutes }), _) => {
                        this.welcome.mailed = None;
                        this.welcome.sign_up = Some(SignUp {
                            handle,
                            email,
                            name: signup,
                            minutes,
                            taken: None,
                            unsure: false,
                            attempt: None,
                        });
                        match at {
                            At::Make => this.welcome_to(At::Code, cx),
                            At::Code => this.empty_code(cx),
                            _ => {}
                        }
                    }
                    (_, None) => {
                        this.welcome.sign_up = None;
                        this.welcome.mailed = Some(email);
                        set_input_value(this.handle, &this.handle_name, String::new(), cx);
                        if matches!(at, At::Make | At::Code) {
                            this.welcome_to(At::Account, cx);
                        }
                    }
                    (_, Some(said)) if at == At::Make => this.account_refused(said),
                    // The handle and the email are put right in their form.
                    (Ok(SignUpStart::Shape | SignUpStart::Taken), Some(said)) if at == At::Code => {
                        this.welcome_to(At::Make, cx);
                        this.account_refused(said);
                    }
                    (_, Some(said)) if at == At::Code => {
                        this.account_refused(Said::plain(said.why))
                    }
                    // Its form was left meanwhile.
                    _ => {}
                }
            })
            .ok();
        })
        .detach();
    }

    /// Ends the sign-up with the code and password, once, and signs in to
    /// the account where it is made. An uncertain answer retries that pair.
    fn end_sign_up(&mut self, cx: &mut Context<Self>) {
        if self.asking_account() {
            return;
        }
        let Some(sign_up) = &self.welcome.sign_up else {
            return;
        };
        cx.notify();
        let retry = if sign_up.unsure {
            sign_up.attempt.as_ref()
        } else {
            None
        };
        let typed = six_digits(&self.mail_code.read(cx).value());
        let password = self.password.read(cx).value().to_string();
        let (code, password) = match retry {
            Some(attempt) => (attempt.code.clone(), attempt.password.clone()),
            None => {
                let Some(code) = sign_up.taken.clone().or(typed) else {
                    return self.account_refused(Said::plain(NO_CODE));
                };
                (code, password)
            }
        };
        if password.is_empty() {
            return self.account_refused(Said::plain("A password is wanted: the new account's."));
        }
        let name = sign_up.name.clone();
        self.welcome.said = None;
        self.welcome.making = Some(Call::End);
        let edge = self.means.edge.clone();
        cx.spawn(async move |this, cx| {
            let sent = (code.clone(), password.clone());
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let edge = Address::parse(&edge).map_err(api::Error::Protocol)?;
                    api::sign_up_end(&edge, &name, &sent.0, &sent.1)
                })
                .await;
            this.update(cx, |this, cx| {
                this.welcome.making = None;
                cx.notify();
                this.sign_up_ended(answer, code, password, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Takes in what the edge answered the end of the sign-up, which was
    /// sent `code` and `password`; where it is unsure, keeps that pair.
    fn sign_up_ended(
        &mut self,
        answer: api::Result<SignUpEnd>,
        code: String,
        password: String,
        cx: &mut Context<Self>,
    ) {
        let stands = self.welcome.at == At::Code;
        // A yard answered meanwhile, and it is forgotten.
        let Some(sign_up) = &mut self.welcome.sign_up else {
            return;
        };
        let email = sign_up.email.clone();
        let Some(said) = end_refused(&answer, sign_up.taken.is_some()) else {
            sign_up.unsure = false;
            sign_up.attempt = None;
            return self.sign_in_with(email.clone(), password, cx, move |this, err, cx| {
                if matches!(this.welcome.at, At::Make | At::Code) {
                    set_input_value(this.handle, &this.email, email, cx);
                    this.welcome_to(At::Account, cx);
                    this.account_refused(Said::plain(err.to_string()));
                }
            });
        };
        match answer {
            // The end whose answer was lost may have made the account.
            Ok(SignUpEnd::Ended) if sign_up.unsure => {
                return self.sign_in_with(email, password, cx, |this, err, _| {
                    if this.welcome.at == At::Code {
                        if err.bad_sign_in() {
                            if let Some(sign_up) = &mut this.welcome.sign_up {
                                sign_up.unsure = false;
                                sign_up.attempt = None;
                            }
                            this.account_refused(Said::with(NO_PASSWORD, Way::Recovery));
                        } else {
                            this.account_refused(Said::plain(NOT_SAID));
                        }
                    }
                });
            }
            Ok(SignUpEnd::Ended) => sign_up.attempt = None,
            Ok(SignUpEnd::Shape) => {
                sign_up.unsure = false;
                sign_up.attempt = None;
            }
            Ok(SignUpEnd::WrongCode) => {
                sign_up.unsure = false;
                sign_up.attempt = None;
                if stands {
                    self.empty_code(cx);
                }
            }
            Ok(SignUpEnd::Password(_)) => {
                sign_up.unsure = false;
                sign_up.attempt = None;
                sign_up.taken = Some(code);
                // Another form's password is none of this answer's.
                if stands {
                    self.forget_password(cx);
                    self.empty_code(cx);
                }
            }
            Ok(SignUpEnd::Unfinished) | Err(api::Error::Slow { sent: true, .. }) => {
                sign_up.unsure = true;
                sign_up.attempt = Some(EndAttempt {
                    code: code.clone(),
                    password: password.clone(),
                });
                if stands {
                    set_input_value(self.handle, &self.mail_code, code, cx);
                    set_input_value(self.handle, &self.password, password, cx);
                }
            }
            Ok(SignUpEnd::TooMany(_)) if !sign_up.unsure => sign_up.attempt = None,
            _ => {}
        }
        if stands {
            self.account_refused(said);
        }
    }

    /// Stands the account's forms as the shot `state` has them: the one that
    /// makes an account, that one refused, the sign-in after an older edge
    /// took it, and the code's with each of its answers. Nothing is sent.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_account(
        &mut self,
        state: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (email, handle) = ("jo@example.net", "joan");
        if state != "welcome-make" {
            self.email
                .update(cx, |input, cx| input.set_value(email, window, cx));
        }
        match state {
            "welcome-mailed" => self.welcome.mailed = Some(email.to_string()),
            "welcome-make" | "welcome-make-taken" => self.welcome.at = At::Make,
            _ => self.welcome.at = At::Code,
        }
        if state == "welcome-make-taken" {
            self.handle_name
                .update(cx, |input, cx| input.set_value(handle, window, cx));
            self.welcome.said = start_refused(&Ok(SignUpStart::Taken), handle);
        }
        if self.welcome.at != At::Code {
            return;
        }
        self.welcome.sign_up = Some(SignUp {
            handle: handle.to_string(),
            email: email.to_string(),
            name: String::new(),
            minutes: 60,
            taken: (state == "welcome-code-password").then(String::new),
            unsure: false,
            attempt: None,
        });
        if state == "welcome-code-unsure" {
            let sign_up = self.welcome.sign_up.as_mut().unwrap();
            sign_up.unsure = true;
            sign_up.attempt = Some(EndAttempt {
                code: "204816".to_string(),
                password: "joes-password".to_string(),
            });
            self.welcome.said = end_refused(
                &Err(api::Error::Slow {
                    idempotent: false,
                    sent: true,
                }),
                false,
            );
            self.mail_code
                .update(cx, |input, cx| input.set_value("204816", window, cx));
            self.password
                .update(cx, |input, cx| input.set_value("joes-password", window, cx));
            return;
        }
        let answer = match state {
            "welcome-code-wrong" => SignUpEnd::WrongCode,
            "welcome-code-ended" => SignUpEnd::Ended,
            "welcome-code-password" => SignUpEnd::Password(
                "The password has been found in data breaches and must no longer be used."
                    .to_string(),
            ),
            _ => return,
        };
        self.welcome.said = end_refused(&Ok(answer), false);
        if state != "welcome-code-password" {
            self.password
                .update(cx, |input, cx| input.set_value("joes-password", window, cx));
        }
        if state == "welcome-code-ended" {
            self.mail_code
                .update(cx, |input, cx| input.set_value("204816", window, cx));
        }
    }

    /// Says why the account is not signed in to or made, under the button,
    /// which a low window is scrolled to.
    fn account_refused(&mut self, said: Said) {
        self.welcome.said = Some(said);
        self.welcome.scroll.scroll_to_bottom();
    }

    /// The account that is signed in to, where `address` is the edge it was
    /// signed in to at. Whoever answers at another could sign in as the
    /// person with its session.
    pub(crate) fn account_at(&self, address: &str) -> Option<&SignedIn> {
        let edge = Address::parse(&self.means.edge).ok()?;
        self.account
            .as_ref()
            .filter(|_| Address::parse(address).is_ok_and(|address| address == edge))
    }

    /// The hosted row says what its address will ask for.
    pub(crate) fn hosted_label(&self, cx: &App) -> &'static str {
        match self.account_at(self.address.read(cx).value().trim()) {
            Some(_) => "Open",
            None => "Sign in",
        }
    }

    /// The pane of the first screens, with the title bar's band over it
    /// where the content reaches up into that.
    pub(crate) fn first_pane(
        &self,
        first: First,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let screen = match first {
            First::Run => div().size_full().flex().children(self.first_run.clone()),
            First::Waiting(words) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(palette.faint)
                .child(turning(words.to_string()).debug_selector(|| "welcome waiting".to_string())),
            First::At(At::Account) => self.account_screen(palette, cx),
            First::At(At::Make) => self.make_screen(palette, cx),
            First::At(At::Code) => self.code_screen(palette, cx),
            First::At(At::Yard) => self.yard_screen(palette, cx),
            First::At(At::Connect) => self.connect_screen(palette, cx),
        };
        div()
            .debug_selector(|| "welcome pane".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children((top > 0.).then(|| {
                band(top, palette)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child("footplate")
            }))
            // A yardmaster that comes up at a prompt of its harness's holds
            // the start back until it is answered on its screen.
            .children(self.blocked_rows(palette, cx))
            .child(div().flex_1().min_h_0().w_full().child(screen))
    }

    /// A question: `parts` in a column `width` rems wide, in the middle of
    /// the pane, which scrolls where they are higher than it. A `foot` stands
    /// under them and is always in view.
    fn question(
        &self,
        width: f32,
        context: &'static str,
        parts: Vec<AnyElement>,
        foot: Option<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        let footed = foot.is_some();
        div()
            .size_full()
            .flex()
            .flex_col()
            .key_context(context)
            .track_focus(&self.welcome.focus)
            // A field and a focused control answer Enter themselves.
            .on_action(cx.listener(|this, _: &GoOn, window, cx| {
                match this.welcome.focus.is_focused(window) {
                    true => this.welcome_enter(window, cx),
                    false => cx.propagate(),
                }
            }))
            .on_action(cx.listener(|this, _: &AwayDetails, _, cx| this.toggle_away_details(cx)))
            .child(
                div()
                    .id("welcome")
                    .debug_selector(|| "welcome scroll".to_string())
                    // As high as its parts over a foot, so that the two stand
                    // in the middle together, and lower where there is no room.
                    .map(|el| match footed {
                        true => el.flex_initial().pt_3().pb_5(),
                        false => el.flex_1().py_8(),
                    })
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.welcome.scroll)
                    .flex()
                    .flex_col()
                    .px_6()
                    .child(
                        // Two divs, as the first run's column has it.
                        div().w_full().flex_none().my_auto().child(
                            div()
                                .debug_selector(|| "welcome column".to_string())
                                .w(rems(width))
                                .max_w_full()
                                .mx_auto()
                                .flex()
                                .flex_col()
                                .text_size(rems(TYPE_BODY))
                                .children(parts),
                        ),
                    ),
            )
            .when(footed, |el| el.justify_center())
            .children(foot.map(|foot| {
                div()
                    .flex_none()
                    .w_full()
                    .px_6()
                    .pb_3()
                    .text_size(rems(TYPE_BODY))
                    .child(foot.w(rems(width)).max_w_full().mx_auto())
            }))
    }

    /// A question's step, its head and the line under that. Where other
    /// yards are listed they are a press away: no rail leads to them here.
    fn asked(
        &self,
        step: Option<String>,
        head: &'static str,
        line: impl Into<gpui::SharedString>,
        line_color: gpui::Rgba,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let others = self.settings.yards.len() > 1;
        let mut asked: Vec<AnyElement> = Vec::new();
        if step.is_some() || others {
            asked.push(
                div()
                    .pb_2p5()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .justify_between()
                    .gap_x_4()
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(text_measured("welcome step", step.unwrap_or_default())),
                    )
                    .children(others.then(|| {
                        kit_link("welcome switch".to_string(), "Switch yards").on_click(
                            cx.listener(|this, _, window, cx| this.toggle_switcher(window, cx)),
                        )
                    }))
                    .into_any_element(),
            );
        }
        asked.extend([
            div()
                .text_size(rems(TYPE_QUESTION))
                .font_weight(FontWeight::SEMIBOLD)
                .debug_selector(|| "welcome head".to_string())
                .child(text_measured("welcome head", head))
                .into_any_element(),
            div()
                .pt_2()
                .text_color(line_color)
                .debug_selector(|| "welcome lede".to_string())
                .child(text_measured("welcome lede", line))
                .into_any_element(),
        ]);
        asked
    }

    /// The account, with the way past it.
    fn account_screen(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let line = self
            .welcome
            .mailed
            .as_ref()
            .map_or_else(
                || "Your account at my.yardr.dev lets you reach your yard from your phone, and keeps any hosted yards. A yard on this computer needs no account.".to_string(),
                |email| mailed_words(email),
            );
        let line_color = if self.welcome.mailed.is_some() {
            palette.text
        } else {
            palette.faint
        };
        let sign_in = account_button("welcome sign in", "Sign in", "Signing in", self.signing_in)
            .on_click(cx.listener(|this, _, window, cx| this.sign_in_account(window, cx)));
        let make = kit_link("welcome make account".to_string(), "Make an account")
            .on_click(cx.listener(|this, _, _, cx| this.welcome_to(At::Make, cx)));
        let form = div()
            .pt_6()
            .flex()
            .flex_col()
            .gap_3()
            .child(account_field(
                "Email",
                "welcome email",
                &self.email,
                palette,
                false,
            ))
            .child(account_field(
                "Password",
                "welcome password",
                &self.password,
                palette,
                false,
            ))
            .child(sign_in)
            .children(self.account_said(palette, cx))
            .child(div().flex().flex_col().gap_1().child(other_form(
                "New to yardr?",
                make,
                palette,
            )));
        let mut parts = self.asked(
            Some("1 of 3".to_string()),
            "Sign in to yardr",
            line,
            line_color,
            palette,
            cx,
        );
        parts.push(form.into_any_element());
        let past = self.past_account(palette, cx);
        self.question(FORM, keys::SETUP_CONTEXT, parts, Some(past), cx)
    }

    /// The account's other form, which makes one.
    fn make_screen(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let make = account_button(
            "welcome make",
            "Send the code",
            "Sending it",
            self.asking_account(),
        )
        .on_click(cx.listener(|this, _, _, cx| this.sign_up_account(cx)));
        let sign_in = kit_link("welcome have one".to_string(), "Sign in")
            .on_click(cx.listener(|this, _, _, cx| this.welcome_to(At::Account, cx)));
        let handle = account_field(
            "Handle",
            "welcome handle",
            &self.handle_name,
            palette,
            false,
        )
        .child(
            meta_line(
                "Lowercase letters, digits and dashes, 3 to 20 of them. It names you in your yard's web addresses."
                    .to_string(),
                palette,
            ),
        );
        let form = div()
            .pt_6()
            .flex()
            .flex_col()
            .gap_3()
            .child(account_field(
                "Email",
                "welcome email",
                &self.email,
                palette,
                false,
            ))
            .child(handle)
            .child(make)
            .children(self.account_said(palette, cx))
            .child(other_form("Have one?", sign_in, palette));
        let mut parts = self.asked(
            Some("1 of 3".to_string()),
            "Make a yardr account",
            "We mail you a code to type here.",
            palette.faint,
            palette,
            cx,
        );
        parts.push(form.into_any_element());
        let past = self.past_account(palette, cx);
        self.question(FORM, keys::SETUP_CONTEXT, parts, Some(past), cx)
    }

    /// The code that was mailed and the new account's password. A code the
    /// edge took is asked for no more: a password is all that is wanted.
    fn code_screen(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let (email, minutes) = (self.welcome.sign_up.as_ref())
            .map_or(("", 60), |sign_up| (&sign_up.email, sign_up.minutes));
        let (head, line) = match self.code_taken() {
            true => (
                "Type another password",
                format!("The code for {email} was right. Only the password was refused."),
            ),
            false => ("Type the code", code_words(email, minutes)),
        };
        let uncertain = self
            .welcome
            .sign_up
            .as_ref()
            .is_some_and(|sign_up| sign_up.unsure);
        let locked = self.asking_account() || uncertain;
        let starting = self.welcome.making == Some(Call::Start);
        let make = account_button(
            "welcome make",
            "Make the account",
            "Making it",
            self.asking_account() && !starting,
        )
        .when(starting, |el| el.disabled(true))
        .on_click(cx.listener(|this, _, _, cx| this.end_sign_up(cx)));
        let sign_in = kit_link("welcome have one".to_string(), "Sign in")
            .on_click(cx.listener(|this, _, _, cx| this.welcome_to(At::Account, cx)));
        // The mail is there once its code was taken or has ended.
        let way = self.welcome.said.as_ref().and_then(|said| said.way);
        let awaited = !self.code_taken() && way.is_none() && !uncertain;
        let form =
            div()
                .pt_6()
                .flex()
                .flex_col()
                .gap_3()
                .children((!self.code_taken()).then(|| {
                    account_field("Code", "welcome code", &self.mail_code, palette, locked)
                }))
                .child(
                    account_field(
                        "New password",
                        "welcome password",
                        &self.password,
                        palette,
                        locked,
                    )
                    .child(meta_line("8 characters or more".to_string(), palette)),
                )
                .child(make)
                .children(self.account_said(palette, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(awaited.then(|| {
                            other_form("No mail? Look in spam, or", self.code_link(cx), palette)
                        }))
                        .child(other_form("Have an account?", sign_in, palette)),
                );
        let mut parts = self.asked(
            Some("1 of 3".to_string()),
            head,
            line,
            palette.text,
            palette,
            cx,
        );
        parts.push(form.into_any_element());
        let past = self.past_account(palette, cx);
        self.question(FORM, keys::SETUP_CONTEXT, parts, Some(past), cx)
    }

    /// Asks for another code, and says so while it does.
    fn code_link(&self, cx: &mut Context<Self>) -> Link {
        let words = match self.welcome.making {
            Some(Call::Start) => "Sending it",
            _ => "Send a new code",
        };
        kit_link("welcome new code".to_string(), words)
            .on_click(cx.listener(|this, _, _, cx| this.new_code(cx)))
    }

    /// What the account's button came to, with the way on beside it where
    /// there is one.
    fn account_said(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let said = self.welcome.said.clone()?;
        let page = |id: &str, words: &'static str, url: &'static str, cx: &mut Context<Self>| {
            kit_link(id.to_string(), words)
                .on_click(cx.listener(move |this, _, _, cx| (this.means.open.clone())(url, cx)))
        };
        let way = said.way.map(|way| match way {
            Way::Page => page("welcome web page", "Make it on the web page", SIGN_UP, cx),
            Way::Recovery => page(
                "welcome recovery",
                "Choose one in the browser",
                RECOVERY,
                cx,
            ),
            Way::Code => self.code_link(cx),
        });
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_x_2()
                .child(
                    div()
                        .max_w_full()
                        .text_color(palette.warn)
                        .debug_selector(|| "welcome said".to_string())
                        .child(text_measured("welcome said", said.why)),
                )
                .children(way),
        )
    }

    /// The way past the account, at the foot of each of its forms. Come back
    /// to, with an account signed in to, it says whose.
    fn past_account(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let (words, past) = match &self.account {
            Some(signed) => (format!("Signed in as {}.", signed.account), "Go on"),
            None => (
                "You can sign in later, when you pair your phone.".to_string(),
                "Not now",
            ),
        };
        div()
            .pt_3()
            .border_t_1()
            .border_color(palette.line)
            .flex()
            .items_baseline()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(text_measured("welcome later", words)),
            )
            .child(
                kit_link("welcome not now".to_string(), past)
                    .text_size(rems(TYPE_BODY))
                    .on_click(cx.listener(|this, _, _, cx| this.welcome_to(At::Yard, cx))),
            )
    }

    /// Where the yard runs: made here, whose getting ready stands in its
    /// row, or one that exists. At its foot the details of what was looked
    /// for and not found.
    fn yard_screen(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let working = self.first_run.is_some();
        let here = Button::new("way here")
            .primary()
            .label("Make a yard here")
            .child(Kbd::label("↵"))
            .debug_selector(|| "way here".to_string())
            .on_click(cx.listener(|this, _, window, cx| this.set_up_here(window, cx)));
        let connect = Button::new("welcome connect")
            .outline()
            .label("Connect")
            .disabled(working)
            .debug_selector(|| "welcome connect".to_string())
            .on_click(cx.listener(|this, _, _, cx| this.welcome_to(At::Connect, cx)));
        let puts = match cfg!(target_os = "macos") {
            true => {
                "Puts yardr and herdr, the program that runs the agents, on this computer when you press. Nothing downloads before that. If git is missing, Apple's own window offers it."
            }
            false => {
                "Puts yardr and herdr, the program that runs the agents, on this computer when you press. Nothing downloads before that."
            }
        };
        let step = match &self.account {
            Some(signed) => format!("2 of 3 · signed in as {}", signed.account),
            None => "2 of 3".to_string(),
        };
        let mut parts = self.asked(
            Some(step),
            "Where should your yard run?",
            "A yard is where your agents work, with a yardmaster you talk to who hands them the work.",
            palette.faint,
            palette,
            cx,
        );
        parts.push(
            ways(palette)
                .child(way(
                    "On this computer",
                    puts,
                    (!working).then_some(here),
                    self.first_run
                        .clone()
                        .map(IntoElement::into_any_element)
                        .into_iter()
                        .collect(),
                    palette,
                ))
                .child(way(
                    "A yard that exists",
                    "Another one on this computer, one at an address, or a hosted one. It brings its own agents.",
                    Some(connect),
                    Vec::new(),
                    palette,
                ))
                .into_any_element(),
        );
        parts.push(self.details(palette, cx).into_any_element());
        self.question(COLUMN, keys::WELCOME_CONTEXT, parts, None, cx)
    }

    /// The error and where the yard was looked for, shut at first, on a
    /// quiet link with its key.
    fn details(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let open = self.away_details;
        let line = |what: &'static str, words: String| {
            meta_line(words.clone(), palette).debug_selector(move || format!("away details {what}"))
        };
        div()
            .pt_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        kit_link(
                            "away details".to_string(),
                            format!("{} details", if open { "▾" } else { "▸" }),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_away_details(cx))),
                    )
                    .child(Kbd::label("d")),
            )
            .children(
                self.down
                    .clone()
                    .filter(|_| open)
                    .map(|why| line("why", why)),
            )
            .children(
                self.client
                    .as_ref()
                    .filter(|_| open)
                    .map(|client| line("place", client.place())),
            )
    }

    /// The ways to a yard that exists, each with its fields under its row
    /// once it is taken. A hosted yard's device is paired there too, after
    /// its sign-in.
    fn connect_screen(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let busy = self.pairing || self.signing_in;
        let hosted = self.hosted_label(cx);
        let rows = [
            (
                "way near",
                "Another yard on this computer",
                "One that was made in a folder other than the usual one.",
                "Open",
                Adding::Near,
            ),
            (
                "way far",
                "A yard at an address",
                "Its address, and the code its owner reads you.",
                "Pair",
                Adding::Far,
            ),
            (
                "way hosted",
                "A hosted yard",
                "Kept in an account at my.yardr.dev.",
                hosted,
                Adding::Hosted,
            ),
        ];
        let mut parts = vec![
            div()
                .flex()
                .pb_3()
                .child(
                    kit_link("welcome back".to_string(), "← Where your yard runs").on_click(
                        cx.listener(|this, _, window, cx| {
                            // Out of a way's fields first, as esc is.
                            if this.adding.is_some() {
                                this.leave_adding(window, cx);
                            }
                            if this.asks(cx) == Some(At::Connect) {
                                this.welcome_to(At::Yard, cx);
                            }
                        }),
                    ),
                )
                .into_any_element(),
        ];
        parts.extend(self.asked(
            None,
            "Connect to a yard that exists",
            "It has its agents already, so you go straight to its yardmaster.",
            palette.faint,
            palette,
            cx,
        ));
        let mut list = ways(palette);
        for (id, name, line, label, adding) in rows {
            // The code of a hosted yard that was just added is its row's.
            let open = self.adding.as_ref() == Some(&adding)
                || (adding == Adding::Hosted && matches!(self.adding, Some(Adding::Again(_))));
            let button =
                Button::new(id)
                    .outline()
                    .label(label)
                    .selected(open)
                    .disabled(busy || self.welcome.pairs.is_some())
                    .debug_selector(move || id.to_string())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_yard(adding.clone(), window, cx)
                    }))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
            let under = match open {
                true => self.yard_asked(palette, cx),
                false => Vec::new(),
            };
            list = list.child(way(name, line, Some(button), under, palette));
        }
        parts.push(list.into_any_element());
        if self.answers_under_adding() {
            parts.push(
                meta_line(
                    "This yard answers again: esc opens it.".to_string(),
                    palette,
                )
                .pt_3()
                .debug_selector(|| "away answers".to_string())
                .into_any_element(),
            );
        }
        // What came of a way that stands open no longer.
        if self.adding.is_none() {
            parts.push(
                div()
                    .pt_3()
                    .children(self.yard_asked(palette, cx))
                    .into_any_element(),
            );
        }
        self.question(COLUMN, keys::SETUP_CONTEXT, parts, None, cx)
    }
}

/// What the code's question says of the mail. The edge answers alike for an
/// email that has an account, and mails that one nothing.
fn code_words(email: &str, minutes: u64) -> String {
    let long = match minutes {
        60 => "an hour".to_string(),
        minutes => format!("{minutes} minutes"),
    };
    format!("If {email} has no account yet, a code is on its way there. It is good for {long}.")
}

/// What the sign-in says after a sign-up that an edge from before the code
/// took. It mails nothing to an email that has an account either.
fn mailed_words(email: &str) -> String {
    format!(
        "If {email} has no account yet, a link is on its way there. Set your password on the page it opens, then sign in here."
    )
}

/// A field of the account's forms, under its name.
fn account_field(
    name: &'static str,
    id: &'static str,
    field: &Entity<InputState>,
    palette: Palette,
    disabled: bool,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(meta_line(name.to_string(), palette))
        .child(
            div()
                .debug_selector(move || id.to_string())
                .child(kit_input(field).disabled(disabled)),
        )
}

/// The filled button of the account's forms, which turns while it `works`.
fn account_button(
    id: &'static str,
    label: &'static str,
    working: &'static str,
    works: bool,
) -> Button {
    Button::new(id)
        .primary()
        .w_full()
        .label(if works { working } else { label })
        .when(!works, |el| el.child(Kbd::label("↵")))
        .loading(works)
        .disabled(works)
        .debug_selector(move || id.to_string())
}

/// The line under an account's form that leads to the other one.
fn other_form(words: &'static str, link: Link, palette: Palette) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap_x_1()
        .child(meta_line(words.to_string(), palette))
        .child(link)
}

/// The rows of a question, ruled apart from what is over them.
fn ways(palette: Palette) -> Div {
    div()
        .mt_5()
        .border_t_1()
        .border_color(palette.line)
        .flex()
        .flex_col()
}

/// A row: its name with a line under it, its button at the right, or under
/// them where there is no room, and what it opened under those.
fn way(
    name: &'static str,
    line: &'static str,
    button: Option<Button>,
    under: Vec<AnyElement>,
    palette: Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .py_3()
        .border_b_1()
        .border_color(palette.line)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_x_4()
                .gap_y_1p5()
                .child(
                    div()
                        .flex_1()
                        .min_w(rems(14.))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(rems(TYPE_LABEL))
                                .font_weight(FontWeight::MEDIUM)
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(text_measured(name, line)),
                        ),
                )
                .children(button.map(|button| div().flex_none().child(button))),
        )
        .children(under)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_up_is_held_to_what_the_edge_takes() {
        for (handle, email, sent) in [
            ("jo-2", "jo+yard@example.net", "jo-2"),
            (" Jo2 ", " jo@mail.example.net ", "jo2"),
            ("0123456789abcdefghij", "a@b.c", "0123456789abcdefghij"),
        ] {
            assert_eq!(
                sign_up_form(handle, email),
                Ok((sent.to_string(), email.trim().to_string())),
                "{handle}"
            );
        }
        for handle in [
            "",
            "jo",
            "-jo",
            "jo_2",
            "jo 2",
            "jöe",
            "0123456789abcdefghijk",
        ] {
            let why = sign_up_form(handle, "jo@example.net").unwrap_err();
            assert!(why.starts_with("A handle is"), "{handle}: {why}");
        }
        for email in [
            "",
            "jo",
            "@example.net",
            "jo@example",
            "jo@.net",
            "jo@example.",
            "jo@a@example.net",
            "jo mar@example.net",
            "jo@example.net,ana@example.net",
            "jo;ana@example.net",
        ] {
            let why = sign_up_form("joe", email).unwrap_err();
            assert!(why.starts_with("An email address"), "{email}: {why}");
        }
    }

    /// Spaces that came with a pasted code are taken out of it.
    #[test]
    fn a_code_is_six_digits() {
        for typed in ["204816", " 204 816\n", "2 0 4 8 1 6"] {
            assert_eq!(six_digits(typed).as_deref(), Some("204816"), "{typed}");
        }
        for typed in ["", "20481", "2048160", "20481a", "204-816", "٢٠٤٨١٦"] {
            assert_eq!(six_digits(typed), None, "{typed}");
        }
    }

    fn slow(sent: bool) -> api::Error {
        api::Error::Slow {
            idempotent: false,
            sent,
        }
    }

    /// Only what is known not to have made an account is a refusal, and the
    /// edge's page is offered where this form may not get through.
    #[test]
    fn an_answer_to_a_sign_up_says_what_is_known_of_it() {
        let code = SignUpStart::Code {
            signup: "a.b".to_string(),
            minutes: 60,
        };
        for taken in [code, SignUpStart::Link] {
            assert_eq!(start_refused(&Ok(taken), "joe"), None);
        }
        let gone = api::Error::Down(std::io::ErrorKind::ConnectionRefused.into());
        let page = Some(Way::Page);
        for (answer, why, way) in [
            (
                Ok(SignUpStart::Shape),
                "The handle or the email was not taken.",
                None,
            ),
            (Ok(SignUpStart::Taken), "The handle joe is taken.", None),
            (Ok(SignUpStart::TooMany(None)), "Too many tries.", None),
            (
                Ok(SignUpStart::Unfinished),
                "my.yardr.dev has not said",
                page,
            ),
            (Err(slow(true)), "my.yardr.dev has not said", page),
            (Err(slow(false)), "my.yardr.dev could not", page),
            (Err(gone), "my.yardr.dev could not", page),
        ] {
            let said = start_refused(&answer, "joe").unwrap();
            assert!(said.why.starts_with(why), "{said:?}");
            assert_eq!(said.way, way, "{said:?}");
        }
    }

    /// The end's answers, the same one twice where it says another thing
    /// once the code was taken.
    #[test]
    fn an_answer_to_a_code_says_what_is_wanted_next() {
        assert_eq!(end_refused(&Ok(SignUpEnd::Made), false), None);
        let refused = |why: &str| Ok(SignUpEnd::Password(why.to_string()));
        for (answer, taken, why, way) in [
            (Ok(SignUpEnd::Shape), false, NO_CODE, None),
            (
                Ok(SignUpEnd::WrongCode),
                false,
                "That is not the code.",
                None,
            ),
            (
                Ok(SignUpEnd::Ended),
                false,
                "That code has ended. Ask for a new one.",
                Some(Way::Code),
            ),
            (Ok(SignUpEnd::Ended), true, NO_PASSWORD, Some(Way::Recovery)),
            (
                refused("It is in a breach."),
                false,
                "It is in a breach.",
                None,
            ),
            (
                refused(""),
                false,
                "That password was not taken. Choose another.",
                None,
            ),
            (Ok(SignUpEnd::Unfinished), false, NOT_SAID, None),
            (Err(slow(true)), true, NOT_SAID, None),
            (Err(slow(false)), false, NOT_ASKED, None),
        ] {
            let said = end_refused(&answer, taken).unwrap();
            assert_eq!((said.why.as_str(), said.way), (why, way));
        }
    }

    #[test]
    fn a_wait_is_told_in_minutes_up_to_an_hour_and_in_hours_past_it() {
        for (wait, when) in [
            (None, "later"),
            (Some(0), "in a minute"),
            (Some(60), "in a minute"),
            (Some(61), "in 2 minutes"),
            (Some(59 * 60), "in 59 minutes"),
            (Some(59 * 60 + 1), "in an hour"),
            (Some(3600), "in an hour"),
            (Some(3601), "in 2 hours"),
            (Some(20 * 3600), "in 20 hours"),
        ] {
            assert_eq!(
                too_many(wait.map(Duration::from_secs)).why,
                format!("Too many tries. Try again {when}.")
            );
        }
    }
}
