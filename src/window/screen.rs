//! One session's screen over the window: what the session's pane
//! shows, drawn like the terminal — monospace, dark, the styling as
//! printed — from the `SessionScreen` answer, parsed by [`crate::ansi`].

use std::time::Duration;

use gpui::{
    App, Context, DefiniteLength, FocusHandle, FontStyle, FontWeight, Rgba, SharedString,
    StyledText, Task, TextRun, TextStyle, UnderlineStyle, Window, div, phi, prelude::*, px, rems,
    rgb, rgba,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};

use super::Footplate;
use super::metrics::{IMAGE_MARGIN, PANE_HEAD};
use super::motion;
use super::ui::{Level, button_plain, button_symbol, floating, in_row, tip_of, tipped};
use crate::ansi::{self, Color, Span};
use crate::api;
use crate::model;
use crate::select;
use crate::theme::{Look, Palette, TYPE_BODY, TYPE_TITLE};

/// How long an answered screen stands before it is read again. It counts
/// from the answer and not from the request, so a slow link is never asked
/// twice at once.
pub(crate) const READ_AGAIN: Duration = Duration::from_secs(2);

/// The screen open over the window: the session it reads, what the read
/// has of it, and the focus to give back when it shuts.
pub(crate) struct ScreenOpen {
    pub(crate) session: String,
    pub(crate) shown: Shown,
    pub(crate) back: Option<FocusHandle>,
    pub(super) request: u64,
    /// The text `shown` was parsed from, as the yard answered it: the same
    /// again changes nothing.
    text: String,
    /// Why the screen shown is not the session's now, where the last read
    /// it made by itself failed.
    pub(super) not_updating: Option<String>,
    /// The wait until the next read, which ends with this. None while a
    /// read is out, and none where the reading stopped. A wait that ended
    /// with the window out of view stays here until it is in view again.
    next: Option<Task<()>>,
}

impl ScreenOpen {
    /// The session's screen, not read yet.
    pub(super) fn new(session: String, back: Option<FocusHandle>) -> ScreenOpen {
        ScreenOpen {
            session,
            shown: Shown::Asked,
            back,
            request: 0,
            text: String::new(),
            not_updating: None,
            next: None,
        }
    }

    /// Whether this answer is still the newest read of this open screen.
    fn takes(&self, session: &str, request: u64) -> bool {
        self.session == session && self.request == request
    }
}

/// What the open screen has: the read is underway, the parsed screen, that
/// the yard reads it on its machine alone, or why there is none.
pub(crate) enum Shown {
    /// The yard is asked for it.
    Asked,
    Here(ansi::Screen),
    /// The yard refused a screen as a request come down the link from its
    /// edge, as one from before it served the screen there does: it is read
    /// on the yard's machine, and the yard is asked no more. Nothing is
    /// wrong, so nothing is red.
    OnTheYard,
    /// Why there is none to show, in a line.
    Not(String),
}

/// What the entries' hover says: what opening the screen shows.
pub(crate) const SCREEN_TIP: &str = "What the session shows.";

/// A monospaced character's width, in ems: Menlo, the widest face
/// [`select::mono`] names, measures about 0.602.
pub(super) const CHAR_ADVANCE: f32 = 0.602;
/// The line a row of the screen stands on, as a share of its text's size:
/// gpui's own, which every text of the window stood on until the root took
/// [`select::LEADING`]. The screen is the terminal's and keeps its pitch (its
/// 14 px text on 23 at the usual rem, 22.5 on a screen of two pixels to the
/// point), whatever the window's other text does.
const SCREEN_LEADING: DefiniteLength = phi();
/// How narrow the card never is, in rems: an empty screen still stands
/// with its head and its refresh.
const CARD_MIN: f32 = 20.;

/// The control that opens `session`'s screen from a line of words: a plain
/// button at a row's height. A click opens the screen instead of what the
/// control stands on.
pub(crate) fn screen_control(
    session: String,
    id: String,
    _: Palette,
    cx: &mut Context<Footplate>,
) -> Button {
    let tip = tip_of("Show Screen", None).help(SCREEN_TIP);
    // The kit's button takes no focus: the window holds the keys once the
    // screen shows, and the focus goes back where the click found it when it
    // shuts.
    tipped(in_row(button_plain(id.clone(), "Screen")), &id, tip).on_click(cx.listener(
        move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_screen(session.clone(), window, cx);
        },
    ))
}

/// The control that opens `session`'s screen from the conversation
/// header: a small outline button, the terminal's mark and "Screen", as the
/// Context button beside it is drawn. The kit's button takes no focus, so
/// the window holds the keys once the screen shows, and the focus goes back
/// where the click found it when it shuts.
pub(crate) fn screen_icon(session: String, id: String, cx: &mut Context<Footplate>) -> Button {
    super::ui::button_symbol(
        id,
        IconName::SquareTerminal,
        super::commands::tip(super::commands::Id::ShowScreen).help(SCREEN_TIP),
    )
    .on_click(cx.listener(move |this, _, window, cx| {
        cx.stop_propagation();
        this.open_screen(session.clone(), window, cx);
    }))
}

/// A button on the screen's card, which is dark whatever the window's look:
/// the kit draws its own in the window's.
fn dark_button(button: Button, dark: Palette, cx: &App) -> Button {
    button.custom(
        ButtonCustomVariant::new(cx)
            .foreground(dark.text.into())
            .hover(dark.hover.into())
            .active(dark.pressed.into()),
    )
}

/// The triple draws as an Rgba.
fn tint(color: Color) -> Rgba {
    let (r, g, b) = color.rgb();
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

/// The colour dimmed: halfway to the ground it stands on.
fn dimmed(color: Rgba, ground: Rgba) -> Rgba {
    Rgba {
        r: (color.r + ground.r) / 2.,
        g: (color.g + ground.g) / 2.,
        b: (color.b + ground.b) / 2.,
        a: color.a,
    }
}

/// The colours `span` draws in: its foreground and ground, inverse
/// with the card's ground for the missing one, and dim halfway there.
/// The text's own colour is the dark palette's, on the card's ground.
fn tints(span: &Span, dark: &Palette) -> (Rgba, Option<Rgba>) {
    let mut fg = span.style.fg.map(tint).unwrap_or(dark.text);
    let mut bg = span.style.bg.map(tint);
    if span.style.inverse {
        (fg, bg) = (bg.unwrap_or(dark.ground), Some(fg));
    }
    if span.style.dim {
        fg = dimmed(fg, bg.unwrap_or(dark.ground));
    }
    (fg, bg)
}

/// The run `span` is drawn in, in the mono `face`: its weight, slant,
/// underline in its own colour, and the foreground [`tints`] resolves.
/// One span draws in one run, in an element of its own: gpui walks
/// glyphs in the order the shaper returns them, and CoreText returns
/// cascade-fallback glyphs (the panes' ornaments) out of string order,
/// so a run that shares its element with another styling can draw in
/// the wrong one. The span's ground rides on its div below, for the
/// same reason: a run's background starts at its first-visited glyph,
/// which is past a leading ornament.
fn run(span: &Span, face: &TextStyle, dark: &Palette, mono: Option<&SharedString>) -> TextRun {
    let (fg, _) = tints(span, dark);
    let mut run = face.to_run(span.text.len());
    if let Some(mono) = mono {
        run.font.family = mono.clone();
    }
    if span.style.bold {
        run.font.weight = FontWeight::BOLD;
    }
    if span.style.italic {
        run.font.style = FontStyle::Italic;
    }
    run.color = fg.into();
    if span.style.underline {
        run.underline = Some(UnderlineStyle {
            thickness: px(1.),
            color: Some(fg.into()),
            wavy: false,
        });
    }
    run
}

/// Whether a failed read may be answered the next time. A `Refused` or
/// `NotLetIn` ends the watch; every other error is tried again.
fn passes(err: &api::Error) -> bool {
    !matches!(err, api::Error::Refused { .. } | api::Error::NotLetIn)
}

impl Footplate {
    /// Opens the session's screen over the window: the read goes out,
    /// and the screen shows when it answers. Over one already shown the
    /// second shows instead, and the focus still goes back where the
    /// first found it. While one shows, the window holds the keys:
    /// nothing typed goes to a line that is not in view.
    pub(crate) fn open_screen(
        &mut self,
        session: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back = self
            .screen_open
            .take()
            .and_then(|open| open.back)
            .or_else(|| window.focused(cx));
        self.screen_open = Some(ScreenOpen::new(session, back));
        // A pane is read from its left edge, where its lines begin, and
        // from its bottom, which the answer stands it at: the handle
        // outlives the card, and how far the last one was read sideways
        // is not for this one. A refresh leaves the reader where they are.
        self.screen_scroll.set_offset(gpui::Point::default());
        window.focus(&self.focus, cx);
        self.read_screen(cx);
        cx.notify();
    }

    /// Reads the open screen as the person asks for it: the open, and the
    /// refresh, which also starts the reading again where it stopped. What
    /// was shown goes, and the answer stands at the pane's bottom. A yard
    /// that refused a screen as a request come down the link from its edge
    /// is not asked again: the card says where the screen is read.
    pub(crate) fn read_screen(&mut self, cx: &mut Context<Self>) {
        let on_the_yard = self.model.as_ref().is_some_and(|m| m.screen_on_the_yard());
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        open.not_updating = None;
        if on_the_yard {
            open.shown = Shown::OnTheYard;
            cx.notify();
            return;
        }
        open.shown = Shown::Asked;
        self.ask_screen(cx);
    }

    /// The window is in view again: a screen whose next read was waited for
    /// is read at once. One whose read is out has its answer coming, and one
    /// that stopped waits for the refresh.
    pub(crate) fn screen_in_view(&mut self, cx: &mut Context<Self>) {
        if self
            .screen_open
            .as_ref()
            .is_some_and(|open| open.next.is_some())
        {
            self.ask_screen(cx);
        }
    }

    /// Asks the yard for the open screen, and keeps what is shown until it
    /// answers. An answer for a read that no longer stands current is
    /// dropped: a shut screen stays shut, and a refresh keeps its own.
    fn ask_screen(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        self.screen_read = self.screen_read.wrapping_add(1);
        let request = self.screen_read;
        open.request = request;
        open.next = None;
        let session = open.session.clone();
        self.ask(
            cx,
            {
                let session = session.clone();
                move |client, _| client.session_screen(&session)
            },
            move |this, answer, cx| this.screen_answered(&session, request, answer, cx),
        );
    }

    /// Takes the answer to a read of the open screen, and waits for the next
    /// read where there is to be one.
    fn screen_answered(
        &mut self,
        session: &str,
        request: u64,
        answer: api::Result<api::SessionScreen>,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self
            .screen_open
            .as_mut()
            .filter(|open| open.takes(session, request))
        else {
            return;
        };
        // Lines still shown when an answer comes are those of a read the
        // window made by itself: one the person asks for clears them first.
        let by_itself = matches!(open.shown, Shown::Here(_));
        match answer {
            Ok(screen) => {
                if open.not_updating.take().is_some() {
                    cx.notify();
                }
                if !by_itself || screen.screen != open.text {
                    // The pane's now is at its bottom, where the agent's
                    // input line is: the open and the refresh stand there,
                    // and a reader who is there stays there. One who
                    // scrolled up is left where they are. How far the bottom
                    // is, only the layout knows: gpui's flag is taken in the
                    // prepaint of the frame that first draws these lines,
                    // from its own measure.
                    let scroll = &self.screen_scroll;
                    if !by_itself || scroll.offset().y <= px(1.) - scroll.max_offset().y {
                        scroll.scroll_to_bottom();
                    }
                    open.shown = Shown::Here(ansi::parse(&screen.screen));
                    open.text = screen.screen;
                    cx.notify();
                }
            }
            // A yard from before it served the screen down the link from its
            // edge, however the client came by it: no Screen is offered from
            // here, and the refusal's advice is not shown, since the device
            // did nothing wrong.
            Err(err) if model::screen_over_the_link(&err) => {
                if let Some(model) = self.model.as_mut() {
                    model.screen_refused_down_the_link();
                }
                open.not_updating = None;
                open.shown = Shown::OnTheYard;
                cx.notify();
                return;
            }
            Err(err) if by_itself => {
                open.not_updating = Some(err.to_string());
                cx.notify();
                if !passes(&err) {
                    return;
                }
            }
            Err(err) => {
                open.shown = Shown::Not(format!("The screen could not be read: {err}"));
                cx.notify();
                return;
            }
        }
        open.next = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(READ_AGAIN).await;
            this.update(cx, |this, cx| {
                if !this.pages.window_hidden {
                    this.ask_screen(cx);
                }
            })
            .ok();
        }));
    }

    /// Shuts the screen shown over the window, and the focus goes back
    /// where it was before it opened. Shutting none shuts nothing: the
    /// × stands on the backdrop, and its click shuts through both.
    pub(crate) fn shut_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.screen_open.take() {
            match open.back {
                Some(back) => window.focus(&back, cx),
                None => window.focus(&self.focus.clone(), cx),
            }
        }
        cx.notify();
    }

    /// The screen open over the window: the dark backdrop, the card with
    /// the session's name, Refresh and Close, and the screen's lines
    /// as the terminal draws them — monospace, dark, no wrapping. A
    /// click outside the card or on Close shuts it, as Esc does; a
    /// click on the card shuts nothing.
    pub(crate) fn screen_layer(
        &self,
        open: &ScreenOpen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // The dark palette explicitly, whatever the window's look: the
        // screen looks like the terminal, dark always.
        let dark = Palette::of(Look::Dark, window.appearance());
        let rem = window.rem_size();
        let mut face = window.text_style();
        let mono = select::mono(cx);
        if let Some(mono) = mono.as_ref() {
            face.font_family = mono.clone();
        }
        face.color = dark.text.into();
        // The card fits the longest line, with its padding: the
        // pane's width, as the call omits it and the parse measures it. A
        // screen not there yet sizes to its line; a narrow one never
        // stands under the minimum, and none outgrows the window.
        let margin = f32::from(rem) * IMAGE_MARGIN;
        let avail = window.viewport_size();
        let card_w = match &open.shown {
            Shown::Here(screen) => {
                // The text is drawn at the root's size. `face` is the
                // view's own style, which still has gpui's 1 rem here: the
                // root sets its size when its element lays out, after this.
                let em = f32::from(rem) * select::ROOT_TEXT_REM;
                // What the card's sides (`px_4`, a rem each) leave of
                // its width is the body a row stands in, and the layout takes
                // a row's width up to whole pixels. With it counted, a row of
                // the estimated width fits its body to the pixel. Its edge is
                // a shadow and takes none.
                let chrome = f32::from(rem) * 2.;
                let w = chrome + (CHAR_ADVANCE * em * screen.width as f32).ceil();
                w.clamp(
                    f32::from(rem) * CARD_MIN,
                    f32::from(avail.width) - 2. * margin,
                )
            }
            Shown::Asked | Shown::OnTheYard | Shown::Not(_) => f32::from(rem) * CARD_MIN,
        };
        let body = match &open.shown {
            Shown::Asked => div()
                .text_color(dark.faint)
                .child("Reading the screen.")
                .into_any_element(),
            Shown::OnTheYard => div()
                .debug_selector(|| "screen on the yard".to_string())
                .text_color(dark.faint)
                .child(model::SCREEN_ON_THE_YARD)
                .into_any_element(),
            Shown::Not(why) => {
                let why = why.clone();
                // gpui lays a text out unbroken when asked for its min or
                // max content, so as a flex item the line would be its own
                // minimum width and run out of the card: free of it, the
                // item takes the card's width and the line wraps there.
                // Where the card is shorter than the wrapped line (a short
                // window), the line scrolls, as the terminal's screen does.
                div()
                    .id("screen refusal")
                    .debug_selector(|| "screen refusal".to_string())
                    .min_w_0()
                    .overflow_y_scroll()
                    .text_color(dark.warn)
                    .child(
                        div()
                            .debug_selector(|| "screen refusal text".to_string())
                            .child(why),
                    )
                    .into_any_element()
            }
            Shown::Here(screen) => {
                // The lines do not shrink, as the cells in their rows do
                // not: they stand as wide as their longest row, whatever
                // the card is (see the scroll below).
                let mut lines = div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .line_height(SCREEN_LEADING);
                for line in &screen.lines {
                    let mut row = div().flex().flex_row();
                    if line.is_empty() {
                        // An empty line stands as a space: an empty text
                        // draws no height, and the terminal's blank lines
                        // stand.
                        row = row.child(StyledText::new(" ").with_runs(vec![face.to_run(1)]));
                    }
                    for span in line {
                        let (_, bg) = tints(span, &dark);
                        let mut cell = div().flex_none();
                        if let Some(bg) = bg {
                            cell = cell.bg(bg);
                        }
                        row = row.child(cell.child(
                            StyledText::new(span.text.clone()).with_runs(vec![run(
                                span,
                                &face,
                                &dark,
                                mono.as_ref(),
                            )]),
                        ));
                    }
                    lines = lines.child(row);
                }
                // gpui takes how far a scroll goes from the bounds of its
                // direct children. A block child would be as wide as the
                // card, and the cells that run out of it would not count:
                // the height would scroll, the width never. A flex item
                // that does not shrink is as wide as its content, which the
                // layout measures as the text is drawn, so a wide pane
                // scrolls to its last character and not past it, and a
                // narrow one has nowhere to go. The card's width is no
                // measure to scroll by: it is an estimate, 0.6 em a char,
                // which the mono faces differ from (Ubuntu Mono is 0.5,
                // Menlo 0.602), and a scroll by it would end in blank room
                // or short of the line. Items at the start keep the lines
                // their own height, for the scroll down.
                div()
                    .id("screen scroll")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .overflow_scroll()
                    .track_scroll(&self.screen_scroll)
                    .child(lines)
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .into_any_element()
            }
        };
        let session = open.session.clone();
        let card = floating(
            div()
                .id(SharedString::from(format!("screen card {session}")))
                .debug_selector({
                    let session = session.clone();
                    move || format!("screen card {session}")
                }),
            Level::Sheet,
            dark,
        );
        let layer = div()
            .id("screen overlay")
            .debug_selector(|| "screen overlay".to_string())
            .block_mouse_except_scroll()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .right(px(0.))
            .bottom(px(0.))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, window, cx| this.shut_screen(window, cx)))
            .child(motion::enter(
                card.w(px(card_w))
                    .max_h(px(f32::from(avail.height) - 2. * margin))
                    // The terminal's own ground, not a sheet's.
                    .bg(dark.ground)
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex_none()
                            .min_h(px(PANE_HEAD))
                            .pl_4()
                            .pr_2()
                            .flex()
                            .items_center()
                            .gap_1()
                            .border_b_1()
                            .border_color(dark.line)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(rems(TYPE_TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(dark.text)
                                    .debug_selector({
                                        let session = session.clone();
                                        move || format!("screen head {session}")
                                    })
                                    .child(session.clone()),
                            )
                            .children(open.not_updating.clone().map(|why| {
                                div()
                                    .id("screen not updating")
                                    .debug_selector(|| "screen not updating".to_string())
                                    .flex_none()
                                    .mx_2()
                                    .text_size(rems(TYPE_BODY))
                                    .text_color(dark.faint)
                                    // The yard's words may be many: they wrap.
                                    .tooltip(move |window, cx| {
                                        let why = why.clone();
                                        select::Tooltip::element(move |_, _| {
                                            div().max_w(rems(CARD_MIN)).child(why.clone())
                                        })
                                        .build(window, cx)
                                    })
                                    .child("Not updating")
                            }))
                            .child(
                                dark_button(
                                    button_symbol(
                                        "screen refresh",
                                        IconName::RefreshCw,
                                        tip_of("Refresh", None),
                                    ),
                                    dark,
                                    cx,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.read_screen(cx))),
                            )
                            .child(
                                dark_button(
                                    button_symbol(
                                        "screen close",
                                        IconName::Close,
                                        tip_of("Close", Some("Esc".into())),
                                    ),
                                    dark,
                                    cx,
                                )
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.shut_screen(window, cx)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .flex()
                            .px_4()
                            .py_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .debug_selector({
                                        let session = session.clone();
                                        move || format!("screen body {session}")
                                    })
                                    .child(body),
                            ),
                    ),
                "screen card enters",
                motion::Kind::Drop,
                motion::Side::Below,
                cx,
            ));
        motion::darken(layer, "screen scrim", rgba(0x000000cc), cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_read_of_the_open_session_is_taken() {
        let mut open = ScreenOpen::new("assembly".into(), None);
        open.request = 2;

        assert!(!open.takes("assembly", 1));
        assert!(!open.takes("yardmaster", 2));
        assert!(open.takes("assembly", 2));
    }
    #[test]
    fn a_read_is_tried_again_after_other_errors_and_not_after_a_refusal() {
        let refused = |code: &str| api::Error::Refused {
            code: code.into(),
            message: "no".into(),
        };
        assert!(!passes(&refused("error")));
        assert!(!passes(&refused("not-found")));
        assert!(!passes(&api::Error::NotLetIn));
        for code in ["away", "no_answer", "busy"] {
            assert!(!passes(&refused(code)), "{code}");
        }
        assert!(passes(&api::Error::Gateway));
        assert!(passes(&api::Error::NotSignedIn));
        assert!(passes(&api::Error::NoDevice));
        assert!(passes(&api::Error::Protocol("bad answer".into())));
        assert!(passes(&api::Error::Slow {
            idempotent: true,
            sent: true
        }));
        assert!(passes(&api::Error::Down(std::io::Error::other("gone"))));
    }
}
