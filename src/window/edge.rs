//! "Use It From Your Phone": setup's last step, which the first run ends in,
//! and what Pair a Phone of the Yard view is while the yard is not connected
//! to its edge. Its parts, in order: a free account, connecting this machine's
//! yard, the phone's app, the pairing with its code to scan, and starting the
//! yard with the computer. A finished one folds to one line.
//!
//! Connecting is the terminal's `yardr edge connect` in the window: footplate
//! starts it on the person's press alone, shows the keys and the code it
//! prints while the page shows, and opens the page the person approves the
//! yard on. Nothing here talks to the edge.

use std::sync::{Arc, LazyLock};

use gpui::{
    AnyElement, Context, Div, Focusable, FontWeight, Window, div, img, prelude::*, px, rems,
};
use gpui_kit::component::{Disableable as _, IconName};

use super::Footplate;
use super::access::{QR_GROUND, QR_PAD};
use super::agents::key_bar_wrapped_of;
use super::asks::qr_png;
use super::chrome::fault_line;
use super::keys::{MAC, row};
use super::metrics::{FORM_WIDTH, RADIUS_CARD, ROW_LAMP_GAP, ROW_MARK};
use super::state::{Account, EdgeConnecting, PhoneSteps, SwitchBusy};
use super::ui::{self, kit_link, tip_of};
use super::words::capital;
use crate::model::{self, Model, Outcome, Selected};
use crate::select;
use crate::setup::{self, EdgeConnect, EdgeSaid};
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_QUESTION, TYPE_SECTION};

/// What the page is called, as setup's last step.
pub(crate) const PHONE_TITLE: &str = "Use It From Your Phone";
/// Where a free account is made.
const SIGN_UP: &str = "https://my.yardr.dev/signup";
/// What connecting does, said before it is done.
const EDGE_DOES: &str =
    "my.yardr.dev takes this yard's webhooks, and lets the phones you pair reach it.";
/// Where yardr's makers publish the edge's key, to compare the one shown
/// with: a machine between the yard and the edge cannot change both.
const EDGE_KEY_PAGE: &str = "https://yardr.dev/edge";
/// How often the page is drawn again while a code stands, for its minutes.
const EDGE_TICK: std::time::Duration = std::time::Duration::from_secs(20);

/// The phone's app: each store's name, its page there and that page as a QR
/// code for the phone, which is drawn once.
type Store = (&'static str, &'static str, Option<Arc<gpui::Image>>);
static STORES: LazyLock<[Store; 2]> = LazyLock::new(|| {
    [
        ("App Store", "https://apps.apple.com/app/id6827048068"),
        (
            "Google Play",
            "https://play.google.com/store/apps/details?id=dev.yardr.footplate",
        ),
    ]
    .map(|(name, page)| {
        let image = |png| Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png));
        (name, page, qr_png(page).map(image))
    })
});
/// The side of a store's QR code: a phone reads it off the screen, and it
/// stays smaller than the pairing's.
const STORE_QR: f32 = 144.;

impl Footplate {
    /// Starts `yardr edge connect` for the open yard and follows what it
    /// says. It acts as the window does on the yard's socket, since yardr
    /// takes a connect from the operator alone and the login may be called
    /// otherwise.
    pub(crate) fn connect_edge(&mut self, cx: &mut Context<Self>) {
        let me = self
            .model
            .as_ref()
            .filter(|m| m.edge_offered())
            .map(|m| m.me().to_string());
        let (Some(me), None) = (me, &self.edge_connect) else {
            return;
        };
        let Some(yardr) = self.switch_yardr() else {
            return;
        };
        let yardr = setup::Yardr {
            actor: Some(me),
            ..yardr
        };
        cx.notify();
        self.edge_failed = None;
        let run = match EdgeConnect::start(&yardr) {
            Ok(run) => run,
            Err(why) => {
                self.edge_failed = Some(why);
                return;
            }
        };
        let said = run.said.clone();
        let following = cx.spawn(async move |this, cx| {
            while let Ok(said) = said.recv().await {
                if this
                    .update(cx, |this, cx| this.edge_said(said, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let ticking = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(EDGE_TICK).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        self.edge_connect = Some(EdgeConnecting {
            _run: Some(run),
            code: None,
            _following: Some((following, ticking)),
        });
    }

    /// The connect says how it goes: the code to approve the yard with,
    /// whose page opens at once, or how it ended. Connected, the part folds
    /// and the pairing is read again: one that was open without a QR has its
    /// address now.
    pub(crate) fn edge_said(&mut self, said: EdgeSaid, cx: &mut Context<Self>) {
        cx.notify();
        match said {
            EdgeSaid::Code(code) => {
                if let Some(connecting) = self.edge_connect.as_mut() {
                    connecting.code = Some(code);
                }
                self.open_edge_page(cx);
            }
            EdgeSaid::Done(edge) => {
                self.leave_edge();
                let edge = Some(Ok(edge));
                self.edge_told += 1;
                self.switch_edge = edge.clone();
                self.read_edge(edge, cx);
                self.refresh_switch(cx);
            }
            EdgeSaid::Failed(why) => {
                self.edge_connect = None;
                self.edge_failed = Some(why);
            }
        }
    }

    /// Where the yard stands with its edge, as a reading or a connect that
    /// ended said it.
    pub(crate) fn read_edge(
        &mut self,
        edge: Option<Result<setup::EdgeStatus, String>>,
        cx: &mut Context<Self>,
    ) {
        self.change(cx, |m| m.edge_read(edge));
    }

    /// Opens the page the yard is approved on, once there is a code to
    /// enter there.
    fn open_edge_page(&self, cx: &mut Context<Self>) {
        let code = self.edge_connect.as_ref().and_then(|c| c.code.as_ref());
        if let Some(code) = code.filter(|code| setup::is_page(&code.connect_url)) {
            (self.means.open)(&code.connect_url, cx);
        }
    }

    /// Opens the page a free account is made on. Connect is the next to
    /// press from here on, and is not pressed for the person: a sign-up by
    /// mail can take longer than its code lasts.
    fn make_account(&mut self, cx: &mut Context<Self>) {
        (self.means.open)(SIGN_UP, cx);
        self.phone.account = Account::Asked;
        cx.notify();
    }

    /// Whether Pair a Phone shows, and is these steps.
    pub(crate) fn phone_open(&self) -> bool {
        self.people_shown() == Some(Selected::Pairing)
            && self.model.as_ref().is_some_and(Model::phone_steps)
    }

    /// Whether making an account is what comes first: nothing was done about
    /// one, and no connect was tried.
    fn account_first(&self) -> bool {
        self.phone.account == Account::Unasked
            && self.edge_connect.is_none()
            && self.edge_failed.is_none()
    }

    /// Enter on the page: what its filled button does, once for a press. A key
    /// that is held would open the approval's page again at each repeat.
    pub(crate) fn phone_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let (paired, connected) = (model.phone_paired().is_some(), model.edge_connected());
        self.hold_key(cx);
        if paired {
            return self.leave_phone(window, cx);
        }
        if connected {
            return;
        }
        match self.edge_connect {
            Some(_) => self.open_edge_page(cx),
            None if self.account_first() => self.make_account(cx),
            None => self.connect_edge(cx),
        }
    }

    /// `h`: the first of the account and the app that still stands is had.
    pub(crate) fn phone_have(&mut self, cx: &mut Context<Self>) {
        match self.phone_to_have() {
            Some(Had::Account) => self.phone.account = Account::Had,
            Some(Had::App) => self.phone.app = true,
            None => return,
        }
        cx.notify();
    }

    /// What the button that `h` presses says is had, where one stands.
    fn phone_to_have(&self) -> Option<Had> {
        let model = self.model.as_ref().filter(|_| self.phone_open())?;
        if !model.edge_connected() && self.phone.account != Account::Had {
            return Some(Had::Account);
        }
        let stands = !self.phone.app && model.pairing().is_none() && model.phone_paired().is_none();
        stands.then_some(Had::App)
    }

    /// Whether the page offers to start the yard with the computer: it does
    /// not already, and this system can.
    fn phone_login_offered(&self) -> bool {
        self.phone_open()
            && self
                .switch_status
                .as_ref()
                .is_some_and(|s| !s.starts_at_login() && s.daemon_service().supported)
    }

    /// `s`, and the button: the yard starts when this computer starts.
    pub(crate) fn phone_login(&mut self, cx: &mut Context<Self>) {
        if self.phone_login_offered() && self.switch_busy.is_none() {
            self.phone.login = true;
            self.set_login(true, cx);
        }
    }

    /// `i`: the keys go to the phone's name, once the page draws it.
    pub(crate) fn phone_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.phone_open() && self.model.as_ref().is_some_and(Model::pairing_form) {
            window.focus(&self.device_name.focus_handle(cx), cx);
        }
    }

    /// Not Now, and the way on once a phone is paired: what was open under
    /// the Yard view, which after setup is the yardmaster's conversation.
    pub(crate) fn leave_phone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.phone_open() {
            self.toggle_agents(window, cx);
        }
    }

    /// How far the connecting is, in the page's head and under its row's
    /// name; none where neither has it to say.
    pub(crate) fn phone_summary(&self) -> Option<&'static str> {
        let model = self.model.as_ref()?;
        Some(match self.edge_connect.as_ref().map(|c| c.code.is_some()) {
            Some(false) => "connecting",
            Some(true) => "waiting for your approval",
            None if model.edge_offered() => "not connected yet",
            None => return self.phone_open().then_some("connected"),
        })
    }

    /// Nothing of a connect is held any more: a yardr that waits for the
    /// approval ends, having written nothing.
    pub(crate) fn leave_edge(&mut self) {
        self.edge_connect = None;
        self.edge_failed = None;
    }

    /// Stop, or Esc: the part is as it was before Connect.
    pub(crate) fn stop_edge(&mut self, cx: &mut Context<Self>) {
        self.leave_edge();
        cx.notify();
    }

    /// Ends a connect whose page shows no longer, however it was left, as
    /// each frame is drawn, and forgets which parts were folded.
    pub(crate) fn sync_phone(&mut self) {
        if !self.phone_open() {
            self.leave_edge();
            self.phone = PhoneSteps::default();
        }
    }

    /// The page: its parts in order, under a head with Not Now, or Done once
    /// a phone is paired.
    pub(crate) fn talk_phone(
        &self,
        model: &Model,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let paired = model.phone_paired().is_some();
        let leave = match paired {
            true => ui::button_filled("phone done", "Done"),
            false => ui::button_bezel("phone later", "Not Now"),
        };
        let mut head = ui::pane_head("phone", PHONE_TITLE, palette);
        if let Some(words) = self.phone_summary() {
            head = head.quiet(capital(words));
        }
        let head = head
            .trail(leave.on_click(cx.listener(|this, _, window, cx| this.leave_phone(window, cx))));
        let parts = div()
            .flex()
            .flex_col()
            .gap_6()
            .child(self.account_part(model, palette, cx))
            .child(self.connect_part(model, palette, cx))
            .child(self.app_part(model, palette, cx))
            .child(self.pairing_part(model, pane, palette, cx))
            .children(self.login_part(palette, cx));
        let body = self
            .access_body("phone")
            .child(ui::measure(FORM_WIDTH, false, parts));
        let foot = self.hints().then(|| {
            self.foot_clear(key_bar_wrapped_of(
                "phone",
                &self.phone_keys(model),
                palette,
            ))
        });
        self.access_pane(head, body).children(foot)
    }

    /// The page's keys as it stands, for its key hint bar.
    fn phone_keys(&self, model: &Model) -> Vec<super::keys::Row> {
        let enter = |what| row("enter", what, MAC);
        let waits = self.edge_connect.as_ref().map(|c| c.code.is_some());
        let mut keys = match (model.edge_connected(), waits) {
            (true, _) if model.phone_paired().is_some() => vec![enter("done")],
            (true, _) => Vec::new(),
            (_, Some(true)) => vec![enter("open my.yardr.dev")],
            (_, Some(false)) => Vec::new(),
            (_, None) if self.account_first() => vec![enter("make a free account")],
            (_, None) if self.edge_failed.is_some() => vec![enter("try again")],
            (_, None) => vec![enter("connect")],
        };
        keys.push(match waits {
            Some(_) => row("escape", "stop", MAC),
            None => row("escape", "not now", MAC),
        });
        keys.extend(self.phone_to_have().map(|have| match have {
            Had::Account => row("h", "have an account", MAC),
            Had::App => row("h", "have the app", MAC),
        }));
        if model.pairing_form() {
            keys.push(row("i", "phone's name", MAC));
        }
        if self.phone_login_offered() {
            keys.push(row("s", "start at login", MAC));
        }
        keys
    }

    /// The free account: the page it is made on, and I Have One.
    fn account_part(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        if model.edge_connected() || self.phone.account == Account::Had {
            return finished("account", "You have an account".to_string(), palette);
        }
        let make = match self.account_first() {
            true => ui::button_filled("phone account", "Make a Free Account"),
            false => ui::button_bezel("phone account", "Make a Free Account"),
        };
        part("account", "An Account at my.yardr.dev").child(
            buttons()
                .child(make.on_click(cx.listener(|this, _, _, cx| this.make_account(cx))))
                .child(
                    ui::button_bezel("phone account have", "I Have One").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.phone.account = Account::Had;
                            cx.notify();
                        },
                    )),
                ),
        )
    }

    /// Connecting the yard: what it does with Connect, then the code and the
    /// keys while the approval is waited for, or why it failed.
    fn connect_part(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        if let (true, Some(Ok(line))) = (model.edge_connected(), model.edge_line()) {
            return finished("edge", line, palette);
        }
        let part = part("edge", "Connect This Yard");
        match self.edge_connect.as_ref().map(|c| c.code.as_ref()) {
            None => part.child(self.edge_start(palette, cx)),
            Some(None) => part
                .child(ui::setting_note(
                    "edge asking",
                    "Asking my.yardr.dev\u{2026}",
                    palette,
                ))
                .child(buttons().child(self.edge_stop(cx))),
            Some(Some(code)) => part.child(self.edge_code(code, palette, cx)),
        }
    }

    /// Before a connect: what it does, why the last one failed where one
    /// did, and the button that starts it.
    fn edge_start(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let (id, label) = match self.edge_failed {
            None => ("edge connect", "Connect"),
            Some(_) => ("edge again", "Try Again"),
        };
        let start = match self.account_first() {
            true => ui::button_bezel(id, label),
            false => ui::button_filled(id, label),
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(ui::setting_note("edge does", EDGE_DOES, palette))
            .children(
                (self.edge_failed.as_ref())
                    .map(|why| fault_line("edge failed", capital(why), palette)),
            )
            .child(start.on_click(cx.listener(|this, _, _, cx| this.connect_edge(cx))))
    }

    fn edge_stop(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        ui::button_bezel("edge stop", "Stop")
            .on_click(cx.listener(|this, _, _, cx| this.stop_edge(cx)))
    }

    /// While the approval is waited for: the code to enter with its minutes,
    /// the page again, and both keys, to compare.
    fn edge_code(&self, code: &setup::EdgeCode, palette: Palette, cx: &mut Context<Self>) -> Div {
        let quiet = |what: &'static str, words: String| {
            ui::setting_note(&format!("edge {what}"), words, palette)
        };
        let group = || div().w_full().flex().flex_col().gap_1();
        let copied = code.code.clone();
        let left = model::pairing_left(&code.expires, &chrono::Utc::now());
        let enter = group()
            .child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .child("Sign in at my.yardr.dev, or sign up, and enter this code:"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.mono_words(
                        "edge code".to_string(),
                        select::key(("edge", "code", code.code.as_str())),
                        code.code.clone(),
                        TYPE_QUESTION,
                        cx,
                    ))
                    .child(
                        ui::button_symbol("edge copy", IconName::Copy, tip_of("Copy Code", None))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    copied.clone(),
                                ))
                            }),
                    ),
            )
            .when(!left.is_empty(), |el| {
                el.child(quiet("left", capital(&left)))
            });
        let acts = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                ui::button_filled("edge open", "Open my.yardr.dev")
                    .on_click(cx.listener(|this, _, _, cx| this.open_edge_page(cx))),
            )
            .child(self.edge_stop(cx));
        let key = |what: &'static str, key: &str| {
            self.mono_words(
                format!("edge {what}"),
                select::key(("edge", what, key)),
                format!("ed25519:{key}"),
                TYPE_CODE,
                cx,
            )
        };
        let theirs = group()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child("The edge's key; compare it with\u{a0}")
                    .child(
                        kit_link("edge key page".to_string(), "yardr.dev/edge")
                            .text_size(rems(TYPE_BODY))
                            .on_click(
                                cx.listener(|this, _, _, cx| (this.means.open)(EDGE_KEY_PAGE, cx)),
                            ),
                    ),
            )
            .child(key("key", &code.edge_key));
        let ours = group()
            .child(quiet(
                "yard key head",
                format!(
                    "This yard's key; the page shows its start, and the name {}",
                    model::plain(&code.name)
                ),
            ))
            .child(key("yard key", &code.yard_key));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(enter)
            .child(acts)
            .child(theirs)
            .child(ours)
    }

    /// The phone's app: each store's page as a QR code and a link. While a
    /// pairing is open the codes fold away, so that the one that stands to
    /// scan is the pairing's.
    fn app_part(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        if self.phone.app || model.phone_paired().is_some() {
            return finished("app", "Your phone has footplate".to_string(), palette);
        }
        let link = |name: &'static str, page: &'static str, cx: &mut Context<Self>| {
            kit_link(format!("phone app {name}"), name)
                .text_size(rems(TYPE_BODY))
                .on_click(cx.listener(move |this, _, _, cx| (this.means.open)(page, cx)))
        };
        let part = part("app", "footplate on Your Phone");
        if model.pairing().is_some() {
            let links: Vec<_> = STORES
                .iter()
                .map(|(name, page, _)| link(name, page, cx))
                .collect();
            return part.child(buttons().children(links));
        }
        let stores: Vec<Div> = STORES
            .iter()
            .map(|(name, page, qr)| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .children(qr.clone().map(|image| {
                        div()
                            .flex_none()
                            .p(px(QR_PAD))
                            .bg(QR_GROUND)
                            .border_1()
                            .border_color(palette.line)
                            .rounded(px(RADIUS_CARD))
                            .child(
                                img(image)
                                    .size(px(STORE_QR))
                                    .debug_selector(move || format!("phone app qr {name}")),
                            )
                    }))
                    .child(link(name, page, cx))
            })
            .collect();
        part.child(div().flex().flex_wrap().gap_5().children(stores))
            .child(
                buttons().child(ui::button_bezel("phone app have", "I Have It").on_click(
                    cx.listener(|this, _, _, cx| {
                        this.phone.app = true;
                        cx.notify();
                    }),
                )),
            )
    }

    /// The pairing, as Pair a Phone has it. Until the yard is connected its
    /// code is none a phone could scan, so none is offered; one that is open
    /// already is shown.
    fn pairing_part(
        &self,
        model: &Model,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        if let Some(device) = model.phone_paired() {
            let words = format!("{} is paired", model::plain(device));
            return finished("pairing", words, palette);
        }
        let body: AnyElement = match model.pairing() {
            None if !model.edge_connected() => ui::setting_note(
                "phone pairing waits",
                "The code to scan comes once the yard is connected.",
                palette,
            )
            .into_any_element(),
            _ => self
                .pairing_body(model, pane, palette, cx)
                .into_any_element(),
        };
        part("pairing", "Pair Your Phone").child(body)
    }

    /// The offer to start the yard with the computer, where it does not
    /// already and this system can.
    fn login_part(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let status = self.switch_status.as_ref()?;
        if status.starts_at_login() {
            return self.phone.login.then(|| {
                let words = "The yard starts when this computer starts".to_string();
                finished("login", words, palette)
            });
        }
        let busy = self.switch_busy == Some(SwitchBusy::Login);
        self.phone_login_offered().then(|| {
            part("login", "Start at Login")
                .child(ui::setting_note(
                    "phone login does",
                    "Your phone reaches the yard only while it runs.",
                    palette,
                ))
                .child(
                    buttons().child(
                        ui::button_bezel("phone login", "Start with This Computer")
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.phone_login(cx))),
                    ),
                )
        })
    }
}

/// What a person can say they have already.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Had {
    Account,
    App,
}

/// A part of the page that is still to do, under its name.
fn part(what: &'static str, title: &'static str) -> Div {
    div()
        .debug_selector(move || format!("phone part {what}"))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_size(rems(TYPE_SECTION))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

/// A part that is done, as one line.
fn finished(what: &'static str, words: String, palette: Palette) -> Div {
    div()
        .debug_selector(move || format!("phone done {what}"))
        .flex()
        .items_center()
        .gap(px(ROW_LAMP_GAP))
        .text_size(rems(TYPE_BODY))
        .child(ui::outcome_glyph(Outcome::Approved, ROW_MARK, palette.ok))
        .child(div().min_w_0().child(words))
}

/// A part's row of controls.
fn buttons() -> Div {
    div().flex().flex_wrap().items_center().gap_2()
}
