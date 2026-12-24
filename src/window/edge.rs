//! Connecting this machine's yard to its edge, so that a paired phone
//! reaches it from any network: the page of the Yard view under Pair a
//! Phone, and the `yardr edge connect` that waits for the approval while the
//! page shows. It is the terminal's command in the window: footplate starts
//! it, shows the keys and the code it prints, and opens the page the person
//! approves the yard on. Nothing here talks to the edge.

use gpui::{Context, Div, div, prelude::*, rems};
use gpui_kit::component::IconName;

use super::Footplate;
use super::agents::key_bar_of;
use super::chrome::fault_line;
use super::keys::{MAC, row};
use super::metrics::FORM_WIDTH;
use super::state::EdgeConnecting;
use super::ui::{self, kit_link, tip_of};
use super::words::capital;
use super::yard::YardEntry;
use crate::model::{self, Model, Selected};
use crate::select;
use crate::setup::{self, EdgeConnect, EdgeSaid};
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_QUESTION};

/// What the page is called. Its row in the list is shorter
/// ([`YardEntry::title`]).
pub(crate) const EDGE_TITLE: &str = "Reach This Yard From Anywhere";
/// What connecting does, said before it is done.
const EDGE_DOES: &str =
    "my.yardr.dev takes this yard's webhooks, and lets the phones you pair reach it.";
/// Where yardr's makers publish the edge's key, to compare the one shown
/// with: a machine between the yard and the edge cannot change both.
const EDGE_KEY_PAGE: &str = "https://yardr.dev/edge";
/// How often the pane is drawn again while a code stands, for its minutes.
const EDGE_TICK: std::time::Duration = std::time::Duration::from_secs(20);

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
    /// whose page opens at once, or how it ended. Connected, the page is
    /// gone and Pair a Phone stands in its place, whose pairing is read
    /// again: one that was open without a QR has its address now.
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
    /// ended said it. The page goes with a yard that is connected, or not
    /// known not to be: Pair a Phone stands in its place, whose foot says
    /// which.
    pub(crate) fn read_edge(
        &mut self,
        edge: Option<Result<setup::EdgeStatus, String>>,
        cx: &mut Context<Self>,
    ) {
        self.change(cx, |m| {
            m.edge_read(edge);
            Vec::new()
        });
        let offered = self.model.as_ref().is_some_and(Model::edge_offered);
        if self.agents_entry == YardEntry::Edge && !offered {
            self.agents_entry = YardEntry::PairPhone;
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

    /// Enter on the page: what its filled button does, once for a press. A key
    /// that is held would open the approval's page again at each repeat.
    pub(crate) fn edge_enter(&mut self, cx: &mut Context<Self>) {
        self.hold_key(cx);
        match self.edge_connect {
            Some(_) => self.open_edge_page(cx),
            None => self.connect_edge(cx),
        }
    }

    /// Whether the page is the one that shows.
    pub(crate) fn edge_open(&self) -> bool {
        self.people_shown() == Some(Selected::Edge)
    }

    /// How far the connecting is, under the row's name and in the page's head.
    pub(crate) fn edge_summary(&self) -> &'static str {
        match self.edge_connect.as_ref().map(|c| c.code.is_some()) {
            None => "not connected",
            Some(false) => "connecting",
            Some(true) => "waiting for your approval",
        }
    }

    /// Nothing of a connect is held any more: a yardr that waits for the
    /// approval ends, having written nothing.
    pub(crate) fn leave_edge(&mut self) {
        self.edge_connect = None;
        self.edge_failed = None;
    }

    /// Stop, or Esc: the page is as it was before Connect.
    pub(crate) fn stop_edge(&mut self, cx: &mut Context<Self>) {
        self.leave_edge();
        cx.notify();
    }

    /// Ends a connect whose page shows no longer, however it was left, as
    /// each frame is drawn.
    pub(crate) fn sync_edge(&mut self) {
        if !self.edge_open() {
            self.leave_edge();
        }
    }

    /// The page: what connecting does with Connect, then the code and the
    /// keys while the approval is waited for, or why it failed.
    pub(crate) fn talk_edge(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let connecting = self.edge_connect.as_ref();
        let code = connecting.map(|connecting| connecting.code.as_ref());
        let (page, keys) = match code {
            None => (self.edge_start(palette, cx), None),
            Some(None) => (
                ui::setting_note("edge asking", "Asking my.yardr.dev\u{2026}", palette),
                Some(false),
            ),
            Some(Some(code)) => (self.edge_code(code, palette, cx), Some(true)),
        };
        let page = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(page)
            .children((code == Some(None)).then(|| div().flex().child(self.edge_stop(cx))));
        let head = ui::pane_head("edge", EDGE_TITLE, palette).quiet(capital(self.edge_summary()));
        let body = self
            .access_body("edge")
            .child(ui::measure(FORM_WIDTH, false, page));
        let enter = |what| row("enter", what, MAC);
        let stop = || row("escape", "stop", MAC);
        let keys = match keys {
            None if self.edge_failed.is_some() => vec![enter("try again")],
            None => vec![enter("connect")],
            Some(false) => vec![stop()],
            Some(true) => vec![enter("open my.yardr.dev"), stop()],
        };
        let foot = self
            .hints()
            .then(|| self.foot_clear(key_bar_of("edge", &keys, palette)));
        self.access_pane(head, body).children(foot)
    }

    /// Before a connect: what it does, why the last one failed where one
    /// did, and the button that starts it.
    fn edge_start(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let (id, label) = match self.edge_failed {
            None => ("edge connect", "Connect"),
            Some(_) => ("edge again", "Try Again"),
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_4()
            .child(ui::setting_note("edge does", EDGE_DOES, palette))
            .children(
                (self.edge_failed.as_ref())
                    .map(|why| fault_line("edge failed", capital(why), palette)),
            )
            .child(
                ui::button_filled(id, label)
                    .on_click(cx.listener(|this, _, _, cx| this.connect_edge(cx))),
            )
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
}
