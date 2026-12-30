//! "Use it from your phone": what "Pair a phone" opens while the yard is not
//! connected to its edge. Its parts, in order: a free account, connecting this machine's
//! yard, the phone's app, the pairing with its code to scan, and starting
//! the yard with the computer. A finished one folds to one line.
//!
//! Connecting is the terminal's `yardr edge connect` in the window:
//! footplate starts it on the person's press alone, shows the keys and the
//! code it prints while the pane shows, and opens the page the person
//! approves the yard on. Nothing here talks to the edge.

use std::sync::{Arc, LazyLock};

use gpui::{
    AnyElement, Context, Div, Focusable, FontWeight, Window, div, img, prelude::*, px, rems,
};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::ButtonVariants as _;

use super::Footplate;
use super::agents::key_bar_wrapped_of;
use super::ask::card_kit_button;
use super::asks::qr_png;
use super::metrics::{ROW_LAMP_GAP, ROW_MARK};
use super::providers::waiting;
use super::state::{Account, EdgeConnecting, PhoneSteps, SwitchBusy};
use super::ui::{kit_link, outcome_glyph};
use crate::model::{self, Mode, Model, Outcome, Selected};
use crate::select;
use crate::setup::{self, EdgeConnect, EdgeSaid};
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_META, TYPE_QUESTION, TYPE_SECTION};

/// What the pane is called.
pub(crate) const PHONE_TITLE: &str = "Use it from your phone";
/// Where a free account is made.
pub(crate) const SIGN_UP: &str = "https://my.yardr.dev/signup";
/// Where an account that has no password yet, or a forgotten one, gets one.
pub(crate) const RECOVERY: &str = "https://my.yardr.dev/account/recovery";
/// What says that a part is done already, the account's and the app's.
const HAVE_ACCOUNT: &str = "I have one";
const HAVE_APP: &str = "I have it";
/// What connecting does, said before it is done.
const EDGE_DOES: &str =
    "my.yardr.dev takes this yard's webhooks, and lets the phones you pair reach it.";
/// Where yardr's makers publish the edge's key, to compare the one shown
/// with: a machine between the yard and the edge cannot change both.
const EDGE_KEY_PAGE: &str = "https://yardr.dev/edge";
/// How often the pane is drawn again while a code stands, for its minutes.
const EDGE_TICK: std::time::Duration = std::time::Duration::from_secs(20);

/// The phone's app: each store's name, its page there and that page as a QR
/// for the phone, which is drawn once.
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
/// The side of a store's QR: a phone reads it off the screen, and it stays
/// smaller than the pairing's.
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
                self.change(cx, |m| m.edge_read(edge));
                self.refresh_switch(cx);
            }
            EdgeSaid::Failed(why) => {
                self.edge_connect = None;
                self.edge_failed = Some(why);
            }
        }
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

    /// Whether the pane is what the open row shows.
    pub(crate) fn phone_open(&self) -> bool {
        self.model.as_ref().is_some_and(Model::phone_steps)
    }

    /// Whether making an account is what comes first: nothing was done about
    /// one, and no connect was tried.
    fn account_first(&self) -> bool {
        self.phone.account == Account::Unasked
            && self.edge_connect.is_none()
            && self.edge_failed.is_none()
    }

    /// Enter on the pane: what its filled button does.
    pub(crate) fn phone_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        if model.phone_paired().is_some() {
            return self.leave_phone(window, cx);
        }
        if model.edge_connected() {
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
            Some(HAVE_ACCOUNT) => self.phone.account = Account::Had,
            Some(_) => self.phone.app = true,
            None => return,
        }
        cx.notify();
    }

    /// The label of the button `h` presses, where one stands.
    fn phone_to_have(&self) -> Option<&'static str> {
        let model = self.model.as_ref().filter(|m| m.phone_steps())?;
        if !model.edge_connected() && self.phone.account != Account::Had {
            return Some(HAVE_ACCOUNT);
        }
        let stands = !self.phone.app && model.pairing().is_none() && model.phone_paired().is_none();
        stands.then_some(HAVE_APP)
    }

    /// Whether the pane offers to start the yard with the computer: it does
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

    /// "Not now", and the way on once a phone is paired: the yardmaster's
    /// conversation, with the keys in its line. Nothing is kept of it.
    pub(crate) fn leave_phone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_edge();
        let yardmaster = self.yardmaster();
        self.change(cx, |m| match m.has_row(&yardmaster) {
            true => m.select(yardmaster),
            false => m.show(Mode::Chat, None),
        });
        window.focus(&self.line.focus_handle(cx), cx);
    }

    /// The yardmaster's row, by the name the first run gave them where it
    /// made the yard.
    pub(crate) fn yardmaster(&self) -> Selected {
        Selected::Conversation(self.yardmaster_name().to_string())
    }

    /// The yardmaster's name, as [`Footplate::yardmaster`] has it.
    pub(crate) fn yardmaster_name(&self) -> &str {
        self.setup_yardmaster
            .as_deref()
            .unwrap_or(model::YARDMASTER)
    }

    /// Nothing of a connect is held any more: a yardr that waits for the
    /// approval ends, having written nothing.
    pub(crate) fn leave_edge(&mut self) {
        self.edge_connect = None;
        self.edge_failed = None;
    }

    /// Ends a connect whose pane no longer shows, however it was left, as
    /// each frame is drawn, and forgets which parts were folded.
    pub(crate) fn sync_phone(&mut self) {
        if !self.phone_open() {
            self.leave_edge();
            // An account that was signed in to in this run is one the
            // person has.
            self.phone = PhoneSteps {
                account: match self.account {
                    Some(_) => Account::Had,
                    None => Account::default(),
                },
                ..PhoneSteps::default()
            };
        }
    }

    /// The pane: its parts in order under a head with "Not now", or "Done"
    /// once a phone is paired.
    pub(crate) fn talk_phone(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paired = model.phone_paired().is_some();
        let connecting = self.edge_connect.as_ref();
        let code = connecting.is_some_and(|c| c.code.is_some());
        let (summary, keys): (_, &[(&str, &str)]) = match (model.edge_connected(), connecting) {
            (true, _) if paired => ("connected", &[("⏎", "done")]),
            (true, _) => ("connected", &[("esc", "not now")]),
            (_, Some(_)) if code => (
                "waiting for your approval",
                &[("⏎", "open my.yardr.dev"), ("esc", "stop")],
            ),
            (_, Some(_)) => ("connecting", &[("esc", "stop")]),
            (_, None) if self.account_first() => (
                "not connected",
                &[("⏎", "make a free account"), ("esc", "not now")],
            ),
            (_, None) if self.edge_failed.is_some() => {
                ("not connected", &[("⏎", "try again"), ("esc", "not now")])
            }
            (_, None) => ("not connected", &[("⏎", "connect"), ("esc", "not now")]),
        };
        let mut keys = keys.to_vec();
        if let Some(have) = self.phone_to_have() {
            keys.push(("h", have));
        }
        if model.pairing_form() {
            keys.push(("i", "phone's name"));
        }
        if self.phone_login_offered() {
            keys.push(("s", "start at login"));
        }
        let leave = match paired {
            true => card_kit_button("phone done".into(), true)
                .primary()
                .label("Done"),
            false => card_kit_button("phone later".into(), true)
                .outline()
                .label("Not now"),
        };
        let head = div()
            .p_3()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .debug_selector(|| "phone head".into())
                            .child(PHONE_TITLE),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(palette.faint)
                            .debug_selector(|| "phone summary".into())
                            .child(summary),
                    ),
            )
            .child(
                leave
                    .small()
                    .on_click(cx.listener(|this, _, window, cx| this.leave_phone(window, cx))),
            );
        let body = div()
            .id("phone")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .p_4()
            .flex()
            .flex_col()
            .gap_5()
            .text_size(rems(TYPE_BODY))
            .child(self.account_part(model, palette, cx))
            .child(self.connect_part(model, palette, cx))
            .child(self.app_part(model, palette, cx))
            .child(self.pairing_part(model, palette, cx))
            .children(self.login_part(palette, cx));
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(self.reconnect_strip(palette))
            .child(head)
            .child(body)
            .child(key_bar_wrapped_of("phone", &keys, palette))
    }

    /// The free account: the page it is made on, and "I have one".
    fn account_part(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        if model.edge_connected() || self.phone.account == Account::Had {
            return finished("account", "You have an account".to_string(), palette);
        }
        let make = card_kit_button("phone account".into(), true).label("Make a free account");
        let make = match self.account_first() {
            true => make.primary(),
            false => make.outline(),
        };
        part("account", "An account at my.yardr.dev").child(
            buttons()
                .child(make.on_click(cx.listener(|this, _, _, cx| this.make_account(cx))))
                .child(
                    card_kit_button("phone account have".into(), true)
                        .outline()
                        .label(HAVE_ACCOUNT)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.phone.account = Account::Had;
                            cx.notify();
                        })),
                ),
        )
    }

    /// Connecting the yard: what it does with Connect, then the code and
    /// the keys while the approval is waited for, or why it failed.
    fn connect_part(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        if let (true, Some(Ok(line))) = (model.edge_connected(), model.edge_line()) {
            return finished("edge", line, palette);
        }
        let quiet = |what: &'static str, words: String| {
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .debug_selector(move || format!("edge {what}"))
                .child(words)
        };
        let button = |what: &'static str, label: &'static str| {
            card_kit_button(format!("edge {what}"), true).label(label)
        };
        let part = part("edge", "Connect this yard");
        let stop = button("stop", "Stop")
            .outline()
            .on_click(cx.listener(|this, _, _, cx| {
                this.leave_edge();
                cx.notify();
            }));
        let Some(connecting) = self.edge_connect.as_ref() else {
            let (what, label) = match &self.edge_failed {
                None => ("connect", "Connect"),
                Some(_) => ("again", "Try again"),
            };
            let start = match self.account_first() {
                true => button(what, label).outline(),
                false => button(what, label).primary(),
            };
            return part
                .child(div().debug_selector(|| "edge does".into()).child(EDGE_DOES))
                .children(self.edge_failed.clone().map(|why| {
                    div()
                        .text_color(palette.warn)
                        .debug_selector(|| "edge failed".into())
                        .child(why)
                }))
                .child(
                    buttons()
                        .child(start.on_click(cx.listener(|this, _, _, cx| this.connect_edge(cx)))),
                );
        };
        let Some(code) = connecting.code.as_ref() else {
            return part
                .child(waiting("edge asking", "Asking my.yardr.dev…", palette))
                .child(buttons().child(stop));
        };
        let key = |what: &'static str, key: &str| {
            self.mono_words(
                format!("edge {what}"),
                select::key(("edge", what, key)),
                format!("ed25519:{key}"),
                TYPE_CODE,
                cx,
            )
        };
        let copied = code.code.clone();
        let left = model::pairing_left(&code.expires, &chrono::Utc::now());
        let enter = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(quiet(
                "code head",
                "Sign in at my.yardr.dev, or sign up, and enter this code:".into(),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(self.mono_words(
                        "edge code".to_string(),
                        select::key(("edge", "code", code.code.as_str())),
                        code.code.clone(),
                        TYPE_QUESTION,
                        cx,
                    ))
                    .child(
                        kit_link("edge copy".to_string(), "Copy").on_click(cx.listener(
                            move |_, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    copied.clone(),
                                ))
                            },
                        )),
                    ),
            )
            .when(!left.is_empty(), |el| el.child(quiet("left", left)));
        let acts = buttons()
            .child(
                button("open", "Open my.yardr.dev")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.open_edge_page(cx))),
            )
            .child(stop);
        let theirs = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .child(quiet(
                        "key head",
                        "The edge's key; compare it with\u{a0}".into(),
                    ))
                    .child(
                        kit_link("edge key page".to_string(), "yardr.dev/edge").on_click(
                            cx.listener(|this, _, _, cx| (this.means.open)(EDGE_KEY_PAGE, cx)),
                        ),
                    ),
            )
            .child(key("key", &code.edge_key));
        let ours = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(quiet(
                "yard key head",
                format!(
                    "This yard's key; the page shows it, and the name {}",
                    model::plain(&code.name)
                ),
            ))
            .child(key("yard key", &code.yard_key));
        part.child(enter).child(acts).child(theirs).child(ours)
    }

    /// The phone's app: each store's page as a QR and a link. While a
    /// pairing is open the QRs fold away, so that the one code that stands
    /// to scan is the pairing's.
    fn app_part(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        if self.phone.app || model.phone_paired().is_some() {
            return finished("app", "Your phone has footplate".to_string(), palette);
        }
        let link = |name: &'static str, page: &'static str, cx: &mut Context<Self>| {
            kit_link(format!("phone app {name}"), name)
                .on_click(cx.listener(move |this, _, _, cx| (this.means.open)(page, cx)))
        };
        let part = part("app", "footplate on your phone");
        if model.pairing().is_some() {
            let links = STORES.iter().map(|(name, page, _)| link(name, page, cx));
            return part.child(buttons().children(links.collect::<Vec<_>>()));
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
                        img(image)
                            .size(px(STORE_QR))
                            .debug_selector(move || format!("phone app qr {name}"))
                    }))
                    .child(link(name, page, cx))
            })
            .collect();
        part.child(div().flex().flex_wrap().gap_5().children(stores))
            .child(
                buttons().child(
                    card_kit_button("phone app have".into(), true)
                        .outline()
                        .label(HAVE_APP)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.phone.app = true;
                            cx.notify();
                        })),
                ),
            )
    }

    /// The pairing, as Pair a phone has it. Until the yard is connected its
    /// code is none a phone could scan, so none is offered; one that is open
    /// already is shown.
    fn pairing_part(&self, model: &Model, palette: Palette, cx: &mut Context<Self>) -> Div {
        if let Some(device) = model.phone_paired() {
            let words = format!("{} is paired", model::plain(device));
            return finished("pairing", words, palette);
        }
        let body: AnyElement = match model.pairing() {
            None if !model.edge_connected() => div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .debug_selector(|| "phone pairing waits".into())
                .child("The code to scan comes once the yard is connected")
                .into_any_element(),
            _ => self.pairing_body(model, palette, cx),
        };
        part("pairing", "Pair your phone").child(body)
    }

    /// The offer to start the yard with the computer, where it does not
    /// already and this system can.
    fn login_part(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        const STARTS: &str = "Start the yard when this computer starts";
        let status = self.switch_status.as_ref()?;
        if status.starts_at_login() {
            return self.phone.login.then(|| {
                let words = "The yard starts when this computer starts".to_string();
                finished("login", words, palette)
            });
        }
        let busy = self.switch_busy == Some(SwitchBusy::Login);
        self.phone_login_offered().then(|| {
            part("login", "Start at login").child(
                buttons().child(
                    card_kit_button("phone login".into(), !busy)
                        .outline()
                        .label(STARTS)
                        .on_click(cx.listener(|this, _, _, cx| this.phone_login(cx))),
                ),
            )
        })
    }
}

/// A part of the pane that is still to do, under its name.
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
        .child(outcome_glyph(Outcome::Approved, ROW_MARK, palette.ok))
        .child(div().min_w_0().child(words))
}

/// A part's row of controls.
fn buttons() -> Div {
    div().flex().flex_wrap().items_center().gap_2()
}
