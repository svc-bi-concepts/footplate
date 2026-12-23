//! Connecting this machine's yard to its edge, so that a paired phone
//! reaches it from any network: the row under Pair a phone, its pane, and
//! the `yardr edge connect` that waits for the approval while the pane
//! shows. It is the terminal's command in the window: footplate starts it,
//! shows the keys and the code it prints, and opens the page the person
//! approves the yard on. Nothing here talks to the edge.

use gpui::{Context, FontWeight, div, prelude::*, rems};
use gpui_kit::component::button::ButtonVariants as _;

use super::Footplate;
use super::agents::key_bar_of;
use super::ask::card_kit_button;
use super::state::EdgeConnecting;
use super::ui::kit_link;
use crate::model::{self, Model, Selected};
use crate::select;
use crate::setup::{self, EdgeConnect, EdgeSaid};
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_META, TYPE_QUESTION};

/// What the row and its pane are called.
pub(crate) const EDGE_TITLE: &str = "Reach this yard from anywhere";
/// What the row says under its name.
const EDGE_SUB: &str = "Connect it to my.yardr.dev, so a paired phone gets in from any network";
/// What connecting does, said before it is done.
const EDGE_DOES: &str =
    "my.yardr.dev takes this yard's webhooks, and lets the phones you pair reach it.";
/// Where yardr's makers publish the edge's key, to compare the one shown
/// with: a machine between the yard and the edge cannot change both.
const EDGE_KEY_PAGE: &str = "https://yardr.dev/edge";
/// How often the pane is drawn again while a code stands, for its minutes.
const EDGE_TICK: std::time::Duration = std::time::Duration::from_secs(20);

impl Footplate {
    /// The row under Pair a phone that connects the yard to its edge, where
    /// it is not connected.
    pub(crate) fn edge_row(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.yard_row(
            "edge",
            EDGE_TITLE,
            EDGE_SUB.to_string(),
            Selected::Edge,
            model,
            palette,
            cx,
        )
    }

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
    /// whose page opens at once, or how it ended. Connected, the row is
    /// gone and Pair a phone opens, whose pairing is read again: one that
    /// was open without a QR has its address now.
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
                self.change(cx, |m| {
                    let mut effects = m.select(Selected::Pairing);
                    effects.extend(m.edge_read(edge));
                    effects
                });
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

    /// Enter on the pane: what its filled button does.
    pub(crate) fn edge_enter(&mut self, cx: &mut Context<Self>) {
        match self.edge_connect {
            Some(_) => self.open_edge_page(cx),
            None => self.connect_edge(cx),
        }
    }

    /// Whether the open row is the edge's.
    pub(crate) fn edge_open(&self) -> bool {
        let selected = self.model.as_ref().and_then(|m| m.selected());
        selected == Some(&Selected::Edge)
    }

    /// Nothing of a connect is held any more: a yardr that waits for the
    /// approval ends, having written nothing.
    pub(crate) fn leave_edge(&mut self) {
        self.edge_connect = None;
        self.edge_failed = None;
    }

    /// Ends a connect whose pane is no longer the open row, however it was
    /// left, as each frame is drawn.
    pub(crate) fn sync_edge(&mut self) {
        if !self.edge_open() {
            self.leave_edge();
        }
    }

    /// The pane: what connecting does with Connect, then the code and the
    /// keys while the approval is waited for, or why it failed.
    pub(crate) fn talk_edge(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
        let body = div()
            .id("edge")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.decision)
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(rems(TYPE_BODY));
        let does = || div().debug_selector(|| "edge does".into()).child(EDGE_DOES);
        let connecting = self.edge_connect.as_ref();
        let (summary, keys, body): (_, &[(&str, &str)], _) =
            match (connecting, connecting.and_then(|c| c.code.as_ref())) {
                (None, _) => {
                    let start = |what, label| {
                        div().flex().child(
                            button(what, label)
                                .primary()
                                .on_click(cx.listener(|this, _, _, cx| this.connect_edge(cx))),
                        )
                    };
                    match &self.edge_failed {
                        None => (
                            "not connected",
                            &[("⏎", "connect")],
                            body.child(does()).child(start("connect", "Connect")),
                        ),
                        Some(why) => (
                            "not connected",
                            &[("⏎", "try again")],
                            body.child(does())
                                .child(
                                    div()
                                        .text_color(palette.warn)
                                        .debug_selector(|| "edge failed".into())
                                        .child(why.clone()),
                                )
                                .child(start("again", "Try again")),
                        ),
                    }
                }
                (Some(_), None) => (
                    "connecting",
                    &[("esc", "stop")],
                    body.child(quiet("asking", "Asking my.yardr.dev…".to_string()))
                        .child(
                            div()
                                .flex()
                                .child(button("stop", "Stop").outline().on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.leave_edge();
                                        cx.notify();
                                    },
                                ))),
                        ),
                ),
                (Some(_), Some(code)) => {
                    let key =
                        |this: &Self, what: &'static str, key: &str, cx: &mut Context<Self>| {
                            this.mono_words(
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
                                .child(kit_link("edge copy".to_string(), "Copy").on_click(
                                    cx.listener(move |_, _, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            copied.clone(),
                                        ))
                                    }),
                                )),
                        )
                        .when(!left.is_empty(), |el| el.child(quiet("left", left)));
                    let acts = div()
                        .flex()
                        .gap_2()
                        .child(
                            button("open", "Open my.yardr.dev")
                                .primary()
                                .on_click(cx.listener(|this, _, _, cx| this.open_edge_page(cx))),
                        )
                        .child(button("stop", "Stop").outline().on_click(cx.listener(
                            |this, _, _, cx| {
                                this.leave_edge();
                                cx.notify();
                            },
                        )));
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
                                    kit_link("edge key page".to_string(), "yardr.dev/edge")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            (this.means.open)(EDGE_KEY_PAGE, cx)
                                        })),
                                ),
                        )
                        .child(key(self, "key", &code.edge_key, cx));
                    let ours = div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(quiet(
                            "yard key head",
                            format!(
                                "This yard's key; the page shows its start, and the name {}",
                                model::plain(&code.name)
                            ),
                        ))
                        .child(key(self, "yard key", &code.yard_key, cx));
                    (
                        "waiting for your approval",
                        &[("⏎", "open my.yardr.dev"), ("esc", "stop")],
                        body.child(enter).child(acts).child(theirs).child(ours),
                    )
                }
            };
        let head = div()
            .p_3()
            .border_b_1()
            .border_color(palette.line)
            .flex()
            .flex_col()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .debug_selector(|| "edge head".into())
                    .child(EDGE_TITLE),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette.faint)
                    .debug_selector(|| "edge summary".into())
                    .child(summary),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(self.reconnect_strip(palette))
            .child(head)
            .child(body)
            .child(key_bar_of("edge", keys, false, palette))
    }
}
