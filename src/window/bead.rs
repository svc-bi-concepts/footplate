//! One bead's views: the bead whole, the conversation thread with
//! its mail, and the pictures and attachments of both.

use std::any::Any;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, ClipboardEntry, ClipboardItem,
    Context, Div, Element, ExternalPaths, Focusable, FontWeight, Image, ImageFormat, MouseButton,
    MouseDownEvent, ObjectFit, PathPromptOptions, Pixels, Point, ScrollHandle, SharedString,
    Stateful, Task, WeakEntity, Window, div, ease_out_quint, img, list, prelude::*,
    pulsating_between, px, relative, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::{
    Backspace, Enter, IndentInline, MoveDown, MovePageDown, MovePageUp, MoveUp, OutdentInline,
    RopeExt as _,
};
#[cfg(not(target_os = "macos"))]
use gpui_kit::component::input::{MoveToEnd, MoveToStart};
use gpui_kit::component::{Disableable as _, Selectable as _, Size as KitSize};

use super::Expanded;
use super::agents::{MenuEntry, own_press};
use super::ask::ask_preview_head;
use super::asks::LINE_READ;
use super::chrome::YOUR_NOTES;
use super::commands::{self, Id};
use super::expanded_text_key;
use super::firstrun::Clock;
use super::keys::{self, MAC, spell};
use super::layer::Layer;
use super::metrics::{
    ATTACHMENT, BUILD_COLUMN, CONTROL_H, CONTROL_ROW_H, IMAGE_HEIGHT, IMAGE_MARGIN, IMAGE_WIDTH,
    LETTER_ACTIONS, LETTER_TRAIL, PANE_SIDE, PICTURE_TILE, PICTURE_TILE_PAD, RADIUS_CARD,
    RADIUS_CONTROL, READING_WIDTH, build_column, drawer_fits, letter_beside_fits,
    letter_trail_fits, picture_size,
};
use super::panel::{day_break, reading_column, reading_row};
use super::rail::{AskText, ImageOpen, Picture, PictureMenu, SavedCopy, Unsent, post};
use super::screen::{screen_control, screen_icon};
use super::state::{Piece, Talk};
use super::ui::{
    self, Level, MarkShape, button_bezel, button_plain, button_symbol, code_block, empty_state,
    floating, in_row, kit_link, measure, pane_head, section_label, send_held,
    set_textarea_value_at_end, status_mark, text_measured, textarea as kit_textarea, tip_of,
    tip_words, tipped_row,
};
use super::words::{
    arrives, ask_words, bead_back_name, bead_sub, begun, crew_shape, remark_color, worker_words,
};
use super::{ChoiceDown, ChoiceUp, Footplate, Next, PageDown, PageUp, Previous};
#[cfg(not(target_os = "macos"))]
use super::{JumpNewest, JumpOldest};
use crate::api::{self, Address, BlobRef, Event, Reach};
use crate::draft::{self, Answering, Attachment, Found};
use crate::model::{
    self, ArrivalDetail, AskPreview, CardNote, CrewLine, Dot, Entry, EntryContext, Kind, MailPart,
    MailRows, Model, News, Outcome, Selected, Target, Top,
};
use crate::save;
use crate::select::{self, Tooltip};
use crate::session;
use crate::theme::{
    LINE_QUESTION, Palette, TYPE_BODY, TYPE_META, TYPE_QUESTION, TYPE_READ, TYPE_TITLE, crew_dot,
};
use crate::voice::{self, Ask, Caption, Speaking, Start, State, Update};

/// The two thumbs of another's letter: the word its selector ends in, the
/// yard's emoji, and what its tooltip and its menu say.
const THUMBS: [(&str, &str, &str); 2] = [("up", "👍", "Good"), ("down", "👎", "Not Good")];

/// The room at each side of the conversation in Build's column, in pixels.
const COLUMN_SIDE: f32 = 12.;

/// The room round what the composer holds, in pixels.
const COMPOSER_PAD: f32 = 5.;

/// The height of a line of text, in its size: gpui's own.
const LINE: f32 = 1.618;

/// What a dragged file is over while the composer lights for it: the whole
/// conversation, since the window takes a drop anywhere.
const DROP: &str = "talk drop";

/// The least of a column, in rems, where a voice session's words stand on the
/// line of the composer: in a narrower one they stand over it.
const VOICE_BESIDE: f32 = 24.;

/// The share of the column a bubble of the person's own takes at the most.
const BUBBLE: f32 = 0.75;

/// What a right press on a picture offers.
pub(crate) fn picture_menu_entries(menu: &PictureMenu) -> Vec<MenuEntry> {
    let (hash, name) = (menu.hash.clone(), menu.name.clone());
    vec![MenuEntry {
        selector: "image menu save".to_string(),
        label: "Save Image".to_string(),
        separated: false,
        danger: false,
        disabled: false,
        act: Box::new(move |this, _, cx| this.save_picture(&hash, &name, cx)),
        more: super::agents::MenuMore::default(),
    }]
}

/// Where a letter's acts stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Acts {
    /// In the trailing gutter of another's letter.
    Trail,
    /// At the leading side of the person's own bubble.
    Beside,
    /// In a row under the letter, where the column is too narrow for either.
    Under,
}

/// A picture in a letter, a note or a card: its own size, a pixel of it to a
/// pixel of the screen, or what `frame` holds of it, with its corners round
/// and a hairline that ends a pale one. Until it is drawn it has the frame's
/// height.
#[derive(IntoElement)]
struct Thumb {
    image: Arc<Image>,
    frame: (f32, f32),
    palette: Palette,
}

/// Where the person's last mail stands, under it. In one or two quiet words
/// with the rest under the pointer; why it will not be read as things stand
/// is in view beside them; and a mail that did not arrive is a fault: its
/// mark and the words in the error's colour, why, and the button that puts it
/// right (`mend`), or where there is none the command that does, to copy.
fn standing_line(
    seq: u64,
    standing: &model::Standing,
    mend: Option<gpui_kit::component::button::Button>,
    palette: Palette,
) -> AnyElement {
    let selector = format!("standing {seq}");
    let id = SharedString::from(selector.clone());
    let quiet = div()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(standing.word.clone());
    if standing.weight == model::Weight::Quiet {
        let line = div()
            .id(id)
            .debug_selector({
                let selector = selector.clone();
                move || selector
            })
            .child(quiet);
        let line = match standing.more.is_empty() {
            true => line,
            false => tipped_row(line, &selector, tip_words(standing.more.clone())),
        };
        return div()
            .pt_1()
            .flex()
            .justify_end()
            .child(line)
            .into_any_element();
    }
    let fault = standing.weight == model::Weight::Fault;
    // One that failed to start says why in its own command, which stays.
    let command =
        (standing.command.clone()).filter(|command| mend.is_none() || command.contains(" show "));
    let word = match fault {
        true => div()
            .flex()
            .items_center()
            .gap_2()
            .child(status_mark(MarkShape::Triangle, palette.warn, palette))
            .child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.warn)
                    .child(standing.word.clone()),
            ),
        false => quiet,
    };
    div()
        .debug_selector(move || selector)
        .pt_1()
        .w_full()
        .flex()
        .flex_col()
        .items_end()
        .gap_1()
        .child(word)
        .child(
            div()
                .max_w(relative(BUBBLE))
                .text_right()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(standing.more.clone()),
        )
        .children(mend.map(|mend| div().pt_1().child(mend)))
        .children(command.map(|command| {
            div().w(rems(18.)).max_w_full().pt_1().child(code_block(
                &format!("standing {seq} command"),
                command,
                true,
                palette,
            ))
        }))
        .into_any_element()
}

/// Words of what is wrong, whole and wrapped, by the mark of a fault on the
/// first of their lines.
fn fault_words(words: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .flex()
        .items_start()
        .gap_2()
        .child(
            div()
                .h(rems(TYPE_BODY * LINE))
                .flex()
                .items_center()
                .child(status_mark(MarkShape::Triangle, palette.warn, palette)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.warn)
                .child(words.into()),
        )
}

impl RenderOnce for Thumb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = self.palette;
        let size = self
            .image
            .clone()
            .use_render_image(window, cx)
            .filter(|rendered| rendered.frame_count() > 0)
            .map(|rendered| rendered.size(0))
            .map(|size| {
                picture_size(
                    (i32::from(size.width) as f32, i32::from(size.height) as f32),
                    window.scale_factor(),
                    self.frame,
                )
            })
            .filter(|(w, h)| *w > 0. && *h > 0.);
        let shown = img(self.image)
            .max_w_full()
            .rounded(px(RADIUS_CARD))
            .object_fit(ObjectFit::ScaleDown)
            .with_fallback(move || {
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child("an image footplate cannot draw")
                    .into_any_element()
            });
        let edge = size.is_some();
        let shown = match size {
            Some((w, h)) => shown.w(px(w)).h(px(h)),
            None => shown.h(px(self.frame.1)),
        };
        div().relative().max_w_full().child(shown).when(edge, |el| {
            el.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(palette.line),
            )
        })
    }
}

/// What stands in a picture's place while its bytes are on their way.
fn picture_coming(file: &BlobRef) -> String {
    format!("image, {}…", model::size(file.bytes))
}

/// Whether `hash` is one a file of the yard's goes under, hex and nothing
/// else: Play and Save stand on the row of no other.
fn names_a_blob(hash: &str) -> bool {
    !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Why Open saved a mail's file and did not open it: the bytes that came are
/// not of the type the yard named (`save::holds`).
const NOT_ITS_TYPE: &str = "not opened: what it holds is not what its type says";

/// What the window says of a file saved at `path`.
fn saved_to(path: &Path) -> String {
    format!("Saved to {}", path.display())
}

/// What the window says of a file saved at `path` that Open does not open.
fn not_opened(path: &Path) -> String {
    format!("{}, {NOT_ITS_TYPE}", saved_to(path))
}

/// How far under its place a letter starts as it is sent, in pixels: about
/// what stands between its bubble's foot and the composer's edge, where the
/// mail's view ends and cuts it off.
const RISE_FROM: f32 = 64.;

/// The part of its width and of its height a letter's bubble has yet to grow
/// as it starts, off its left and its top.
const RISE_SMALL: (f32, f32) = (0.6, 0.4);

/// The motion of a letter as it is sent, eased out. Each part of the letter
/// that moves takes it under an id of its own, and all start in the frame
/// that first draws the letter.
fn rise() -> Animation {
    Animation::new(Duration::from_millis(model::RISE_MS)).with_easing(ease_out_quint())
}

/// How long the yard's mail takes to settle from faint to solid where it
/// takes a pending one's place, in milliseconds.
const SETTLE_FADE_MS: u64 = 150;

/// How strong dot `dot` of the three that say a crew member works stands at
/// `at` of their round, which goes from 0 to 1: each swells and fades once in
/// the first part of the round, one after another, and rests for what is left.
/// At 0, where reduced motion holds them, the three rest alike.
fn working_dot(at: f32, dot: usize) -> f32 {
    const REST: f32 = 0.4;
    let along = (at - dot as f32 * 0.2) / 0.5;
    match (0. ..=1.).contains(&along) {
        true => REST + (1. - REST) * (along * std::f32::consts::PI).sin(),
        false => REST,
    }
}

/// How often an image is asked for at the most while its fetch fails for a
/// reason that passes. After the last its line stays until the yard is read
/// again.
pub(crate) const PICTURE_ASKS: u32 = 3;

/// The items of the conversation's list that stand before its mail: the
/// line above the oldest mail, which `talk_conversation` puts first.
pub(crate) const ROWS_BEFORE_MAIL: usize = 1;

/// Where a conversation is drawn: in the pane, as the Crew view has it, or
/// in the column beside Build's line, which takes the list's place. The one
/// conversation, and the one composer, in either: the column only sizes them
/// to itself and has the composer ask what to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Thread {
    Pane,
    Column,
}

/// What the composer's line says while it is empty. In Build's column it asks
/// what to change, the words the drawing gives the field; elsewhere it names
/// who the mail is written to, or says the conversation is being read where
/// that is not known yet; and in the person's own notes (`mine`) it asks for
/// a note.
pub(crate) fn composer_words(
    thread: Thread,
    with: &str,
    target: Option<&Target>,
    reading: bool,
    mine: bool,
) -> String {
    match (thread, target) {
        (Thread::Column, _) => "Say what to change…".to_string(),
        _ if reading => format!("Reading {with}"),
        (Thread::Pane, Some(Target::Peer { name, peer })) => format!("Write to {name}@{peer}"),
        (Thread::Pane, _) if mine => "Write a note".to_string(),
        (Thread::Pane, _) => format!("Write to {with}"),
    }
}

/// What the conversation is for in Build's column, which its head says under
/// the pointer.
pub(crate) const COLUMN_ABOUT: &str = "Changes this line from plain words.";

/// How often a voice session that stands looks at itself: the state words it
/// draws from the speaker's queue, the minutes it counts, and whether it has
/// stood idle too long. The update loop's own timer.
const VOICE_TICK: Duration = Duration::from_millis(200);

/// What the voice session's loop is told: something the session said, or
/// that a moment passed with nothing said.
pub(crate) enum Heard {
    Said(Update),
    Tick,
}

/// What the voice is given to speak of a request that went nowhere because
/// the yard was away, or went: Enter holds its mail in the same case, and a
/// session queues nothing, since a mail sent as the connection broke cannot
/// be told apart from one that never arrived.
const YARD_AWAY: &str = "the yard does not answer";

/// What a page's or a file's row says where this yard has no web view.
const VIEW_UNSET: &str = "This yard's web view is not set.";

/// What a page's or file's row says where the web view answers a login the
/// browser cannot pass: the view of a yard behind the edge, on this
/// machine, wants the edge's token. The browser's own address of the yard
/// is what the settings take instead.
const VIEW_REFUSED: &str =
    "The web view is behind a login: save the yard's browser address in Yard, Connection";

/// What the composer's one button is, at its bottom right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    /// Starts a voice session, where the box holds nothing to send.
    Voice,
    /// Sends the draft, exactly as Enter does.
    Send,
    /// Send with nothing to send and no voice to offer in its place, or with
    /// the yard away: drawn faint, and it takes no tap.
    SendDisabled,
    /// Ends the session that stands, or is starting, and sends nothing.
    Stop,
}

impl Button {
    /// The button by whether a voice session `session` stands or is starting,
    /// whether voice is `offered` in this conversation, and whether the
    /// draft is `empty` ([`draft::empty`]). A session comes first, whatever
    /// the box holds, so that a tap can never send when the person meant to
    /// end; Enter sends what is typed all the same.
    pub(crate) fn of(session: bool, offered: bool, empty: bool) -> Button {
        match (session, empty, offered) {
            (true, _, _) => Button::Stop,
            (false, false, _) => Button::Send,
            (false, true, true) => Button::Voice,
            (false, true, false) => Button::SendDisabled,
        }
    }
}

/// An attachment's image, drawn from the bytes that came, where they are one.
fn thumb(bytes: &[u8]) -> Option<Arc<Image>> {
    let format = model::image_type(bytes).and_then(ImageFormat::from_mime_type)?;
    Some(Arc::new(Image::from_bytes(format, bytes.to_vec())))
}

impl Footplate {
    /// Asks the yard for the images shown it was not asked for yet: the
    /// open conversation's, the open row's expanded cards' notes', and
    /// the notes' of the bead in the drawer, which is no open row.
    pub(crate) fn pictures(&mut self, cx: &mut Context<Self>) {
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let mut shown = model.images();
        for hash in self.drawer.iter().flat_map(|bead| model.note_images(bead)) {
            if !shown.contains(&hash) {
                shown.push(hash);
            }
        }
        let new: Vec<String> = shown
            .into_iter()
            .filter(|hash| !self.images.contains_key(*hash))
            .map(str::to_string)
            .collect();
        // The texts an open card shows in place, read as its pictures are.
        let texts: Vec<String> = model
            .ask_texts()
            .into_iter()
            .filter(|hash| !self.ask_texts.contains_key(*hash))
            .map(str::to_string)
            .collect();
        for hash in new {
            self.fetch_picture(hash, PICTURE_ASKS, cx);
        }
        for hash in texts {
            self.ask_texts.insert(hash.clone(), AskText::Asked);
            self.ask(
                cx,
                {
                    let hash = hash.clone();
                    move |client, _| client.blob(&hash)
                },
                move |this, answer, cx| {
                    this.ask_texts.insert(hash, AskText::of(answer));
                    cx.notify();
                },
            );
        }
        self.view_probe(cx);
        self.run_probe(cx);
    }

    /// Asks the yard for the image `hash`, `asks` times at the most: where
    /// the yard or the edge could not answer just then, the line that says
    /// so stands for [`session::RETRY`] and the image is asked for again.
    /// An answer that will not change is the last.
    pub(crate) fn fetch_picture(&mut self, hash: String, asks: u32, cx: &mut Context<Self>) {
        self.images.insert(hash.clone(), Picture::Asked);
        self.ask(
            cx,
            {
                let hash = hash.clone();
                move |client, _| client.blob(&hash)
            },
            move |this, answer, cx| {
                let passes = matches!(&answer, Err(err) if err.passes());
                let mut picture = Picture::of(&hash, answer);
                if let Picture::Not { again, .. } = &mut picture
                    && passes
                    && asks > 1
                {
                    *again = Some(this.picture_again(hash.clone(), asks - 1, cx));
                }
                this.images.insert(hash, picture);
                cx.notify();
            },
        );
    }

    /// The wait after which the image `hash`, whose fetch failed, is asked
    /// for again. Nothing is asked of a yard that is down: what it did not
    /// give is asked for when it is read again.
    fn picture_again(&self, hash: String, asks: u32, cx: &mut Context<Self>) -> Task<()> {
        let opening = self.opening;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(session::RETRY).await;
            this.update(cx, |this, cx| {
                if this.opening == opening
                    && this.down.is_none()
                    && matches!(this.images.get(&hash), Some(Picture::Not { .. }))
                {
                    this.fetch_picture(hash, asks, cx);
                    cx.notify();
                }
            })
            .ok();
        })
    }

    /// What the open conversation's composer stands in, as the line its
    /// mail says it was written from: Build's, where the conversation is
    /// the yardmaster's column beside Build, else the Crew view, whose
    /// conversation it is.
    pub(crate) fn rail_on(&self) -> String {
        match self.model.as_ref() {
            Some(model) if model.assisting() => self.group_prompt_on(),
            Some(model) if model.beside() => self.build_on(),
            _ => model::on_line(&["Crew"]),
        }
    }

    /// Sends the draft of the open conversation as one mail: what is typed,
    /// and what is attached. A draft with a marked attachment is not sent.
    /// One that names a letter goes as a reply to it, which the yard takes
    /// with words alone or with files beside them, and never files alone.
    /// On a card Enter sends the pick with the line's words, or the words
    /// alone.
    pub(crate) fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // While the yard is reconnecting Send is held: the draft stays
        // as typed, with the reason beside the line, and goes on Enter
        // once the yard answers. Nothing is queued: a mail sent as the
        // connection broke cannot be told apart from one that never
        // arrived, so a queue could send twice.
        if self.reconnecting() {
            return;
        }
        if self.open().is_none() {
            return self.decide(window, cx);
        }
        let Some((to, target)) = self.open() else {
            return;
        };
        // The Return that answered a card, still on its way: the keys went
        // from the card to this line.
        if self.card_held() {
            return;
        }
        let text = self.line.read(cx).value().trim().to_string();
        match draft::unsendable(&text, self.drafts.attachments(&to)) {
            Some(why) if why.is_empty() => return,
            Some(why) => return self.notice(why, cx),
            None => {}
        }
        // Who wrote last is not known before the conversation is read, and
        // a guess would be the user in this yard: the line is kept.
        if self.model.as_ref().is_some_and(Model::reading) {
            return self.notice(
                format!(
                    "the conversation with {to} is still being read, and with it where your answer goes: {} sends once it shows",
                    keys::name("enter", MAC)
                ),
                cx,
            );
        }
        if text.is_empty() && self.drafts.answering(&to).is_some() {
            return self.notice(draft::REPLY_NEEDS_WORDS.to_string(), cx);
        }
        // The draft is empty while the mail is on its way, so that Enter
        // again does not send it again.
        let files = self.drafts.take(&to);
        let answering = self.drafts.answer(&to, None);
        let target = match &answering {
            Some(letter) => Target::Reply {
                name: letter.from.clone(),
                seq: letter.seq,
            },
            None => target,
        };
        self.set_line_in_window(String::new(), Some(window), cx);
        self.notice(String::new(), cx);
        // Whom it was written to, which in the row of a user of this yard
        // may be a name trusted as them: a refusal names that one.
        let at = match &target {
            Target::Crew(name) | Target::Reply { name, .. } => name.clone(),
            Target::Peer { name, peer } => format!("{name}@{peer}"),
        };
        let (yard, opening, session) = (self.yard.clone(), self.opening, self.session);
        let identity = self.yard_identity(&yard);
        // The mail shows at once, faint, while it is on its way. A mail of
        // files alone says how many go.
        let shown = match (text.is_empty(), files.len()) {
            (false, _) | (true, 0) => text.clone(),
            (true, 1) => "1 file".to_string(),
            (true, n) => format!("{n} files"),
        };
        let answered = answering.as_ref().map_or(0, |letter| letter.seq);
        let mut pending = 0;
        self.change(cx, |m| {
            pending = m.pending_mail(&to, &at, &shown, answered);
            Vec::new()
        });
        // What the person says is seen as it is said, wherever they had read.
        self.new_below = 0;
        self.scroll_to_newest();
        // The voice session standing in this conversation, if one does: a
        // typed mail sent while it stands awaits its answer there. Another
        // conversation or yard has none standing in this one, and a session
        // that ends before the mail goes registers nothing.
        let voice_id = self
            .voice
            .as_ref()
            .filter(|talk| talk.with == to)
            .map(|talk| talk.id);
        // What the window shows as the mail is written, said now: the call
        // goes off the window's thread.
        let on = self.rail_on();
        self.ask_through(
            cx,
            move |client, me| match post(client, me, &target, &text, &files, &on) {
                Ok(blobs) => Ok(files.iter().map(|a| a.id).zip(blobs).collect::<Vec<_>>()),
                Err((at, why, no_replies)) => Err(Box::new(Unsent {
                    text,
                    files,
                    answering,
                    at,
                    why,
                    no_replies,
                })),
            },
            move |this, sent, cx| match sent {
                Ok(sent) => {
                    // It went while the session that was standing when it
                    // was written still stands in this conversation: the
                    // mail awaits its answer in the voice.
                    if let Some(talk) = this
                        .voice
                        .as_mut()
                        .filter(|talk| Some(talk.id) == voice_id && talk.with == to)
                    {
                        talk.voice.typed_sent();
                        talk.unanswered = true;
                        talk.quiet_since = (this.means.now)();
                    }
                    // The bytes are here already: the yard is not asked.
                    // Where another yard was opened since, nothing of
                    // this one's shows them.
                    for (id, blob) in sent {
                        if let Some(image) = this.thumbs.remove(&id)
                            && this.opening == opening
                        {
                            this.images.insert(blob.hash, Picture::Here(image));
                        }
                    }
                    // It went in the yard it was written in, whose model
                    // has it wherever the window is by now: the yard's mail
                    // takes the pending one's place.
                    this.change_in(session, cx, |m| m.pending_taken(pending))
                }
                Err(_) if this.yard_identity(&yard) != identity => {
                    this.change_in(session, cx, |m| {
                        m.pending_refused(pending);
                        Vec::new()
                    });
                    this.notice(
                    format!(
                        "not sent to {at} in {yard}: that yard entry was removed or changed, so its draft was not restored"
                    ),
                    cx,
                    )
                }
                Err(unsent) => {
                    // It did not go: the pending mail goes, and its words
                    // come back to the line.
                    this.change_in(session, cx, |m| {
                        m.pending_refused(pending);
                        if unsent.no_replies {
                            m.reply_unserved();
                        }
                        Vec::new()
                    });
                    this.unsent(&yard, &to, &at, *unsent, cx)
                }
            },
        );
    }

    /// The composer's Voice and Stop: starts a voice session in the open
    /// conversation, or ends the one that stands, as a second tap does. A
    /// session that cannot be made says why in the head, in the words of
    /// whoever refused it, and is made again only by another tap. While voice
    /// is off nothing is started and no key is read.
    pub(crate) fn toggle_voice(&mut self, cx: &mut Context<Self>) {
        if self.voice.is_some() {
            return self.end_voice(cx);
        }
        let Some((with, _)) = self.open() else {
            return;
        };
        self.voice_refusal = None;
        let (tell, told) = mpsc::channel();
        // The voice chosen in the settings speaks, and is the provider's own
        // where none was: a change since the last session reaches this one,
        // and never one that stands.
        let voice = match (self.means.voice)(
            self.settings.voice,
            self.kept.as_deref(),
            &with,
            &self.settings.voice_name,
            tell,
        ) {
            Start::On(voice) => voice,
            Start::Off => return cx.notify(),
            Start::Refused(words) => {
                self.voice_refusal = Some(words);
                return cx.notify();
            }
        };
        // What the session tells comes to the window as the yard's follower's
        // words do: from a thread of its own, through a channel, to one loop
        // that applies each on the window. The same thread is the loop's timer.
        let (feed, fed) = async_channel::unbounded::<Heard>();
        let forwarding = thread::Builder::new()
            .name("voice updates".into())
            .spawn(move || {
                loop {
                    let heard = match told.recv_timeout(VOICE_TICK) {
                        Ok(update) => Heard::Said(update),
                        Err(RecvTimeoutError::Timeout) => Heard::Tick,
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if feed.send_blocking(heard).is_err() {
                        break;
                    }
                }
            });
        if let Err(err) = forwarding {
            self.voice_refusal = Some(format!(
                "footplate could not start the voice session: {err}"
            ));
            return cx.notify();
        }
        self.voices += 1;
        let id = self.voices;
        // What is typed under a session awaits its answer in the voice: it
        // answers no letter, and none is named while the session stands.
        self.answer(&with, None, cx);
        let updates = cx.spawn(async move |this, cx| {
            while let Ok(heard) = fed.recv().await {
                if this
                    .update(cx, |this, cx| this.voice_heard(id, heard, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        self.voice = Some(Talk {
            id,
            with,
            devices: None,
            speaker: voice.speaker(),
            voice,
            _updates: updates,
            stood: None,
            caption: Caption::default(),
            words: None,
            unanswered: false,
            quiet_since: (self.means.now)(),
            speaking: Speaking::default(),
            answered_through: 0,
            state: State::Listening,
            meter: String::new(),
        });
        // A session starts on a window that shows: it starts on a frame of
        // its own. A stamp as old as the window's last frame would end it at
        // its first tick under a desktop that is read by them.
        self.means.frame.set((self.means.now)());
        self.watch_frames(id, cx);
        cx.notify();
    }

    /// Stamps `means.frame` at every frame the window has, for as long as
    /// session `id` stands: a Wayland compositor tells a client nothing of a
    /// window out of view, but sends it no frames, and `shown` reads that
    /// from how long ago the stamp is. Registered anew at each frame, as
    /// gpui runs each registration once, and by the session's id, so that a
    /// session that came after another is not stamped twice.
    fn watch_frames(&self, id: u64, cx: &mut Context<Self>) {
        fn stamp(
            window: &Window,
            id: u64,
            this: WeakEntity<Footplate>,
            frame: Rc<Cell<Instant>>,
            now: Clock,
        ) {
            window.on_next_frame(move |window, cx| {
                frame.set(now());
                let standing = this
                    .read_with(cx, |this, _| {
                        this.voice.as_ref().is_some_and(|talk| talk.id == id)
                    })
                    .unwrap_or(false);
                if standing {
                    stamp(window, id, this, frame, now);
                }
            });
        }
        let (this, handle) = (cx.weak_entity(), self.handle);
        let (frame, now) = (self.means.frame.clone(), self.means.now.clone());
        // Afterwards: the window is not to be had while a key or click that
        // came through it is still on its way, and the session a yard's answer
        // starts (the voice shot's) comes with none.
        cx.defer(move |cx| {
            // A window that is closed has no frames to stamp.
            let _ = handle.update(cx, |_, window, _| stamp(window, id, this, frame, now));
        });
    }

    /// What voice session `id` said, or that a moment passed. A session that
    /// ended says nothing to the one that came after it.
    fn voice_heard(&mut self, id: u64, heard: Heard, cx: &mut Context<Self>) {
        if self.voice.as_ref().map(|talk| talk.id) != Some(id) {
            return;
        }
        let now = (self.means.now)();
        match heard {
            Heard::Tick => self.voice_tick(now, cx),
            Heard::Said(update) => self.voice_told(update, now, cx),
        }
    }

    /// The session said `update`, in plain terms; the window does what it
    /// asks for. A session that could not be made, or lost, says why in the
    /// head; one that ended otherwise (the person's hang-up, the provider's
    /// close, its moment) leaves the composer's button saying Voice again,
    /// or Send where the box holds something.
    fn voice_told(&mut self, update: Update, now: Instant, cx: &mut Context<Self>) {
        let Some(talk) = self.voice.as_mut() else {
            return;
        };
        match update {
            // The session stands: its minutes count from here, and the
            // devices open, off the window's thread, since a Mac waits for
            // the person's answer to the microphone's consent. The
            // microphone is the one the settings keep now: devices open as a
            // session starts, so a pick reaches the next one and never moves
            // one that stands.
            Update::Started => {
                talk.stood = Some(now);
                talk.quiet_since = now;
                talk.meter = voice::meter(Duration::ZERO);
                let (id, mic, speaker) = (talk.id, talk.voice.microphone(), talk.speaker.clone());
                let (plug, microphone) = (
                    self.means.devices.clone(),
                    self.settings.voice_microphone.clone(),
                );
                cx.spawn(async move |this, cx| {
                    let opened = cx
                        .background_executor()
                        .spawn(async move { plug(mic, speaker, &microphone) })
                        .await;
                    this.update(cx, |this, cx| this.voice_plugged(id, opened, cx))
                        .ok();
                })
                .detach();
            }
            // The session dropped what the voice had queued as the person
            // began: what the state words say of the voice speaking goes
            // with it.
            Update::SpeechStarted => talk.speaking.stop(),
            Update::Words(fragment) => {
                talk.caption.heard(fragment);
                talk.words = None;
                talk.quiet_since = now;
            }
            // What the caption held has gone to the yard, or was no request
            // for it: the line starts again with the person's next words.
            Update::Taken => talk.caption.taken(),
            Update::Request(text) => return self.voice_request(text, now, cx),
            Update::Ended(_) => return self.end_voice(cx),
            Update::Refused(words) => {
                self.voice_refusal = Some(words);
                return self.end_voice(cx);
            }
        }
        cx.notify();
    }

    /// The devices of voice session `id` are open, or why they are not.
    fn voice_plugged(
        &mut self,
        id: u64,
        opened: Result<Box<dyn Any + Send>, String>,
        cx: &mut Context<Self>,
    ) {
        // A session that ended meanwhile has no devices to hold: they close
        // as `opened` is dropped.
        let Some(talk) = self.voice.as_mut().filter(|talk| talk.id == id) else {
            return;
        };
        match opened {
            Ok(devices) => talk.devices = Some(devices),
            Err(why) => {
                self.voice_refusal = Some(why);
                self.end_voice(cx);
            }
        }
    }

    /// A request: what the person said, to go to the open conversation as
    /// their own mail, as Enter sends what they typed, with no file and in
    /// the yard it was spoken in. Under the same refusal: while the yard is
    /// reconnecting nothing is sent, and nothing is queued, since a mail
    /// sent as the connection broke cannot be told apart from one that never
    /// arrived. Where it is not sent the voice is told once, and the caption
    /// says so.
    fn voice_request(&mut self, text: String, now: Instant, cx: &mut Context<Self>) {
        let Some(talk) = self.voice.as_mut() else {
            return;
        };
        let (id, with) = (talk.id, talk.with.clone());
        talk.quiet_since = now;
        talk.unanswered = true;
        talk.words = None;
        // The conversation spoken in is the open one, or the mail goes to
        // nobody.
        let Some((to, target)) = self.open().filter(|(to, _)| *to == with) else {
            return self.end_voice(cx);
        };
        if self.reconnecting() {
            let shown = "the yard is away, so nothing was sent".to_string();
            return self.voice_refused(id, YARD_AWAY, shown, cx);
        }
        let session = self.session;
        // A request is spoken, not written from what the window shows: no
        // line goes with it.
        self.ask_through(
            cx,
            move |client, me| {
                post(client, me, &target, &text, &[], "")
                    .map(|_| ())
                    .map_err(|(_, why, _)| why)
            },
            move |this, sent, cx| match sent {
                // It went in the yard it was spoken in, whose model has it
                // wherever the window is by now.
                Ok(()) => this.change_in(session, cx, |m| m.sent(&to)),
                Err(why) => {
                    let shown = format!("not sent to {to}: {why}");
                    this.voice_refused(id, &why, shown, cx)
                }
            },
        );
        cx.notify();
    }

    /// The request of voice session `id` did not go, or the yard went away
    /// after it: the voice is given `words` to speak, once, and the caption
    /// says `shown`. The mail is not sent again.
    fn voice_refused(&mut self, id: u64, words: &str, shown: String, cx: &mut Context<Self>) {
        let Some(talk) = self.voice.as_mut().filter(|talk| talk.id == id) else {
            return;
        };
        talk.voice.refused(words);
        talk.unanswered = false;
        talk.quiet_since = (self.means.now)();
        talk.words = Some(shown);
        cx.notify();
    }

    /// The yard went away. A request that waits for its answer will not get
    /// one spoken: the answer, if it comes, comes with the state the yard
    /// is read in when it is back. The voice says the yard does not answer,
    /// as it does of a mail the yard refused.
    pub(crate) fn voice_yard_away(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self
            .voice
            .as_ref()
            .filter(|talk| talk.unanswered)
            .map(|talk| talk.id)
        else {
            return;
        };
        let shown = "the yard went away, so its answer will not be spoken".to_string();
        self.voice_refused(id, YARD_AWAY, shown, cx);
    }

    /// The stream told of `event`. Where it is the other side's mail in the
    /// voiced conversation, the voice is given its text, and its text only:
    /// the session knows whether an answer is waited for, and speaks it only
    /// then. The person's own mail never goes.
    pub(crate) fn voice_hears(&mut self, event: &Event) {
        let (Some(talk), Some(model)) = (self.voice.as_mut(), self.model.as_ref()) else {
            return;
        };
        let Some(text) = model.answer_in(event, &talk.with) else {
            return;
        };
        if event.seq <= talk.answered_through {
            return;
        }
        talk.answered_through = event.seq;
        talk.unanswered = false;
        talk.quiet_since = (self.means.now)();
        talk.voice.answered(text);
    }

    /// Asks that arrived from the other side of the voiced conversation: the
    /// voice is directed to the card in the window, never given anything to
    /// answer it with, and of a secret ask it is told nothing at all.
    pub(crate) fn voice_asked(&self, news: &[News]) {
        let (Some(talk), Some(model)) = (self.voice.as_ref(), self.model.as_ref()) else {
            return;
        };
        for news in news
            .iter()
            .filter(|news| news.kind == Kind::Decision && news.from == talk.with)
        {
            talk.voice.asked(match model.secret_ask(news) {
                true => Ask::Secret,
                false => Ask::Plain,
            });
        }
    }

    /// Whether the voiced conversation is the open row of the open yard.
    /// A session belongs to it, and ends when another is open.
    pub(crate) fn voice_is_here(&self) -> bool {
        self.voice.as_ref().is_none_or(|talk| {
            self.model.as_ref().and_then(|m| m.thread_name()) == Some(talk.with.as_str())
        })
    }

    /// A moment of a standing session, at `now`: it ends where the window no
    /// longer shows its conversation, or has stood idle for the settings'
    /// minutes (Live bills by the second); else the state words and the
    /// meter are drawn again if what they say changed.
    pub(crate) fn voice_tick(&mut self, now: Instant, cx: &mut Context<Self>) {
        let here = self.voice_is_here();
        let hidden = (self.means.hidden)();
        let limit = self.settings.voice_idle_limit();
        let Some(talk) = self.voice.as_mut() else {
            return;
        };
        let idle =
            talk.stood.is_some() && voice::idle(talk.quiet_since, now, limit, talk.unanswered);
        if !here || hidden || idle {
            return self.end_voice(cx);
        }
        let queued = talk.speaker.lock().map_or(0, |queue| queue.queued_ms());
        let state = State::of(talk.speaking.seen(queued, now), talk.unanswered);
        let meter = talk
            .stood
            .map(|at| voice::meter(now.saturating_duration_since(at)))
            .unwrap_or_default();
        if (state, &meter) != (talk.state, &talk.meter) {
            talk.state = state;
            talk.meter = meter;
            cx.notify();
        }
    }

    /// Ends the voice session, if one stands: the devices first, so that
    /// nothing more of the room goes to the session, then the hang-up, which
    /// waits for the provider's close and so is no call for the window's
    /// thread. Every leaving of the conversation comes here.
    pub(crate) fn end_voice(&mut self, cx: &mut Context<Self>) {
        let Some(Talk { devices, voice, .. }) = self.voice.take() else {
            return;
        };
        drop(devices);
        // A thread that cannot be started leaves the hang-up to the
        // handle's drop, which stops the session as the control does.
        let _ = thread::Builder::new()
            .name("voice hang-up".into())
            .spawn(move || voice.stop());
        cx.notify();
    }

    /// The session's state in quiet words, as the row names the counterpart,
    /// beside the composer's button: starting… until the session stands, then
    /// what is going on. None where no session stands.
    pub(crate) fn voice_label(&self) -> Option<String> {
        self.voice.as_ref().map(|talk| match talk.stood {
            None => "starting…".to_string(),
            Some(_) => talk.state.words(&talk.with),
        })
    }

    /// Whether voice is offered in the conversation with `with`: it is on,
    /// the conversation is with someone other than the person themselves, and
    /// what they say has somewhere to go.
    pub(crate) fn voice_offered(&self, model: &Model, with: &str) -> bool {
        self.settings.voice && with != model.me() && model.target().is_some()
    }

    /// Sets the composer line's text and places the caret at its end without
    /// moving focus. Uses `window` directly when at hand so callers that read
    /// or position the caret afterwards see the new text immediately.
    pub(crate) fn set_line_in_window(
        &self,
        text: String,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        match window {
            Some(window) => self.line.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                let end = input.text().len();
                input.set_selected_range(end..end, cx);
            }),
            None => set_textarea_value_at_end(self.handle, &self.line, text, cx),
        }
        cx.notify();
    }

    /// Sets the composer line's text and places the caret at its end where no
    /// `&mut Window` is at hand.
    pub(crate) fn set_line(&self, text: String, cx: &mut Context<Self>) {
        self.set_line_in_window(text, None, cx);
    }

    /// The composer's kit [`Textarea`] in its flex-column wrapper: attaches a
    /// pasted image with no text, consumes propagated `Enter` so plain Enter
    /// sends without inserting a line break, and forwards the window's keys
    /// where the kit binds them inside its `Input` context. `appearance` is
    /// the kit's own frame. Inside a frame of the window's (`false`: the
    /// conversation's composer, [`Footplate::note_frame`]), the kit still pads
    /// the editor horizontally by `Size::default().input_px()`, so the wrapper
    /// pulls out by that inset to keep the text's left edge lined up with the
    /// frame's content as on main.
    pub(crate) fn composer_box_with(&self, appearance: bool, cx: &Context<Self>) -> Div {
        let line = self.line.clone();
        let line_down = self.line.clone();
        let weak = cx.weak_entity();
        let el = div()
            .flex()
            .flex_col()
            .when(!appearance, |el| el.mx(-KitSize::default().input_px()))
            // `TextareaState::submit_on_enter` propagates `Enter` after
            // emitting `PressEnter`; consuming it here keeps gpui from falling
            // through to text input and inserting a line break.
            .on_action(|_: &Enter, _, _| {})
            .capture_action(cx.listener(|this, _: &Backspace, _, cx| {
                if this.line.read(cx).value().is_empty() {
                    this.remove_last(cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(move |_: &MoveUp, window, cx| {
                if line.read(cx).cursor_position().line == 0 {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(ChoiceUp), cx);
                }
            })
            .capture_action(move |_: &MoveDown, window, cx| {
                let state = line_down.read(cx);
                let last = state.text().lines_len().saturating_sub(1);
                if state.cursor_position().line as usize >= last {
                    cx.stop_propagation();
                    window.dispatch_action(Box::new(ChoiceDown), cx);
                }
            })
            .capture_action(|_: &IndentInline, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(Next), cx);
            })
            .capture_action(|_: &OutdentInline, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(Previous), cx);
            })
            .capture_action(|_: &MovePageUp, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(PageUp), cx);
            })
            .capture_action(|_: &MovePageDown, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(PageDown), cx);
            });
        // On Linux and Windows the kit binds ctrl-home/ctrl-end to
        // MoveToStart/MoveToEnd inside `Input`; on macOS cmd-home/cmd-end are
        // unbound in `Input` (reaching JumpOldest/JumpNewest directly) while
        // cmd-up/cmd-down are MoveToStart/MoveToEnd for caret movement.
        #[cfg(not(target_os = "macos"))]
        let el = el
            .capture_action(|_: &MoveToStart, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(JumpOldest), cx);
            })
            .capture_action(|_: &MoveToEnd, window, cx| {
                cx.stop_propagation();
                window.dispatch_action(Box::new(JumpNewest), cx);
            });
        el.child(
            kit_textarea(&self.line)
                .appearance(appearance)
                .on_paste(move |item, _, cx| {
                    // A Finder copy carries the files' names as a string
                    // beside their paths, and gpui's `text()` falls back to
                    // the paths' names besides: the files win, as a drop.
                    let paths = item.entries().iter().find_map(|entry| match entry {
                        ClipboardEntry::ExternalPaths(paths) => Some(paths.paths().to_vec()),
                        ClipboardEntry::String(_) | ClipboardEntry::Image(_) => None,
                    });
                    if let Some(paths) = paths {
                        let _ = weak.update(cx, |this, cx| this.paste_files(&paths, cx));
                        return true;
                    }
                    // Of an image with a text beside it gpui tells the text
                    // alone, so a Mac's pasteboard is asked itself, after the
                    // files: Finder puts a file's icon beside its path. A
                    // card's words take no image, so there the text is typed.
                    #[cfg(all(target_os = "macos", not(test)))]
                    if weak
                        .read_with(cx, |this, _| this.open().is_some())
                        .unwrap_or(false)
                        && let Some(bytes) = crate::clipboard::image()
                    {
                        let read = move |cap| crate::clipboard::pasted(bytes, cap);
                        let _ = weak.update(cx, |this, cx| this.paste_read(read, cx));
                        return true;
                    }
                    if item.text().is_some() {
                        return false;
                    }
                    let Some(image) = item.entries().iter().find_map(|entry| match entry {
                        ClipboardEntry::Image(image) => Some(image.clone()),
                        ClipboardEntry::String(_) | ClipboardEntry::ExternalPaths(_) => None,
                    }) else {
                        return false;
                    };
                    let _ = weak.update(cx, |this, cx| this.paste(&image, cx));
                    true
                }),
        )
    }

    /// The composer's button now: the rule's, for the session, the
    /// conversation and the draft as they stand, and Send stands disabled
    /// while the yard is reconnecting, as the card's buttons do. Enter is
    /// held then too; the reason stands under the line.
    pub(crate) fn composer_button(&self, model: &Model, with: &str, cx: &App) -> Button {
        let text = self.line.read(cx).value();
        let empty = draft::empty(&text, self.drafts.attachments(with));
        match Button::of(self.voice.is_some(), self.voice_offered(model, with), empty) {
            Button::Send if self.reconnecting() => Button::SendDisabled,
            button => button,
        }
    }

    /// The composer's one button, at its bottom right, in the shape of
    /// `button`, an icon alone with its tooltip (a mark mckean chose for the
    /// composer, as Claude's is drawn, on footplate-ybr5): Send the primary
    /// button with an arrow up, as the card's send button is primary; Voice
    /// the audio lines and Stop a square, both quiet; a disabled Send quiet,
    /// with no tap. A tap sends as Enter does, or starts or ends the
    /// session. A press here claims no focus of its own (the kit's `Button`
    /// lets no press focus it): the composer's frame has it for the line, so
    /// what is typed stays there.
    fn composer_control(
        &self,
        button: Button,
        with: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (id, icon, tip) = match button {
            Button::Voice => (
                "voice button",
                IconName::AudioLines,
                commands::tip(Id::ToggleVoice).help(format!("Talk with {with} by voice.")),
            ),
            Button::Send | Button::SendDisabled => (
                "send button",
                IconName::ArrowUp,
                tip_of("Send", Some(spell("enter", MAC))),
            ),
            Button::Stop => ("stop button", IconName::Square, tip_of("End Voice", None)),
        };
        button_symbol(id, icon, tip)
            .flex_none()
            .map(|el| match button {
                Button::Send => el.primary(),
                // Nothing to send: neutral, as Attach beside it, and the
                // accent only once there is.
                Button::SendDisabled => el.disabled(true),
                Button::Voice | Button::Stop => el,
            })
            .when(button != Button::SendDisabled, |el| {
                el.on_click(cx.listener(move |this, _, window, cx| match button {
                    Button::Send => this.send(window, cx),
                    _ => this.toggle_voice(cx),
                }))
            })
    }

    /// The session's state beside the composer's button: quiet words, while
    /// a session stands.
    fn voice_words(&self, palette: Palette) -> Option<impl IntoElement> {
        let words = super::words::begun(&self.voice_label()?);
        Some(
            div()
                .debug_selector(|| "voice words".to_string())
                .min_w_0()
                .truncate()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(words),
        )
    }

    /// The session's minutes and what they have cost, quiet at the head's
    /// right: counts are words, at the right.
    fn voice_meter(&self, palette: Palette) -> Option<impl IntoElement> {
        let talk = self.voice.as_ref().filter(|talk| !talk.meter.is_empty())?;
        Some(
            div()
                .debug_selector(|| "voice meter".to_string())
                .flex_none()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(talk.meter.clone()),
        )
    }

    /// Why the last session could not be made, or ended, in the words of
    /// whoever refused it: a line of the head, in the colour of an error,
    /// and of the Voice section, which says it too (`name` is its debug
    /// selector, one for each place).
    pub(super) fn voice_refusal_line(
        &self,
        name: &'static str,
        palette: Palette,
    ) -> Option<impl IntoElement> {
        self.voice_refusal.as_ref().map(|words| {
            div()
                .debug_selector(|| name.to_string())
                .text_size(rems(TYPE_BODY))
                .text_color(palette.warn)
                .child(words.clone())
        })
    }

    /// What the caption's line says while a session stands: the window's own
    /// words where what was said did not go, else what the person has said
    /// that no request has taken yet, its last words where it is long (the
    /// caption's own rule). None where no session stands.
    pub(crate) fn voice_caption_words(&self) -> Option<String> {
        let talk = self.voice.as_ref()?;
        Some(match &talk.words {
            Some(words) => words.clone(),
            None => talk.caption.line(),
        })
    }

    /// The caption: [`Footplate::voice_caption_words`], one line under the
    /// head and over the mail while a session stands. The line keeps its
    /// height when empty, so that the mail does not move as the person speaks.
    /// What the person says stands at their own side of the column and quiet,
    /// as no message of the other's: it is not sent yet.
    fn voice_caption(&self, palette: Palette) -> Option<impl IntoElement> {
        let said = self.voice_caption_words()?;
        let own = self.voice.as_ref().is_some_and(|talk| talk.words.is_some());
        let color = if own { palette.warn } else { palette.faint };
        Some(
            div().flex_none().px(px(PANE_SIDE)).child(
                // Over the mail it is about, in the same column.
                div()
                    .debug_selector(|| "voice caption".to_string())
                    .max_w(rems(READING_WIDTH / 16.))
                    .mx_auto()
                    .pt_2()
                    .pb_1()
                    .min_h(rems(1.75))
                    .text_size(rems(TYPE_BODY))
                    .text_color(color)
                    .when(!own, |el| el.text_right())
                    .child(said),
            ),
        )
    }

    /// Puts `emoji` on the mail `seq` as the user: a tap on the user's
    /// own current reaction takes it away instead, and a tap on another
    /// replaces it. Once the yard took it the conversation is read again;
    /// what the yard refused is said, and a yard with no such call hides
    /// the row.
    pub(crate) fn react(&mut self, seq: u64, emoji: &str, cx: &mut Context<Self>) {
        let mine = self.model.as_ref().and_then(|m| m.own_reaction(seq));
        let emoji = match mine.as_deref() == Some(emoji) {
            true => String::new(),
            false => emoji.to_string(),
        };
        let session = self.session;
        self.ask_through(
            cx,
            move |client, me| client.react(seq, &emoji, me),
            move |this, reacted, cx| match reacted {
                Ok(()) => this.change_in(session, cx, |m| m.reacted(seq)),
                Err(err) => this.change_in(session, cx, |m| {
                    m.react_failed(&err);
                    Vec::new()
                }),
            },
        );
    }

    /// The draft for `with` answers `letter` from here on, or none, with its
    /// words and files as they are. The line that names the letter takes its
    /// room from the mail, so a view that stands at the newest is put there
    /// again in the same frame, and one scrolled up is not moved.
    pub(crate) fn answer(&mut self, with: &str, letter: Option<Answering>, cx: &mut Context<Self>) {
        self.drafts.answer(with, letter);
        if self.mail_open() && self.at_bottom() && self.anchor.is_none() {
            self.mail_to_newest();
        }
        cx.notify();
    }

    /// Whether a voice session stands in the conversation with `with`.
    pub(crate) fn voiced(&self, with: &str) -> bool {
        self.voice.as_ref().is_some_and(|talk| talk.with == with)
    }

    /// The letter `entry` as Reply answers it: none where the model offers no
    /// reply to it, nor while a voice session stands in the conversation,
    /// where nothing typed answers a letter.
    fn answerable(&self, entry: &Entry) -> Option<Answering> {
        let model = self.model.as_ref()?;
        let voiced = model.thread_name().is_some_and(|with| self.voiced(with));
        (model.offers_reply(entry) && !voiced).then(|| Answering {
            seq: entry.seq,
            from: entry.from.clone(),
            line: model::first_line(&entry.text),
        })
    }

    /// Reply was pressed under `letter`: the line answers it, in place of
    /// the one named before, and has the keys.
    fn reply(&mut self, letter: Answering, window: &mut Window, cx: &mut Context<Self>) {
        let Some((with, _)) = self.open() else {
            return;
        };
        self.answer(&with, Some(letter), cx);
        window.focus(&self.line.focus_handle(cx), cx);
    }

    /// The line over the box that names the letter the draft for `with`
    /// answers, one line high: who wrote it and its first words, under the
    /// rule a quote has, and at its right the control that drops it.
    fn answering_line(
        &self,
        with: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let letter = self.drafts.answering(with)?;
        let said = match letter.line.is_empty() {
            true => format!("Reply to {}", letter.from),
            false => format!("Reply to {} · {}", letter.from, letter.line),
        };
        let with = with.to_string();
        Some(
            div()
                .debug_selector(|| "answering".to_string())
                .pl_2()
                .border_l_2()
                .border_color(palette.line)
                .flex()
                .items_center()
                .gap_2()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(div().flex_1().min_w_0().truncate().child(said))
                .child(
                    in_row(button_symbol(
                        "answering close",
                        IconName::Close,
                        tip_of("Clear Reply", Some(spell("escape", self.means.apple))),
                    ))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.answer(&with, None, cx);
                        window.focus(&this.line.focus_handle(cx), cx);
                    })),
                ),
        )
    }

    /// Attaches what was pasted or dropped to the draft for `with`. An
    /// image among it is drawn from the bytes that came.
    pub(crate) fn attach(&mut self, with: &str, found: Found, cx: &mut Context<Self>) -> u64 {
        let image = thumb(&found.bytes);
        let id = self.drafts.attach(with, found);
        if let Some(image) = image {
            self.thumbs.insert(id, image);
        }
        cx.notify();
        id
    }

    /// Attaches a file that was pasted to the draft of the open
    /// conversation: Enter sends it. One over the yard's cap or past its
    /// count is marked as soon as the yard said them.
    pub(crate) fn paste(&mut self, image: &Image, cx: &mut Context<Self>) {
        let Some((with, _)) = self.open() else {
            return;
        };
        let found = draft::pasted(image.bytes().to_vec());
        let bytes = found.bytes.clone();
        let name = found.name.clone();
        let id = self.attach(&with, found, cx);
        self.ask(
            cx,
            |client, _| client.settings().ok(),
            move |this, settings, cx| {
                // A yard that says nothing now is asked at Enter.
                let Some(settings) = settings else {
                    return;
                };
                if let Some(why) = model::over_cap_for(&bytes, bytes.len(), settings.blob_cap()) {
                    this.drafts.refuse(id, &why);
                    cx.notify();
                    return;
                }
                let attached = this.drafts.attachments(&with).len();
                if attached as u64 > settings.files_cap() {
                    let why = draft::one_too_many(
                        &name,
                        attached.saturating_sub(1),
                        settings.files_cap(),
                    );
                    this.drafts.refuse(id, &why);
                    cx.notify();
                }
            },
        );
    }

    /// Attaches a pasted image that `read` makes off the window's thread, by
    /// the yard's cap where it said one. Until then a marked attachment
    /// stands in its place, so that what is pasted next comes after it and
    /// Enter does not send the draft without it.
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn paste_read(
        &mut self,
        read: impl FnOnce(Option<u64>) -> Option<Found> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some((with, _)) = self.open() else {
            return;
        };
        let marked = |why: &str| Found {
            refused: Some(why.to_string()),
            ..draft::pasted(Vec::new())
        };
        let id = self.attach(&with, marked("the pasted image is still being read"), cx);
        self.ask_through(
            cx,
            move |client, _| {
                // A yard that says nothing now is asked at Enter.
                let settings = client.settings().ok();
                let cap = settings.as_ref().map(|settings| settings.blob_cap());
                (read(cap), settings.map(|settings| settings.files_cap()))
            },
            move |this, (found, max), cx| {
                let found = found.unwrap_or_else(|| marked("the pasted image could not be read"));
                let image = thumb(&found.bytes);
                if this.drafts.replace(id, found, max) {
                    if let Some(image) = image {
                        this.thumbs.insert(id, image);
                    }
                    cx.notify();
                }
            },
        );
    }

    /// The composer's Attach, at its leading edge: a paperclip alone with its
    /// tooltip, as the composer's one button is drawn. The system's picker,
    /// whose files go as dropped ones do. A cancelled picker does nothing.
    fn attach_control(&self, cx: &mut Context<Self>) -> impl IntoElement {
        button_symbol(
            "attach button",
            IconName::Paperclip,
            commands::tip(Id::AttachFiles),
        )
        .flex_none()
        .on_click(cx.listener(|this, _, _, cx| this.choose_attachments(cx)))
    }

    /// Asks the system for files or folders to attach, and attaches
    /// what it answers as a drop of them.
    pub(crate) fn choose_attachments(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            this.update(cx, |this, cx| this.dropped(&paths, cx)).ok();
        })
        .detach();
    }

    /// Attaches the files that were dropped on the window: to the note
    /// of the open card, where one is, else to the draft of the open
    /// conversation. A zip or a folder drops to its files, each in the
    /// order it came.
    pub(crate) fn dropped(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.attach_paths(paths, |found, _| found, cx);
    }

    /// Attaches the files that were copied in the Finder or a file manager
    /// and pasted, as a drop of them. On a Mac a TIFF among those for a
    /// conversation goes as a PNG, as a pasted one does, since the yard draws
    /// no TIFF.
    fn paste_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        self.attach_paths(paths, crate::clipboard::file, cx);
        #[cfg(not(target_os = "macos"))]
        self.dropped(paths, cx);
    }

    /// Attaches the files at `paths`, each as `goes` makes of it by the yard's
    /// cap, off the window's thread. A card's note takes them as they are.
    fn attach_paths(
        &mut self,
        paths: &[PathBuf],
        goes: fn(Found, Option<u64>) -> Found,
        cx: &mut Context<Self>,
    ) {
        if self.card().is_some() {
            return self.dropped_on_card(paths, cx);
        }
        let Some((with, _)) = self.open() else {
            return;
        };
        let paths = paths.to_vec();
        let existing = self.drafts.attachments(&with).len();
        self.ask(
            cx,
            move |client, _| {
                let settings = client.settings().ok();
                let cap = settings.as_ref().map(|settings| settings.blob_cap());
                let max = settings
                    .map(|settings| settings.files_cap())
                    .unwrap_or(api::FILES_MAX);
                let mut at = existing;
                let mut found = Vec::new();
                for path in &paths {
                    let unpacked = draft::dropped(path, cap, max, at);
                    at += unpacked.len();
                    found.extend(unpacked.into_iter().map(|found| goes(found, cap)));
                }
                found
            },
            move |this, found, cx| {
                for found in found {
                    this.attach(&with, found, cx);
                }
            },
        );
    }

    /// Attaches the files that were dropped on the open card to its note,
    /// in the order they came: a note takes files as a conversation does.
    /// A secret, a run, or a taken-back ask takes no note, so a drop on
    /// its card attaches nothing, and says so. They are read off the
    /// window's thread, and one that cannot go only as far as it takes to
    /// say so.
    pub(crate) fn dropped_on_card(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let Some((bead, ask)) = self.card() else {
            return;
        };
        let model = self.model.as_ref();
        if model.is_some_and(|m| m.secret(&bead, ask).is_some()) {
            return self.notice(
                "a secret ask takes no note: the file was not attached".into(),
                cx,
            );
        }
        if model.is_some_and(|m| m.run(&bead, ask).is_some()) {
            return self.notice(
                "a run ask takes no note: the file was not attached".into(),
                cx,
            );
        }
        if model.is_some_and(|m| m.taken_back(&bead, ask)) {
            return self.notice(
                "an ask taken back takes no note: the file was not attached".into(),
                cx,
            );
        }
        let paths = paths.to_vec();
        let existing = self.card_files(&bead, ask).len();
        self.ask(
            cx,
            move |client, _| {
                let settings = client.settings().ok();
                let cap = settings.as_ref().map(|settings| settings.blob_cap());
                let max = settings
                    .map(|settings| settings.files_cap())
                    .unwrap_or(api::FILES_MAX);
                let mut at = existing;
                let mut found = Vec::new();
                for path in &paths {
                    let unpacked = draft::dropped_note(path, cap, max, at);
                    at += unpacked.len();
                    found.extend(unpacked);
                }
                found
            },
            move |this, found, cx| {
                for found in found {
                    this.attach_file(&bead, ask, found, cx);
                }
            },
        );
    }

    /// Attaches what was dropped on the open card to its note, after what
    /// is there. A file is drawn by its name: footplate shows no preview
    /// of one.
    pub(crate) fn attach_file(
        &mut self,
        bead: &str,
        ask: u64,
        found: Found,
        cx: &mut Context<Self>,
    ) -> u64 {
        let id = self.drafts.next_id();
        self.note_files
            .entry((bead.to_string(), ask))
            .or_default()
            .push(Attachment {
                id,
                name: found.name,
                bytes: found.bytes,
                size: found.size,
                refused: found.refused,
            });
        cx.notify();
        id
    }

    /// Takes an attachment off its draft or its card's note.
    pub(crate) fn remove(&mut self, id: u64, cx: &mut Context<Self>) {
        self.drafts.remove(id);
        for files in self.note_files.values_mut() {
            files.retain(|a| a.id != id);
        }
        self.thumbs.remove(&id);
        cx.notify();
    }

    /// Backspace in the empty line takes the last attachment off the
    /// draft, or off the open card's note.
    pub(crate) fn remove_last(&mut self, cx: &mut Context<Self>) {
        if let Some((bead, ask)) = self.card()
            && let Some(files) = self.note_files.get_mut(&(bead, ask))
            && let Some(file) = files.pop()
        {
            self.thumbs.remove(&file.id);
            cx.notify();
            return;
        }
        let Some((with, _)) = self.open() else {
            return;
        };
        if let Some(id) = self.drafts.remove_last(&with) {
            self.thumbs.remove(&id);
            cx.notify();
        }
    }

    /// Opens the bead a mail names: in the sidebar beside the reading
    /// pane, which stays as it was, or full width where the window holds
    /// no sidebar beside it.
    pub(crate) fn open_bead(&mut self, bead: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.home_open
            && !drawer_fits(window.viewport_size().width, f32::from(self.settings.rem()))
        {
            return self.select(Selected::Bead(bead), window, cx);
        }
        self.show_bead_sidebar(bead, window, cx);
    }

    /// Work and a line's list show the sidebar first, also where it has to
    /// stand over a narrow pane. A press on the bead it shows shuts it.
    pub(super) fn toggle_bead_sidebar(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drawer.as_deref() == Some(id) {
            self.drawer = None;
            return cx.notify();
        }
        self.show_bead_sidebar(id.to_owned(), window, cx);
    }

    fn show_bead_sidebar(&mut self, bead: String, window: &mut Window, cx: &mut Context<Self>) {
        // Another bead than the one the sidebar shows starts at its top; the
        // same one stays where it stood. One panel stands at the right: a
        // context drawer and a depot's settings shut with it.
        if self.drawer.as_ref() != Some(&bead) {
            self.reset_inspector();
        }
        if self.home_open || self.line_list_open() {
            window.focus(&self.focus, cx);
        }
        self.screen_open = None;
        self.depot_panel = None;
        self.drawer = Some(bead.clone());
        self.context = None;
        self.change(cx, |m| {
            m.shut_context();
            m.read_bead(&bead)
        });
    }

    /// Shows the run ask's carried texts behind the yard's sentences, or
    /// hides them again: the tap of its card.
    pub(crate) fn texts_for(&mut self, bead: String, ask: u64, cx: &mut Context<Self>) {
        self.change(cx, |m| {
            m.toggle_texts(&bead, ask);
            Vec::new()
        });
    }

    /// Clicks a thumbnail: the image shows full size over the window,
    /// from the bytes the window holds, or the line while they are not
    /// there yet. Over one already shown the second shows instead, and
    /// the focus still goes back where the first found it. While one
    /// shows, the window holds the keys: nothing typed goes to a line
    /// that is not in view. `name` is the one its file was sent with, for
    /// a save.
    pub(crate) fn open_image(
        &mut self,
        hash: String,
        bytes: u64,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let back = self
            .image_open
            .take()
            .and_then(|open| open.back)
            .or_else(|| window.focused(cx));
        self.image_open = Some(ImageOpen {
            hash,
            bytes,
            name,
            said: String::new(),
            back,
        });
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Shuts the image shown over the window, and the focus goes back
    /// where it was before it opened. Shutting none shuts nothing: the
    /// × stands on the backdrop, and its click shuts through both.
    pub(crate) fn shut_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.image_open.take() {
            match open.back {
                Some(back) => window.focus(&back, cx),
                None => window.focus(&self.focus.clone(), cx),
            }
        }
        cx.notify();
    }

    /// The image open over the window: the dark backdrop, the image
    /// scaled down to fit it with a margin, and in a corner the Save
    /// control and the ×. A click outside the image or on the × shuts it,
    /// as Esc does; a click on the image shuts nothing, and a right
    /// press on it opens the menu that saves it. Drawn from the bytes the
    /// window holds, with no second fetch; while they are not there
    /// yet the line, as the thumbnail shows it, and no Save, which has
    /// nothing to write. What a save said stands at the foot, since the
    /// panes the window's notice is drawn in are under the backdrop.
    pub(crate) fn image_layer(
        &self,
        open: &ImageOpen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = Palette::now(window, cx);
        let saveable = matches!(self.images.get(&open.hash), Some(Picture::Here(_)));
        let hash = open.hash.clone();
        let shown = match self.images.get(&open.hash) {
            Some(Picture::Here(image)) => {
                // The box the image draws in: its own size, a pixel of it to
                // a pixel of the screen, scaled down to fit the window minus
                // the margin, the shape kept.
                // The element's own sizing caps each side apart, and
                // where one side binds the box would outgrow the image:
                // a click there must shut. While the bytes are not
                // drawn yet the caps stand in.
                let fit = image
                    .clone()
                    .use_render_image(window, cx)
                    .filter(|rendered| rendered.frame_count() > 0)
                    .map(|rendered| rendered.size(0))
                    .map(|size| {
                        let margin = f32::from(window.rem_size()) * IMAGE_MARGIN;
                        let avail = window.viewport_size();
                        picture_size(
                            (i32::from(size.width) as f32, i32::from(size.height) as f32),
                            window.scale_factor(),
                            (
                                f32::from(avail.width) - 2. * margin,
                                f32::from(avail.height) - 2. * margin,
                            ),
                        )
                    })
                    .filter(|(w, h)| *w > 0. && *h > 0.);
                let mut shown = img(image.clone()).object_fit(ObjectFit::ScaleDown);
                match fit {
                    Some((w, h)) => shown = shown.w(px(w)).h(px(h)),
                    None => shown = shown.max_w_full().max_h_full(),
                }
                shown
                    .rounded(px(RADIUS_CARD))
                    .debug_selector({
                        let hash = hash.clone();
                        move || format!("image shown {hash}")
                    })
                    .with_fallback(move || {
                        div()
                            .text_size(rems(TYPE_BODY))
                            .child("an image footplate cannot draw".to_string())
                            .into_any_element()
                    })
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .on_mouse_down(MouseButton::Right, {
                        let (hash, name) = (hash.clone(), open.name.clone());
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_picture_menu(hash.clone(), name.clone(), event.position, cx)
                        })
                    })
                    .into_any_element()
            }
            Some(Picture::Not { why, .. }) => {
                let why = why.clone();
                div()
                    .id(SharedString::from(format!("image line {hash}")))
                    .text_size(rems(TYPE_BODY))
                    .debug_selector(move || format!("image line {hash}"))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .map(|el| floating(el, Level::Pop, palette).p_3())
                    .child(why)
                    .into_any_element()
            }
            Some(Picture::Asked) | None => div()
                .id(SharedString::from(format!("image line {hash}")))
                .text_size(rems(TYPE_BODY))
                .debug_selector(move || format!("image line {hash}"))
                .on_click(|_, _, cx| cx.stop_propagation())
                .map(|el| floating(el, Level::Pop, palette).p_3())
                .child(format!("image, {}…", model::size(open.bytes)))
                .into_any_element(),
        };
        div()
            .id("image overlay")
            .debug_selector(|| "image overlay".to_string())
            // A click outside the image shuts it and is no click on what
            // stands under it.
            .block_mouse_except_scroll()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .right(px(0.))
            .bottom(px(0.))
            .bg(gpui::rgba(0x000000cc))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, window, cx| this.shut_image(window, cx)))
            .child(shown)
            // Its two acts stand over the picture or the shade on a ground of
            // their own, so that they read on either.
            .child(
                floating(div(), Level::Pop, palette)
                    .id("image acts")
                    .absolute()
                    .top(rems(0.75))
                    .right(rems(0.75))
                    .p_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .when(saveable, |row| {
                        let (hash, name) = (open.hash.clone(), open.name.clone());
                        row.child(
                            ui::tipped(
                                button_plain("image save", "Save"),
                                "image save",
                                commands::tip(Id::SavePicture),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.save_picture(&hash, &name, cx)
                                },
                            )),
                        )
                    })
                    .child(
                        button_symbol(
                            "image close",
                            IconName::Close,
                            tip_of("Close", Some(spell("escape", MAC))),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.shut_image(window, cx)
                        })),
                    ),
            )
            .when(!open.said.is_empty(), |overlay| {
                overlay.child(
                    div()
                        .absolute()
                        .bottom(rems(1.))
                        .left(px(0.))
                        .right(px(0.))
                        .px_4()
                        .flex()
                        .justify_center()
                        .child(
                            floating(div(), Level::Pop, palette)
                                .p_3()
                                .id("image said")
                                .debug_selector(|| "image said".to_string())
                                .text_size(rems(TYPE_BODY))
                                .child(open.said.clone()),
                        ),
                )
            })
    }

    /// A right press on a picture: the menu that offers to save it stands
    /// where the pointer is. One menu at a time; a press on another picture
    /// moves it.
    pub(crate) fn open_picture_menu(
        &mut self,
        hash: String,
        name: String,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let menu = PictureMenu { hash, name, at };
        // The one place of the window's menus holds it: whatever stood there
        // is gone, and the frame builds it (`sync_menus`).
        self.providers_menu = Some(menu.key());
        self.picture_menu = Some(menu);
        cx.notify();
    }

    /// Shuts the picture's menu, whatever shut it.
    pub(crate) fn shut_picture_menu(&mut self, cx: &mut Context<Self>) {
        if self
            .picture_menu
            .take()
            .is_some_and(|menu| self.providers_menu.as_ref() == Some(&menu.key()))
        {
            self.providers_menu = None;
        }
        cx.notify();
    }

    /// The letter `seq` of what the pane or the column shows, for its menu.
    fn letter(&self, seq: u64) -> Option<Entry> {
        let model = self.model.as_ref()?;
        if model.thread().is_none() {
            return model.yard_mail().into_iter().find(|entry| entry.seq == seq);
        }
        let seen = self.mail_seen.borrow();
        let rows = &seen.as_ref()?.rows;
        let row = rows.row_of_key((seq, MailPart::Body))?;
        let (k, _) = rows.at(row)?;
        Some(model.entry(rows, k, &model.entry_context())).filter(|entry| entry.seq == seq)
    }

    /// What a right press on the letter `seq` offers: the words selected in
    /// it first, where some are; the letter whole; Reply, where one is offered;
    /// and the two thumbs of another's, where the yard takes them, as its own row has them.
    pub(crate) fn letter_menu_entries(&self, seq: u64) -> Option<Vec<MenuEntry>> {
        let entry = self.letter(seq)?;
        let given = self.model.as_ref().and_then(|m| m.own_reaction(seq));
        let reacts = !entry.mine
            && !entry.pending
            && self.model.as_ref().is_some_and(|m| !m.react_too_old());
        let item =
            |word: &str, label: String, separated: bool, act: super::agents::MenuAct| MenuEntry {
                selector: format!("letter {seq} menu {word}"),
                label,
                separated,
                danger: false,
                disabled: false,
                act,
                more: super::agents::MenuMore::default(),
            };
        let mut entries = Vec::new();
        if let Some(words) = self.menu_words.clone() {
            entries.push(item(
                "words",
                "Copy".to_string(),
                false,
                Box::new(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(words.clone()))
                }),
            ));
        }
        let text = entry.text.clone();
        entries.push(item(
            "copy",
            "Copy Message".to_string(),
            false,
            Box::new(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
            }),
        ));
        if let Some(letter) = self.answerable(&entry) {
            entries.push(item(
                "reply",
                "Reply".to_string(),
                false,
                Box::new(move |this, window, cx| this.reply(letter.clone(), window, cx)),
            ));
        }
        if reacts {
            for (n, (word, emoji, label)) in THUMBS.into_iter().enumerate() {
                let label = match given.as_deref() == Some(emoji) {
                    true => format!("Take Back {label}"),
                    false => label.to_string(),
                };
                entries.push(item(
                    word,
                    label,
                    n == 0,
                    Box::new(move |this, _, cx| this.react(seq, emoji, cx)),
                ));
            }
        }
        Some(entries)
    }

    /// What a page's or a file's row says of a web view that another address
    /// would mend, and the way to set it. `said` and `act` name the two.
    fn view_mended(said: String, act: String, words: &'static str, palette: Palette) -> Div {
        div()
            .max_w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .max_w_full()
                    .text_color(palette.faint)
                    .debug_selector(move || said)
                    .child(words),
            )
            .child(
                // Its words, not its room, in line with the row's where it
                // stands on a line of its own.
                div()
                    .ml(px(-8.))
                    .child(in_row(button_plain(act, "Set Web Address…")).on_click(
                        |_, window, cx| window.dispatch_action(Box::new(super::OpenConnection), cx),
                    )),
            )
    }

    /// Saves the picture `hash` into the Downloads folder, under the name
    /// its file was sent with, else under its hash, and never over a file
    /// that stands there: a taken name is numbered. The bytes are those the
    /// window holds, written off its thread. What came of it is the
    /// window's notice, and the line the full-size view of that picture
    /// draws, which covers the panes the notice stands in.
    pub(crate) fn save_picture(&mut self, hash: &str, name: &str, cx: &mut Context<Self>) {
        let Some(Picture::Here(image)) = self.images.get(hash) else {
            let short = hash.get(..8).unwrap_or(hash);
            return self.said(
                hash,
                Err(format!("not saved: image {short} is not here to save")),
                cx,
            );
        };
        let Some(dir) = self.means.downloads.clone() else {
            return self.said(
                hash,
                Err("not saved: this machine names no Downloads folder".to_string()),
                cx,
            );
        };
        let image = image.clone();
        let name = save::file_name(name, hash, save::extension(image.format.mime_type()));
        let hash = hash.to_string();
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn({
                    let dir = dir.clone();
                    async move { save::write(&dir, &name, &image.bytes) }
                })
                .await;
            this.update(cx, |this, cx| match saved {
                Ok(path) => this.said(&hash, Ok(format!("Saved to {}", path.display())), cx),
                Err(err) => this.said(
                    &hash,
                    Err(format!("not saved to {}: {err}", dir.display())),
                    cx,
                ),
            })
            .ok();
        })
        .detach();
    }

    /// Saves the file `file` of a mail or a note into the Downloads folder,
    /// under the name it was sent with, else under its hash with its type's
    /// extension, and never over a file that stands there: a taken name is
    /// numbered. The bytes are asked of the yard, as a mail's images are, so
    /// the save goes on every way the window reaches a yard, the edge too,
    /// with or without a web view; they are written off the window's
    /// thread. What came of it is the window's notice.
    ///
    /// With `open` the system opens the file once it is written: a film in
    /// its player, or a mail's document or picture (`save::opens`), and that
    /// one only where its bytes are what its type says. The name picks the
    /// program the system starts, so a film's that does not end in `.mp4`
    /// gives way to the hash. The fetch of a file that may be opened and where
    /// it went are kept in `copies`, but not those of a Save under another
    /// ending, or of other bytes, which Play and Open must not open.
    pub(crate) fn save_file(&mut self, file: &BlobRef, open: bool, cx: &mut Context<Self>) {
        let Some(dir) = self.means.downloads.clone() else {
            return self.notice(
                "not saved: this machine names no Downloads folder".to_string(),
                cx,
            );
        };
        let ext = save::extension(&file.kind);
        let mut name = save::file_name(&file.name, &file.hash, ext);
        let film = model::is_film(file);
        if open && film && !save::is_mp4(Path::new(&name)) {
            name = save::file_name("", &file.hash, ext);
        }
        let opens = match film {
            true => save::is_mp4(Path::new(&name)),
            false => save::opens(&file.kind, &name),
        };
        let copy = opens.then(|| file.hash.clone());
        let kind = file.kind.clone();
        if let Some(hash) = &copy {
            self.copies.insert(hash.clone(), SavedCopy::Fetching);
            cx.notify();
        }
        self.ask(
            cx,
            {
                let hash = file.hash.clone();
                move |client, _| client.blob(&hash)
            },
            move |this, answer, cx| {
                let bytes = match answer {
                    Ok(Some(bytes)) => bytes,
                    Ok(None) => {
                        return this.not_saved(copy, "the yard no longer holds this file", cx);
                    }
                    Err(err) => return this.not_saved(copy, err, cx),
                };
                let held = film || save::holds(&kind, &bytes);
                cx.spawn(async move |this, cx| {
                    let saved = cx
                        .background_executor()
                        .spawn({
                            let dir = dir.clone();
                            async move { save::write(&dir, &name, &bytes) }
                        })
                        .await;
                    this.update(cx, |this, cx| match saved {
                        Ok(path) => {
                            if !held {
                                match open {
                                    true => this.notice(not_opened(&path), cx),
                                    false => this.done(saved_to(&path), cx),
                                }
                                if let Some(hash) = copy {
                                    this.copies.insert(hash, SavedCopy::NotOpened(path));
                                }
                                return;
                            }
                            this.done(saved_to(&path), cx);
                            if let Some(hash) = copy {
                                if open {
                                    this.open_copy(&path, cx);
                                }
                                this.copies.insert(hash, SavedCopy::Saved(path));
                            }
                        }
                        Err(err) => this.not_saved(copy, err, cx),
                    })
                    .ok();
                })
                .detach();
            },
        );
    }

    /// Says why a file was not saved, and has its row offer Play or Open again.
    fn not_saved(
        &mut self,
        copy: Option<String>,
        why: impl std::fmt::Display,
        cx: &mut Context<Self>,
    ) {
        self.forget_copy(copy);
        self.notice(format!("not saved: {why}"), cx);
    }

    /// Drops what `copies` holds of the file `copy`, where it is one that Play
    /// or Open could open.
    fn forget_copy(&mut self, copy: Option<String>) {
        if let Some(hash) = copy {
            self.copies.remove(&hash);
        }
    }

    /// Opens a film or a mail's file: the copy that was saved of it, while a
    /// file stands there, else one saved now. A press while it is fetched
    /// does nothing.
    fn open_file(&mut self, file: &BlobRef, cx: &mut Context<Self>) {
        match self.copies.get(&file.hash) {
            Some(SavedCopy::Fetching) => {}
            Some(SavedCopy::Saved(path)) if path.is_file() => self.open_copy(path, cx),
            Some(SavedCopy::NotOpened(path)) if path.is_file() => self.notice(not_opened(path), cx),
            _ => self.save_file(file, true, cx),
        }
    }

    /// Hands the saved copy at `path` to the system, which opens it in the
    /// program it has for its name.
    fn open_copy(&self, path: &Path, cx: &mut App) {
        (self.means.open)(&save::file_url(&path.to_string_lossy(), cfg!(windows)), cx);
    }

    /// Play on a film's row, which stands whatever the web view says, as
    /// Save does, and for the same hashes; none on any other file's.
    fn play_link(
        &self,
        file: &BlobRef,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !model::is_film(file) {
            return None;
        }
        self.copy_link("play", "Play", file, palette, cx)
    }

    /// Open on the row of a mail's file, where the type and the name together
    /// say that it is a document or a picture that runs nothing
    /// (`save::opens`); none on any other, which has Save alone. The name is
    /// the one the file is saved under, so a path the sender put in it is gone
    /// before it is judged.
    fn open_link(
        &self,
        file: &BlobRef,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let name = save::file_name(&file.name, &file.hash, save::extension(&file.kind));
        if !save::opens(&file.kind, &name) {
            return None;
        }
        self.copy_link("open", "Open", file, palette, cx)
    }

    /// The link `word` that has the system open a saved copy of `file`, or
    /// that it is being fetched; none for a hash that is no hex, which names
    /// no file of the yard's.
    fn copy_link(
        &self,
        what: &str,
        word: &'static str,
        file: &BlobRef,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !names_a_blob(&file.hash) {
            return None;
        }
        let id = format!("file {what} {}", file.hash);
        if self.copies.get(&file.hash) == Some(&SavedCopy::Fetching) {
            return Some(
                kit_link(id, "Fetching…")
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .cursor_default(),
            );
        }
        let file = file.clone();
        Some(
            kit_link(id, word)
                .text_size(rems(TYPE_BODY))
                .on_click(cx.listener(move |this, _, _, cx| this.open_file(&file, cx))),
        )
    }

    /// Save on a page's or a file's row, which takes the file's bytes from
    /// the yard and so stands whatever the web view says; none for a hash
    /// that is no hex, which names no file of the yard's.
    fn save_link(
        &self,
        what: &str,
        file: &BlobRef,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let hash = &file.hash;
        if !names_a_blob(hash) {
            return None;
        }
        let file = file.clone();
        Some(
            kit_link(format!("{what} save {hash}"), "Save")
                .text_size(rems(TYPE_BODY))
                .on_click(cx.listener(move |this, _, _, cx| this.save_file(&file, false, cx))),
        )
    }

    /// Says what a save of the picture `hash` came to: as the window's
    /// notice, and in the view that shows that picture full size, if one
    /// does.
    fn said(&mut self, hash: &str, line: Result<String, String>, cx: &mut Context<Self>) {
        if let Some(open) = self.image_open.as_mut().filter(|open| open.hash == hash) {
            open.said = match &line {
                Ok(text) | Err(text) => text.clone(),
            };
        }
        match line {
            Ok(text) => self.done(text, cx),
            Err(text) => self.notice(text, cx),
        }
    }

    /// A file of a mail that is no picture ([`Footplate::picture_tile`] draws
    /// those): the line that says why the yard did not take it, as a note's is
    /// drawn (`picture`), and a page or any other file as a row with its size, Play where it is a film, Open where the system
    /// may be asked to open it (`open_link`), and Save. No web view is in it:
    /// the view serves a mail's file to nobody but the person it acts as, in a
    /// browser signed in to it, and this window cannot tell whether the browser
    /// is, so an address of the view could answer "not found".
    fn mail_file(
        &self,
        file: &BlobRef,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if !file.not_taken.is_empty() {
            return self
                .picture(file, false, false, palette, cx)
                .into_any_element();
        }
        let what = match model::is_page(file) {
            true => "page",
            false => "file",
        };
        let label = match file.name.is_empty() {
            false => format!("{}, {}", file.name, model::size(file.bytes)),
            true => format!("{what}, {}", model::size(file.bytes)),
        };
        let hash = file.hash.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_size(rems(TYPE_BODY))
            .debug_selector(move || format!("{what} row {hash}"))
            .child(div().text_color(palette.faint).child(label))
            .children(self.play_link(file, palette, cx))
            .children(self.open_link(file, palette, cx))
            .children(self.save_link(what, file, cx))
            .into_any_element()
    }

    /// A file of a note, an ask or a hook delivery: an image, a page's row,
    /// a file's row, or the line that says why there is none. A click on the
    /// image shows it full size over the window, from the bytes the window
    /// holds; `note` says its page carries run beside Open. Where `quiet`, a
    /// page's or a file's row keeps its label without the web view sentence,
    /// which the note says once under its files.
    pub(crate) fn picture(
        &self,
        file: &BlobRef,
        note: bool,
        quiet: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let line = move |text: String| {
            div()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child(text)
        };
        if !file.not_taken.is_empty() {
            let name = file.name.clone();
            return line(model::not_taken(file))
                .debug_selector(move || format!("not taken {name}"))
                .into_any_element();
        }
        if model::is_page(file) {
            return self
                .page_row(file, note, quiet, palette, cx)
                .into_any_element();
        }
        if !model::is_image(file) {
            return self.file_row(file, quiet, palette, cx).into_any_element();
        }
        match self.images.get(&file.hash) {
            Some(Picture::Here(image)) => {
                let shown = Thumb {
                    image: image.clone(),
                    frame: (
                        IMAGE_WIDTH.min(self.letters_room.get() * BUBBLE),
                        IMAGE_HEIGHT,
                    ),
                    palette,
                };
                // As wide as the picture, so that a press beside it is not
                // on it.
                let thumb = div().max_w_full().child(shown);
                div()
                    .flex()
                    .child(self.opens_picture(thumb, file, cx))
                    .into_any_element()
            }
            Some(Picture::Not { why, .. }) => line(why.clone()).into_any_element(),
            Some(Picture::Asked) | None => self
                .opens_picture(
                    div().h(px(IMAGE_HEIGHT)).child(line(picture_coming(file))),
                    file,
                    cx,
                )
                .into_any_element(),
        }
    }

    /// The presses of a picture small in the window, on `el`, which draws it
    /// or says that it is on its way. A click shows it full size over the
    /// window, from the bytes the window holds: no second fetch, and no
    /// browser. While the bytes are not there yet a click opens the overlay
    /// all the same, with a line in the picture's place, and the picture shows
    /// when they come. The press takes no focus: the window holds the keys once
    /// it shows, and the focus goes back where the click found it when it
    /// shuts. A right press on a picture that is here opens the menu that
    /// saves it, and takes no focus either; it is no click, so it opens
    /// nothing full size.
    fn opens_picture<E: Element + InteractiveElement + Styled>(
        &self,
        el: E,
        file: &BlobRef,
        cx: &mut Context<Self>,
    ) -> Stateful<E> {
        let (hash, bytes, name) = (file.hash.clone(), file.bytes, file.name.clone());
        let here = matches!(self.images.get(&file.hash), Some(Picture::Here(_)));
        el.id(SharedString::from(format!("image open {hash}")))
            .debug_selector({
                let hash = hash.clone();
                move || format!("image open {hash}")
            })
            .active(|style| style.opacity(0.8))
            .tooltip(|window, cx| Tooltip::new("Open").build(window, cx))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .when(here, |el| {
                let (hash, name) = (hash.clone(), name.clone());
                el.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        window.prevent_default();
                        // The press is the picture's, not the letter's round
                        // it.
                        cx.stop_propagation();
                        this.open_picture_menu(hash.clone(), name.clone(), event.position, cx)
                    }),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_image(hash.clone(), bytes, name.clone(), window, cx)
            }))
    }

    /// A picture of a mail, in a square tile of the one size: whole inside it,
    /// never cropped nor stretched nor larger than its own size, on the side
    /// ground, or the window's in the person's own bubble (`mine`), whose own
    /// ground the side one is in the light look. The tile stands before its
    /// picture does, and where footplate cannot draw it. One the yard did not
    /// give has its line in the tile's place.
    fn picture_tile(
        &self,
        file: &BlobRef,
        mine: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let said = move |text: String| {
            div()
                .text_size(rems(TYPE_META))
                .text_center()
                .text_color(palette.faint)
                .child(text)
        };
        let tile = div()
            .flex_none()
            .size(px(PICTURE_TILE))
            .p(px(PICTURE_TILE_PAD))
            .rounded(px(RADIUS_CONTROL))
            .bg(match mine {
                true => palette.ground,
                false => palette.side,
            })
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center();
        let tile = match self.images.get(&file.hash) {
            Some(Picture::Not { why, .. }) => tile.child(said(why.clone())),
            Some(Picture::Here(image)) => tile.child(
                img(image.clone())
                    .size_full()
                    .object_fit(ObjectFit::ScaleDown)
                    .with_fallback(move || {
                        said("an image footplate cannot draw".to_string()).into_any_element()
                    }),
            ),
            Some(Picture::Asked) | None => tile.child(said(picture_coming(file))),
        };
        self.opens_picture(tile, file, cx).into_any_element()
    }

    /// The files of a mail: its pictures first, as a row of tiles that wraps
    /// where the letter has no room for one more, then each other file, and
    /// each picture the yard did not take, on a line of its own.
    fn mail_files(
        &self,
        files: &[BlobRef],
        mine: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (pictures, others): (Vec<&BlobRef>, Vec<&BlobRef>) = files
            .iter()
            .partition(|file| file.not_taken.is_empty() && model::is_image(file));
        let mut out = Vec::new();
        if !pictures.is_empty() {
            let tiles: Vec<AnyElement> = pictures
                .into_iter()
                .map(|file| self.picture_tile(file, mine, palette, cx))
                .collect();
            out.push(
                div()
                    .pt_1()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(tiles)
                    .into_any_element(),
            );
        }
        for file in others {
            out.push(
                div()
                    .pt_1()
                    .child(self.mail_file(file, palette, cx))
                    .into_any_element(),
            );
        }
        out
    }

    /// A page of a note: a row with its size, and Open
    /// in the browser, through the yard's web view, with run beside it
    /// for a note's, through the run base, and Save, which takes the
    /// bytes from the yard and so stands whatever the view says, but
    /// while it is asked. Where the yard has no view
    /// the row says it is not set, with the way to set it; where the
    /// view does not answer the row says how to start it instead of
    /// opening nowhere; where it answers a login the browser cannot pass
    /// the row says it is behind one, and that the yard's browser address
    /// is what to save; where the sandbox origin does not answer the row
    /// says so beside Open. Without `note` the row has no run. Where
    /// `quiet`, the row keeps its label (and run) without the view
    /// sentence, which the note says once under its files.
    pub(crate) fn page_row(
        &self,
        file: &BlobRef,
        note: bool,
        quiet: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.rows_shown.set(true);
        let hash = file.hash.clone();
        let save = self.save_link("page", file, cx);
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_size(rems(TYPE_BODY))
            .debug_selector({
                let hash = hash.clone();
                move || format!("page row {hash}")
            });
        let label = div()
            .text_color(palette.faint)
            .child(format!("page, {}", model::size(file.bytes)));
        let Some(base) = self.view_base() else {
            let row = row.child(label).children(save).when(!quiet, |row| {
                row.child(Self::view_mended(
                    format!("page unset {hash}"),
                    format!("page address {hash}"),
                    VIEW_UNSET,
                    palette,
                ))
            });
            // A note's page can still run through an explicitly set run
            // base when this yard has no web view. The run base is a
            // separate address; only Open needs the web view.
            if !note {
                return row.into_any_element();
            }
            return match (self.run_address(), self.run_up_now()) {
                (Some(base), Some(Reach::Up)) => {
                    let Some(url) = base.page_url(&file.hash) else {
                        return row.into_any_element();
                    };
                    let run = self.means.open.clone();
                    row.child(
                        kit_link(format!("page run {hash}"), "Run")
                            .text_size(rems(TYPE_BODY))
                            .on_click(move |_, _, cx| (run)(&url, cx)),
                    )
                    .into_any_element()
                }
                (_, Some(Reach::Down | Reach::Refused)) => row
                    .child(
                        div()
                            .text_color(palette.faint)
                            .debug_selector(move || format!("page run down {hash}"))
                            .child(
                                "Run is not reached: update the yard's yardr, or set the run base",
                            ),
                    )
                    .into_any_element(),
                _ => row.into_any_element(),
            };
        };
        match self.view_up_now() {
            Some(Reach::Up) => {
                // The probe answered at this address, so it parses: the
                // same reading, not another. A hash that is no hex names
                // no page, and the row has no Open.
                let Some(url) = Address::parse_view(&base)
                    .expect("the web view answered at this address")
                    .page_url(&file.hash)
                else {
                    return row.child(label).into_any_element();
                };
                let open = self.means.open.clone();
                let row = row
                    .child(label)
                    .child(
                        kit_link(format!("page open {hash}"), "Open")
                            .text_size(rems(TYPE_BODY))
                            .on_click(move |_, _, cx| (open)(&url, cx)),
                    )
                    .children(save);
                if !note {
                    return row.into_any_element();
                }
                // Run beside Open, through the run base: the same
                // reading, not another. A hash that is no hex runs
                // nothing, and the row has no run; where the origin
                // does not answer the row says so beside Open, and
                // while it is asked the row is Open alone.
                match (self.run_address(), self.run_up_now()) {
                    (Some(base), Some(Reach::Up)) => {
                        let Some(url) = base.page_url(&file.hash) else {
                            return row.into_any_element();
                        };
                        let run = self.means.open.clone();
                        row.child(
                            kit_link(format!("page run {hash}"), "Run")
                                .text_size(rems(TYPE_BODY))
                                .on_click(move |_, _, cx| (run)(&url, cx)),
                        )
                        .into_any_element()
                    }
                    (_, Some(Reach::Down | Reach::Refused)) => row
                        .child(
                            div()
                                .text_color(palette.faint)
                                .debug_selector(move || format!("page run down {hash}"))
                                .child("Run is not reached: update the yard's yardr, or set the run base"),
                        )
                        .into_any_element(),
                    _ => row.into_any_element(),
                }
            }
            Some(Reach::Refused) => row
                .child(label)
                .children(save)
                .when(!quiet, |row| {
                    row.child(Self::view_mended(
                        format!("page refused {hash}"),
                        format!("page address {hash}"),
                        VIEW_REFUSED,
                        palette,
                    ))
                })
                .into_any_element(),
            Some(Reach::Down) => row
                .child(label)
                .children(save)
                .when(!quiet, |row| {
                    row.child(self.view_starts(format!("page start {hash}"), palette, cx))
                })
                .into_any_element(),
            None => row
                .child(
                    div()
                        .text_color(palette.faint)
                        .child(format!("page, {}…", model::size(file.bytes))),
                )
                .into_any_element(),
        }
    }

    /// A file of a note, neither an image nor a page: a row
    /// with its name and its size, Play where it is a film, Open in the
    /// browser, through the yard's web view, under the name the browser
    /// saves it as, and Save. Play and Save take the bytes from the yard and
    /// so stand in every state of the view, also while it is asked. Where the
    /// yard has no view the row says it is not set, with the way to set
    /// it; where the view does not answer the row says how to start it
    /// instead of opening nowhere, and where it answers a login the browser
    /// cannot pass, that it is behind one. Never run: only a page runs.
    /// Where `quiet`, the row keeps its label without the view sentence,
    /// which the note says once under its files.
    pub(crate) fn file_row(
        &self,
        file: &BlobRef,
        quiet: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.rows_shown.set(true);
        let hash = file.hash.clone();
        let play = self.play_link(file, palette, cx);
        let save = self.save_link("file", file, cx);
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_size(rems(TYPE_BODY))
            .debug_selector({
                let hash = hash.clone();
                move || format!("file row {hash}")
            });
        let label = match file.name.is_empty() {
            false => format!("{}, {}", file.name, model::size(file.bytes)),
            true => format!("file, {}", model::size(file.bytes)),
        };
        let label = div().text_color(palette.faint).child(label);
        let Some(base) = self.view_base() else {
            return row
                .child(label)
                .children(play)
                .children(save)
                .when(!quiet, |row| {
                    row.child(Self::view_mended(
                        format!("file unset {hash}"),
                        format!("file address {hash}"),
                        VIEW_UNSET,
                        palette,
                    ))
                })
                .into_any_element();
        };
        match self.view_up_now() {
            Some(Reach::Up) => {
                // The probe answered at this address, so it parses: the
                // same reading, not another. A hash that is no hex names
                // no file, and the row has no Open.
                let Some(url) = Address::parse_view(&base)
                    .expect("the web view answered at this address")
                    .file_url(&file.hash, &file.name)
                else {
                    return row.child(label).into_any_element();
                };
                let open = self.means.open.clone();
                row.child(label)
                    .children(play)
                    .child(
                        kit_link(format!("file open {hash}"), "Open")
                            .text_size(rems(TYPE_BODY))
                            .on_click(move |_, _, cx| (open)(&url, cx)),
                    )
                    .children(save)
                    .into_any_element()
            }
            Some(Reach::Refused) => row
                .child(label)
                .children(play)
                .children(save)
                .when(!quiet, |row| {
                    row.child(Self::view_mended(
                        format!("file refused {hash}"),
                        format!("file address {hash}"),
                        VIEW_REFUSED,
                        palette,
                    ))
                })
                .into_any_element(),
            Some(Reach::Down) => row
                .child(label)
                .children(play)
                .children(save)
                .when(!quiet, |row| {
                    row.child(self.view_starts(format!("file start {hash}"), palette, cx))
                })
                .into_any_element(),
            None => {
                let pending = match file.name.is_empty() {
                    false => format!("{}, {}…", file.name, model::size(file.bytes)),
                    true => format!("file, {}…", model::size(file.bytes)),
                };
                row.child(div().text_color(palette.faint).child(pending))
                    .children(play)
                    .children(save)
                    .into_any_element()
            }
        }
    }

    /// Whether the note's files say the web view sentence once under
    /// them instead of on every row: more than one of them opens through
    /// the view (a page or a file: an image opens from the yard, and one
    /// the yard did not take says so itself), and the view is unset, not
    /// reached or behind a login, so every such row would say it.
    pub(crate) fn note_sentence_once(&self, files: &[BlobRef]) -> bool {
        let rows = files
            .iter()
            .filter(|file| file.not_taken.is_empty() && !model::is_image(file))
            .count();
        rows > 1
            && (self.view_base().is_none()
                || matches!(self.view_up_now(), Some(Reach::Down | Reach::Refused)))
    }

    /// The sentence a note's rows share where more than one of them opens
    /// through the yard's web view and it is unset, not reached or behind
    /// a login: once under the note's files, naming where the address is
    /// set where that is the way out. A note with one such row says it on
    /// the row, as ever.
    pub(crate) fn note_view_sentence(
        &self,
        ix: usize,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sentence = div().text_size(rems(TYPE_BODY));
        let mended = |state: &str, words| {
            let (said, act) = (
                format!("note view {state} {ix}"),
                format!("note address {ix}"),
            );
            Self::view_mended(said, act, words, palette)
        };
        if self.view_base().is_none() {
            return sentence.child(mended("unset", VIEW_UNSET));
        }
        if self.view_up_now() == Some(Reach::Refused) {
            return sentence.child(mended("refused", VIEW_REFUSED));
        }
        sentence.child(self.view_starts(format!("note view start {ix}"), palette, cx))
    }

    /// That the yard's web view is not running, with Start on the yard's own
    /// machine; on another, what starts it there.
    fn view_starts(&self, at: String, palette: Palette, cx: &mut Context<Self>) -> Div {
        let start = self.mend_button(format!("{at} now"), "Start", super::mend::Mend::WebView, cx);
        let words = match start.is_some() {
            true => "The yard’s web view is not running.",
            false => {
                "The yard’s web view is not reached. It is started on the yard’s machine, with yardr web start."
            }
        };
        div()
            .debug_selector(move || at.clone())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_color(palette.faint)
            .child(words)
            .children(start.map(ui::in_row))
    }

    /// An attachment of the draft: the image small, or its name when it is
    /// none footplate draws, with the mark that removes it. One that cannot
    /// go is pale in a frame of the colour its reason is said in.
    pub(crate) fn attachment(
        &self,
        attachment: &Attachment,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = attachment.id;
        let marked = attachment.refused.is_some();
        let name = attachment.name.clone();
        let named = move || {
            div()
                .size_full()
                .p_1()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(name.clone())
        };
        let shown = match self.thumbs.get(&id) {
            Some(image) => img(image.clone())
                .size_full()
                .object_fit(ObjectFit::Cover)
                .with_fallback(move || named().into_any_element())
                .into_any_element(),
            None => named().into_any_element(),
        };
        div()
            .relative()
            .flex_none()
            .size(rems(ATTACHMENT))
            .child(
                div()
                    .size_full()
                    .rounded(px(RADIUS_CONTROL))
                    .overflow_hidden()
                    .border_1()
                    .border_color(if marked { palette.warn } else { palette.line })
                    .when(marked, |el| el.opacity(0.5))
                    .child(shown),
            )
            .child(
                div()
                    .id(("remove", id))
                    .debug_selector(|| format!("remove {id}"))
                    .absolute()
                    .top(rems(-0.375))
                    .right(rems(-0.375))
                    .size(rems(1.))
                    .rounded_full()
                    .border_1()
                    .border_color(palette.line)
                    .bg(palette.ground)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(rems(TYPE_META))
                    .active(|style| style.bg(palette.open))
                    .child("×")
                    .on_click(cx.listener(move |this, _, _, cx| this.remove(id, cx))),
            )
    }

    /// The mail `seq` knows the pointer stands on `piece` of it: while it
    /// does, the bar of reactions a tap puts floats over the mail.
    ///
    /// The pointer can leave one piece for another within a single move,
    /// and the window tells of the two in no fixed order. A piece that is
    /// left clears only the mark it set itself, so that it never undoes
    /// the mark of the piece the pointer came to.
    pub(crate) fn hover_react(
        seq: u64,
        piece: Piece,
        el: gpui::Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let entity = cx.entity();
        el.on_hover(move |hovered, _, cx| {
            entity.update(cx, |this, cx| {
                let here = Some((seq, piece));
                this.react_hover = match hovered {
                    true => here,
                    false if this.react_hover == here => None,
                    false => return,
                };
                cx.notify();
            });
        })
    }

    /// Whether the thumbs of the mail `seq` show in its row of actions: the
    /// pointer stands on it with nothing over it, and the yard takes
    /// reactions.
    pub(crate) fn reacting(&self, seq: u64) -> bool {
        // A pending mail has no seq of the yard's to react to.
        !model::is_pending(seq)
            && self.hovering(seq)
            && self.model.as_ref().is_some_and(|m| !m.react_too_old())
    }

    /// Whether the letter `seq` has the pointer, with nothing standing over
    /// it: an overlay, the switcher or the settings take the pointer's place.
    /// Its row of actions shows then.
    pub(crate) fn hovering(&self, seq: u64) -> bool {
        self.react_hover.is_some_and(|(at, _)| at == seq)
            && !self.stands(&[
                Layer::Switcher,
                Layer::GoTo,
                Layer::Image,
                Layer::Screen,
                Layer::About,
                Layer::Keys,
            ])
    }

    /// The letter's head where more than one other writes in the row: the
    /// sender's name over the first letter of their turn, then when it was
    /// written, which is `at` where that says more than the time (the yard's
    /// log, which is read by when).
    pub(crate) fn entry_head(
        &self,
        entry: &Entry,
        at: Option<String>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let seq = entry.seq;
        Self::hover_react(
            seq,
            Piece::Head,
            div()
                .id(("head", seq))
                .relative()
                .w_full()
                .flex()
                .items_baseline()
                .gap_2()
                // A turn stands apart from the one before; the breathing
                // room to the body stands inside the head, so the two touch
                // and the pointer goes from one to the other with no strip
                // between them that is neither.
                .pt_5()
                .pb_1()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .debug_selector(|| format!("head {seq}")),
            cx,
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.text)
                .child(entry.from.clone()),
        )
        .child({
            let at = at.unwrap_or_else(|| model::clock_time(&entry.at, &chrono::Local));
            let said = at.clone();
            div()
                .debug_selector(move || format!("clock {seq} {said}"))
                .child(at)
        })
        .into_any_element()
    }

    /// The letter's body. The person's own stands as a bubble at the
    /// column's right, on a soft ground, with its files inside and, under the
    /// last of theirs, where it stands; another's stands as plain text from
    /// the column's left, under a quote of what it answers where that is
    /// not the mail just above. What is done with a letter stands beside its
    /// words while the pointer is on it, in room that is theirs alone
    /// ([`Acts`]): nothing moves and no word is covered as it comes and goes.
    /// A right press anywhere on it offers the same.
    pub(crate) fn entry_body(
        &self,
        entry: Entry,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let seq = entry.seq;
        let mine = entry.mine;
        let hovered = self.hovering(seq);
        let at = model::clock_time(&entry.at, &chrono::Local);
        let (room, rem) = (self.letters_room.get(), f32::from(self.settings.rem()));
        let acts = match mine {
            true if letter_beside_fits(room, BUBBLE, rem) => Acts::Beside,
            false if letter_trail_fits(room, rem) => Acts::Trail,
            _ => Acts::Under,
        };
        // Beside Build's line or a prompt's editor the letters stand on the
        // column's own ground.
        let column = (self.model.as_ref()).is_some_and(|m| m.building() || m.assisting());
        let open = cx.entity();
        let on_ref: select::RefClick = Rc::new(move |target, window, cx| {
            open.update(cx, |this, cx| this.open_reference(target, window, cx));
        });
        // What the letter says: its correction label, its quote of what it
        // answers, its text, its reactions, its asks and its files.
        let words = div()
            .relative()
            .min_w_0()
            .text_size(rems(TYPE_READ))
            .flex()
            .flex_col()
            .gap_1()
            .when(entry.correction, |el| {
                el.child(
                    div()
                        .debug_selector(|| format!("correction {seq}"))
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child("correction"),
                )
            })
            .children(entry.answered_quote.clone().map(|quote| {
                div()
                    .debug_selector(|| format!("answers {seq}"))
                    .pl_2()
                    .border_l_2()
                    .border_color(palette.line)
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .truncate()
                    .child(quote)
            }))
            .when(!entry.text.is_empty(), |el| {
                el.child(div().debug_selector(|| format!("text {seq}")).child(
                    select::text_with_refs(
                        seq,
                        entry.text.clone(),
                        entry.refs.clone(),
                        on_ref,
                        &self.selection,
                    ),
                ))
            })
            .children(self.mail_files(&entry.files, mine, palette, cx))
            .children(self.stage_drafts_of(&entry, palette, cx));
        let (beside, under) = {
            let row = self.letter_actions(&entry, acts, hovered, at, palette, cx);
            match acts {
                Acts::Under => (None, Some(row)),
                Acts::Trail | Acts::Beside => (Some(row), None),
            }
        };
        // The person's own in a bubble at the right; another's as it is.
        let letter = match mine {
            true => div()
                .w_full()
                .flex()
                .items_start()
                .justify_end()
                .children(beside)
                .child(
                    div()
                        .debug_selector(|| format!("bubble {seq}"))
                        .max_w(relative(BUBBLE))
                        .relative()
                        .px_4()
                        .py_2()
                        .child(self.bubble_ground(seq, entry.rising, column, palette))
                        .child(match entry.rising {
                            // The words come once the ground is about there,
                            // so that none stands outside it.
                            Some(sent) => words
                                .with_animation(("rise words", sent), rise(), |el, done| {
                                    el.opacity(((done - 0.9) * 10.).max(0.))
                                })
                                .into_any_element(),
                            None => words.into_any_element(),
                        }),
                ),
            false => div()
                .w_full()
                .flex()
                .items_start()
                .child(words.flex_1())
                .children(beside),
        };
        let asks: Vec<AnyElement> = entry
            .asks
            .iter()
            .map(|ask| self.inline_ask(seq, ask, palette, cx))
            .collect();
        // Under the seq it was sent under while it is on its way up, as the
        // breath and the motion below are, so that they go on.
        let body = div()
            .id(("body", entry.rising.unwrap_or(seq)))
            .relative()
            .w_full()
            .flex()
            .flex_col()
            // The breathing room to the row below stands inside the body, so
            // a body touches the row under it.
            .map(|el| match acts {
                Acts::Under => el.pb_2(),
                // Further apart than the paragraphs within one.
                Acts::Trail => el.pb_5(),
                Acts::Beside => el.pb_3(),
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let words = this.selection.read(cx).text_in(seq).map(str::to_string);
                    this.menu_words = words.filter(|words| !words.is_empty());
                    this.open_menu_at(format!("letter {seq}"), event.position, window, cx)
                }),
            );
        let given = self.reactions_given(&entry, palette);
        Self::hover_react(seq, Piece::Body, body, cx)
            .child(letter)
            .children(given)
            .children(asks)
            .children(entry.standing.as_ref().map(|standing| {
                let mend = (standing.command.as_deref())
                    .and_then(super::mend::Mend::of)
                    .and_then(|what| {
                        let at = format!("standing {seq} mend");
                        self.mend_button(at, "Start", what, cx)
                    });
                standing_line(seq, standing, mend, palette)
            }))
            .children(under)
            // A mail on its way breathes, faint, until the yard's own takes
            // its place, which settles from faint to solid. One that comes
            // while the letter is on its way up fades in under the breath's
            // own id, over what is left of the motion: gpui keeps an
            // animation's start by the ids it stands under, so another id
            // here would have the bubble grow a second time.
            .map(|el| {
                let fade =
                    |ms| Animation::new(Duration::from_millis(ms)).with_easing(ease_out_quint());
                let settled = |done: f32| 0.5 + 0.5 * done;
                match (entry.pending, entry.rising, entry.settled) {
                    (true, _, _) => el
                        .with_animation(
                            ("pending", seq),
                            Animation::new(Duration::from_millis(1600))
                                .repeat()
                                .with_easing(pulsating_between(0.35, 0.65)),
                            |el, opacity| el.opacity(opacity),
                        )
                        .into_any_element(),
                    (false, Some(sent), _) => el
                        .with_animation(("pending", sent), fade(model::RISE_MS), move |el, done| {
                            el.opacity(settled(done))
                        })
                        .into_any_element(),
                    (false, None, true) => el
                        .with_animation(("settle", seq), fade(SETTLE_FADE_MS), move |el, done| {
                            el.opacity(settled(done))
                        })
                        .into_any_element(),
                    (false, None, false) => el.into_any_element(),
                }
            })
            // As it is sent it comes up from the composer into its place,
            // once, whichever of the two stands there by then: only what the
            // person just did moves. Its room is there from the first frame,
            // so nothing else does. The wrap stays while the mail is on its
            // way, under the one id, so that its breath is not begun again.
            .map(|el| {
                let wrap = div().w_full().relative();
                match entry.rising {
                    Some(sent) => wrap
                        .child(el)
                        .with_animation(("rise", sent), rise(), |el, done| {
                            el.top(px(RISE_FROM * (1. - done))).opacity(done)
                        })
                        .into_any_element(),
                    None if entry.pending => wrap.id(("rise", seq)).child(el).into_any_element(),
                    None => el,
                }
            })
    }

    /// The ground of the person's bubble, under its words: the whole of the
    /// bubble, or, as the letter is sent (`rising`), a small part at its
    /// bottom right, by the composer, that grows to it.
    fn bubble_ground(
        &self,
        seq: u64,
        rising: Option<u64>,
        column: bool,
        palette: Palette,
    ) -> AnyElement {
        let ground = div()
            .debug_selector(|| format!("ground {seq}"))
            .absolute()
            .inset_0()
            .rounded(px(RADIUS_CARD + 6.))
            .bg(match column {
                // A column's own ground is the bubble's, near enough: there it
                // is raised.
                true => palette.raised,
                false => palette.open,
            });
        match rising {
            Some(sent) => ground
                .with_animation(("rise ground", sent), rise(), |el, done| {
                    let (left, top) = RISE_SMALL;
                    el.left(relative(left * (1. - done)))
                        .top(relative(top * (1. - done)))
                })
                .into_any_element(),
            None => ground.into_any_element(),
        }
    }

    /// Under a letter of the yardmaster's, for each stage file it proposes:
    /// Review Change…, and which stage's it is. None for a stage the yard does
    /// not have, for a blank text, which no save writes, and for a window that
    /// may not change it.
    fn stage_drafts_of(&self, entry: &Entry, palette: Palette, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(model) =
            (self.model.as_ref()).filter(|_| !entry.mine && entry.from == model::YARDMASTER)
        else {
            return Vec::new();
        };
        let seq = entry.seq;
        model::stage_drafts(&entry.text)
            .into_iter()
            .filter(|draft| !draft.text.trim().is_empty() && model.draft_flow(draft).is_some())
            .enumerate()
            .map(|(n, draft)| {
                let of = format!("{} in {}", draft.stage, draft.flow);
                let review = button_bezel(format!("review draft {seq} {n}"), "Review Change…");
                div()
                    .pt_1()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(own_press(in_row(review)).on_click(cx.listener(
                        move |this, _, window, cx| this.open_stage_draft(draft.clone(), window, cx),
                    )))
                    .child(
                        div()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(of),
                    )
            })
            .collect()
    }

    /// What was put on a letter, under it where anything was: each emoji with
    /// who put it, the person's own first.
    fn reactions_given(&self, entry: &Entry, palette: Palette) -> Option<impl IntoElement + use<>> {
        let seq = entry.seq;
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let (own, theirs): (Vec<_>, Vec<_>) = entry.reactions.iter().partition(|r| r.from == me);
        let said: Vec<String> = own
            .iter()
            .map(|r| model::plain(&format!("{} You", r.emoji)))
            .chain(
                theirs
                    .iter()
                    .map(|r| model::plain(&format!("{} {}", r.emoji, r.from))),
            )
            .collect();
        (!said.is_empty()).then(|| {
            div()
                .debug_selector(move || format!("reactions {seq}"))
                .pt_1()
                .flex()
                .flex_wrap()
                .when(entry.mine, |el| el.justify_end())
                .gap_3()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .children(said)
        })
    }

    /// What is done with a letter, while the pointer is on it (`shown`): Copy,
    /// which copies its words; Reply, which has the line below answer it, where
    /// one is offered (`answerable`); a thumb up and a thumb down on another's, the
    /// yard's 👍 and 👎, the one the person gave standing chosen and taken
    /// back by a second tap; and the time it was written. The person's own
    /// has its time and Copy alone. The room is kept with the pointer
    /// elsewhere, so that nothing moves as they show, and `acts` says where
    /// it is.
    fn letter_actions(
        &self,
        entry: &Entry,
        acts: Acts,
        shown: bool,
        at: String,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let seq = entry.seq;
        let row = div()
            .debug_selector(move || format!("actions {seq}"))
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .map(|el| match acts {
                Acts::Trail => el.w(rems(LETTER_TRAIL)).h(rems(CONTROL_ROW_H / 16.)).pl_2(),
                // Level with the bubble's first line.
                Acts::Beside => el.h(rems(CONTROL_ROW_H / 16.)).mt(rems(0.375)).pr_2(),
                Acts::Under => el
                    .h(px(LETTER_ACTIONS))
                    .when(entry.mine, |el| el.justify_end()),
            });
        if !shown {
            return row;
        }
        let clock = div()
            .debug_selector({
                let at = at.clone();
                move || format!("hover clock {seq} {at}")
            })
            .px_1()
            .whitespace_nowrap()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(at);
        let text = entry.text.clone();
        let copy = own_press(in_row(button_symbol(
            format!("copy {seq}"),
            IconName::Copy,
            tip_of("Copy", None),
        )))
        .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())));
        // At the bubble's side Copy stands next to it, and its time past it.
        if acts == Acts::Beside {
            return row.child(clock).child(copy);
        }
        let reacts = !entry.mine && self.reacting(seq);
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let given = entry
            .reactions
            .iter()
            .find(|r| r.from == me)
            .map(|r| r.emoji.clone());
        let thumbs = THUMBS
            .into_iter()
            .filter(|_| reacts)
            .map(|(word, emoji, tip)| {
                let icon = match word {
                    "up" => IconName::ThumbsUp,
                    _ => IconName::ThumbsDown,
                };
                own_press(in_row(button_symbol(
                    format!("react {seq} {emoji}"),
                    icon,
                    tip_of(tip, None),
                )))
                .selected(given.as_deref() == Some(emoji))
                .on_click(cx.listener(move |this, _, _, cx| this.react(seq, emoji, cx)))
            })
            .collect::<Vec<_>>();
        let reply = self.answerable(entry).map(|letter| {
            own_press(in_row(button_symbol(
                format!("reply {seq}"),
                IconName::Reply,
                tip_of("Reply", None),
            )))
            .on_click(
                cx.listener(move |this, _, window, cx| this.reply(letter.clone(), window, cx)),
            )
        });
        row.child(copy)
            .children(reply)
            .children(thumbs)
            .child(clock)
    }

    /// A mail among the yard row's notices. No separator names its day
    /// there, so its head says the date with the time, as a notice does.
    pub(crate) fn entry(
        &self,
        entry: Entry,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let head = entry.head;
        div()
            .flex()
            .flex_col()
            .when(head, |el| {
                let at = model::clock(&entry.at, &chrono::Local);
                el.child(self.entry_head(&entry, Some(at), palette, cx))
            })
            .child(self.entry_body(entry, palette, cx))
            .into_any_element()
    }

    /// A conversation card, with the same actions as Decide once its
    /// bead is here. A dealt-with card only shows its state.
    pub(crate) fn inline_ask(
        &self,
        mail_seq: u64,
        ask: &AskPreview,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(model) = self.model.as_ref() else {
            return self.ask_preview(ask, palette, cx);
        };
        if ask.open {
            let now = chrono::Local::now();
            if let Some(full) = model.bead_ask(&ask.bead, ask.ask)
                && full.secret.is_none()
                && full.identity.is_none()
                && let Some(detail) = model.decision_detail(&ask.bead, &now)
                && let Some(card) = detail.asks.iter().find(|a| a.ask == ask.ask)
                && model::inline_option_ask(card)
            {
                return self.inline_decision_card(mail_seq, &detail, card, palette, cx);
            }
            return self.ask_preview(ask, palette, cx);
        }
        if let Some(detail) = model.decided_detail(&ask.bead, ask.ask, &chrono::Local) {
            let outcome = model
                .decided_outcome(&ask.bead, ask.ask)
                .unwrap_or(Outcome::Approved);
            return self.inline_decided_card(mail_seq, &detail, outcome, palette, cx);
        }
        div().into_any_element()
    }

    /// A protected card or one still loading opens in Decide.
    pub(crate) fn ask_preview(
        &self,
        ask: &AskPreview,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let bead = ask.bead.clone();
        let ask_seq = ask.ask;
        div()
            .mt_2()
            .p_4()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(palette.line)
            .bg(palette.raised)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(ask_preview_head(
                        &ask.kind,
                        ask.ask,
                        &ask.waits,
                        !ask.default.is_empty() || ask.ran_out,
                    )),
            )
            .child(
                div()
                    .text_size(rems(TYPE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ask.question.clone()),
            )
            .when(!ask.default.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(ask.default.clone()),
                )
            })
            .child(
                div().pt_1().flex().flex_row().child(
                    button_bezel(format!("open card {bead} {ask_seq}"), "Open in Decide")
                        .tab_stop(false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_reference(
                                select::RefTarget::Ask {
                                    bead: bead.clone(),
                                    ask: ask_seq,
                                    open: true,
                                },
                                window,
                                cx,
                            )
                        })),
                ),
            )
            .into_any_element()
    }

    /// The conversation's mail as groups under one head each: a mail that
    /// reads under the sender's name above joins its group, and every other
    /// one starts a group, with the day's separator above it where the day
    /// changes. Each group stands in the reading column. The rows are the
    /// list's own items, one for each day break, head and body, from the
    /// first after the line above the oldest mail; the list asks for the
    /// ones in view, and each head and body is told the item it stands in,
    /// for the bar of reactions to stop at the list's top by. An item keeps
    /// the mail's side edges on the composer's, `side` pixels in, and the first and
    /// the last stand in the 16px of breathing room above and below the
    /// mail. Items have no gap between them: the breathing room between rows
    /// stands inside the head and the body, so a letter's two touch and the
    /// pointer never stands between them.
    pub(crate) fn mail_item(
        &self,
        ix: usize,
        rows: &MailRows,
        ctx: &EntryContext,
        side: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        #[cfg(test)]
        self.mail_items_made.set(self.mail_items_made.get() + 1);
        let item = div().w_full().px(px(side));
        let Some(model) = self.model.as_ref() else {
            return item.into_any_element();
        };
        let last = ix == ROWS_BEFORE_MAIL + rows.rows().saturating_sub(1);
        let row = match ix
            .checked_sub(ROWS_BEFORE_MAIL)
            .and_then(|row| rows.at(row))
        {
            // The line above the oldest mail is always the first item: a
            // mail keeps its place among the rows but for the mails put in
            // above it.
            None => {
                let top = match model.top() {
                    Top::Older => "Loading older mail…",
                    Top::Start => "The conversation starts here.",
                    Top::Unread => "",
                };
                reading_column(
                    div()
                        .debug_selector(|| "conversation top".to_string())
                        .flex()
                        .justify_center()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(top)
                        .into_any_element(),
                )
                // What the rows' gap carried under a row with no body.
                .mb_1()
                .into_any_element()
            }
            Some((i, MailPart::Ask)) => match model.mail_card(rows, i, ctx) {
                Some(ask) => {
                    // The room under a card with no letter of its own, as
                    // much as over it.
                    let card = self.inline_ask(0, &ask, palette, cx);
                    reading_row(div().pb_2().child(card).into_any_element(), false)
                }
                None => div().into_any_element(),
            },
            Some((k, part)) => {
                let entry = model.entry(rows, k, ctx);
                match part {
                    MailPart::Ask => unreachable!(),
                    MailPart::Day => match entry.day {
                        Some(day) => day_break(day, palette),
                        None => div().into_any_element(),
                    },
                    // The room a turn stands apart by.
                    MailPart::Gap => div()
                        .debug_selector(move || format!("gap {}", entry.seq))
                        .h_2()
                        .into_any_element(),
                    // A separator above names the day, over this group or an
                    // earlier one of it: the head says the time alone.
                    MailPart::Head => reading_row(self.entry_head(&entry, None, palette, cx), true),
                    MailPart::Body => reading_row(self.entry_body(entry, palette, cx), false),
                }
            }
        };
        item.when(ix == 0, |el| el.pt_4())
            .child(row)
            .when(last, |el| el.pb_4().children(self.crew_line(palette)))
            .into_any_element()
    }

    /// The line at the foot of a crew member's conversation, under its last
    /// letter: three quiet dots that move beside `Working` and the seconds
    /// since footplate first saw the status, then what the member did last
    /// where the yard says it, cut where the line has no more room; or a
    /// still dot of the list's colour beside the member's name and
    /// `blocked`. Nothing for any other state. The dots move by their opacity
    /// alone, and a few times a second: a member may work for hours, and each
    /// step draws the window. gpui holds them still where the system asks for
    /// less motion.
    fn crew_line(&self, palette: Palette) -> Option<Div> {
        let (name, line) = self.crew_line.as_ref()?;
        let row = div()
            .pt_1()
            .flex()
            .items_center()
            .gap_2()
            .text_size(rems(TYPE_META))
            .whitespace_nowrap();
        let row = match line {
            CrewLine::Working => {
                let seconds = self
                    .crew_working_since
                    .map_or(0, |since| since.elapsed().as_secs());
                row.debug_selector(|| "crew working".to_string())
                    .text_color(palette.faint)
                    .child(
                        div().flex().items_center().gap_1().with_animation(
                            "crew working",
                            Animation::new(Duration::from_millis(1200))
                                .repeat()
                                .with_max_fps(12.),
                            move |el, at| {
                                el.children((0..3).map(|dot| {
                                    div()
                                        .size(px(4.))
                                        .rounded_full()
                                        .bg(palette.faint)
                                        .opacity(working_dot(at, dot))
                                }))
                            },
                        ),
                    )
                    // The act stands by the words with no gap of the row's
                    // between, since its own dot parts the two.
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .child(
                                div()
                                    .debug_selector(|| "crew working words".to_string())
                                    .flex_none()
                                    .child(text_measured(
                                        "crew working words",
                                        format!("Working {seconds}s"),
                                    )),
                            )
                            .children(self.crew_act.words.as_ref().map(|act| {
                                div()
                                    .debug_selector(|| "crew act".to_string())
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(text_measured("crew act", format!(" · {act}")))
                            })),
                    )
            }
            CrewLine::Blocked => row
                .debug_selector(|| "crew blocked".to_string())
                .text_color(palette.text_accent)
                .child(status_mark(
                    crew_shape(Dot::Blocked),
                    crew_dot(Dot::Blocked, palette),
                    palette,
                ))
                .child(format!("{name} is blocked")),
        };
        Some(reading_column(row.into_any_element()))
    }

    pub(crate) fn talk_conversation(
        &self,
        model: &Model,
        with: &str,
        thread: Thread,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = match thread {
            Thread::Pane => div().flex_1().min_w_0().h_full().flex().flex_col(),
            // The column's shell has the height; the conversation takes
            // what is left under its status row.
            Thread::Column => div().flex_1().min_h_0().w_full().flex().flex_col(),
        };
        // In the column beside Build's line the window's own side margin
        // stands, since it has no width to give; in the pane every head's.
        let side = match thread {
            Thread::Pane => PANE_SIDE,
            Thread::Column => {
                // Beside a group's prompt the column keeps its least width.
                let wide = match model.assisting() {
                    true => BUILD_COLUMN,
                    false => {
                        build_column(self.panel_spots.window().width, self.settings.rem().into())
                    }
                };
                self.letters_room.set(wide - 2. * COLUMN_SIDE);
                COLUMN_SIDE
            }
        };
        let model::About { who, goes, held } = model.about_parts();
        let who = who.map(|who| super::words::begun(&who));
        let state = model.crew_state(with).map(str::to_string);
        let mine = with == model.me();
        let title = match mine {
            true => YOUR_NOTES.to_string(),
            false => with.to_string(),
        };
        // Who that is, where the head has no state to say beside the name.
        let quiet = match (&state, with.contains('@')) {
            (Some(state), _) => Some(state.clone()),
            (None, true) => who.clone(),
            (None, false) => None,
        };
        let context = (thread == Thread::Pane && model.crew_context_offered(with)).then(|| {
            // The crew member's context, beside its screen. Who is no
            // member of this yard's crew has no role prompt, and the head
            // carries no button, nor where the window is not the
            // operator's. Nor in Build's column: the drawer reads the
            // line of a depot, which is the line Build is drawing, and
            // the role it opens on is not for changing the line.
            self.context_button(with, palette, cx).into_any_element()
        });
        // Who is no member of this yard's crew has no session either.
        let screen = model.screen_for_crew(with).map(|session| {
            screen_icon(session, format!("talk screen {with}"), cx).into_any_element()
        });
        // Where no list stands beside it the pane names the yard itself, and
        // how the yard is stands under its head.
        let alone = thread == Thread::Pane && !self.list_stands();
        let lead = match thread {
            Thread::Pane => self.yard_lead(palette, cx),
            Thread::Column => None,
        };
        let status = alone.then(|| self.status_row(palette, cx)).flatten();
        let head = pane_head("talk", title, palette)
            .when_some(lead, |head, lead| head.lead(lead))
            .when_some(quiet, |head, words| head.quiet(words))
            // A voice session's minutes and cost, quiet.
            .when_some(self.voice_meter(palette), |head, meter| head.trail(meter))
            .when(context.is_some() || screen.is_some(), |head| {
                head.trail(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .children(context)
                        .children(screen),
                )
            });
        // What the conversation is for, or with whom, under the pointer on
        // its head.
        let tip = match thread {
            Thread::Column => Some(COLUMN_ABOUT.to_string()),
            Thread::Pane => who,
        };
        let head = div().id("talk about").flex_none().w_full().child(head);
        let head = match tip {
            Some(tip) => tipped_row(head, "talk about", tip_words(tip)),
            None => head,
        };
        // Why voice did not start, whom the next mail goes to where that is
        // not plain, and what keeps mail from arriving: in view, under the
        // head.
        let refused = self.voice_refusal_line("voice refusal", palette);
        let notes = (refused.is_some() || goes.is_some() || held.is_some()).then(|| {
            div()
                .flex_none()
                .px(px(side))
                .py_2()
                .flex()
                .flex_col()
                .gap_1()
                .border_b_1()
                .border_color(palette.line)
                .text_size(rems(TYPE_BODY))
                .children(refused)
                .children(goes.map(|goes| div().child(goes)))
                .children(held.map(|(why, command)| {
                    div()
                        .debug_selector(|| "talk held".to_string())
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(fault_words(why, palette))
                        .children(command.map(|command| {
                            let mend = super::mend::Mend::of(&command).and_then(|what| {
                                let at = "talk held mend".to_string();
                                self.mend_button(at, "Allow Mail", what, cx)
                            });
                            match mend {
                                Some(mend) => div().flex().child(mend).into_any_element(),
                                None => code_block("talk held command", command, true, palette)
                                    .into_any_element(),
                            }
                        }))
                }))
        });

        // The mail reads as a column: each row stands full width up to the
        // reading width, centred in the pane. The list draws the rows in view
        // and no others; it was told what they are at the start of the frame
        // ([`Footplate::sync_mail`]).
        let rows = self
            .mail_seen
            .borrow()
            .as_ref()
            .map(|seen| seen.rows.clone())
            .filter(|rows| rows.rows() > 0);
        let mail = match rows {
            // A conversation the yard has not told yet is not called empty.
            None if !model.answered() => div().flex_1().into_any_element(),
            None => {
                let (title, sentence) = match mine {
                    true => (
                        "No Notes Yet".to_string(),
                        "What you write here is mail to yourself.".to_string(),
                    ),
                    false => (
                        "No Messages Yet".to_string(),
                        format!("What you write here is mail to {with}."),
                    ),
                };
                let glyph = match state.is_some() {
                    true => ui::bot_glyph(32., palette.faint).into_any_element(),
                    false => ui::person_glyph(32., palette.faint).into_any_element(),
                };
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(div().flex_1().min_h_0().child(empty_state(
                        "talk empty",
                        glyph,
                        &title,
                        &sentence,
                        None,
                        palette,
                    )))
                    .children(self.crew_line(palette).map(|line| line.px(px(side)).pb_4()))
                    .into_any_element()
            }
            Some(rows) => {
                let ctx = Rc::new(model.entry_context());
                list(
                    self.mail.clone(),
                    cx.processor(move |this, ix: usize, _, cx| {
                        this.mail_item(ix, &rows, &ctx, side, palette, cx)
                    }),
                )
                .flex_1()
                .min_h_0()
                .into_any_element()
            }
        };
        // The jump control stands over the mail, at its bottom right,
        // while the view is above its newest.
        let mail = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(mail)
            .when(self.shows_jump(), |el| el.child(self.jump_button(cx)));

        let focus = self.line.focus_handle(cx);
        let attached = self.drafts.attachments(with);
        let attached = (!attached.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .pt_1()
                .px_1()
                .children(attached.iter().map(|a| self.attachment(a, palette, cx)))
        });
        let answering = self.answering_line(with, palette, cx);
        let reasons = self.drafts.reasons(with);
        let button = self.composer_button(model, with, cx);
        let rem = f32::from(self.settings.rem());
        let (voice_beside, voice_over) = match self.letters_room.get() >= VOICE_BESIDE * rem {
            true => (self.voice_words(palette), None),
            false => (None, self.voice_words(palette)),
        };
        pane.group(DROP)
            .key_context(super::keys::THREAD_CONTEXT)
            .on_action(cx.listener(|this, _: &super::NextInline, window, cx| {
                this.step_inline(false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &super::PreviousInline, window, cx| {
                this.step_inline(true, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &super::ShowRun, _, cx| this.toggle_run_menu(true, cx)),
            )
            .child(head)
            .children(status)
            .children(notes)
            .children(self.voice_caption(palette))
            .child(mail)
            .child(
                // The composer stands in the reading column with the mail
                // above it: centred, no wider than the mail, its edges
                // lining up with the column's on a wide window. Two divs,
                // not one, as reading_column has it; the side margins stand
                // on the outer one so the frame meets the column's edges,
                // and where the pane is narrower than the reading width the
                // frame keeps today's margins.
                self.clear_of_toast(div().mx(px(side))).child(
                    div().max_w(rems(READING_WIDTH / 16.)).mx_auto().child(
                        div()
                            .debug_selector(|| "composer".to_string())
                            .my_3()
                            .p(px(COMPOSER_PAD))
                            .rounded(px(RADIUS_CARD + 4.))
                            .border_1()
                            .border_color(palette.line)
                            .bg(palette.raised)
                            // Where a dragged file lands.
                            .group_drag_over::<ExternalPaths>(DROP, move |style| {
                                style.shadow(vec![
                                    BoxShadow::new(px(0.), px(0.), palette.accent.into())
                                        .spread_radius(px(2.)),
                                ])
                            })
                            .flex()
                            .flex_col()
                            .gap_1()
                            // A press anywhere in the frame is for the line. The
                            // window itself takes the focus of a press no one
                            // claimed, so this one is claimed.
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                window.focus(&focus, cx);
                                window.prevent_default();
                            })
                            .children(answering)
                            .children(attached)
                            // Why a marked attachment cannot go, by the line it
                            // keeps from being sent.
                            .children(
                                reasons
                                    .into_iter()
                                    .map(|why| fault_words(begun(&why), palette).px_2()),
                            )
                            // In a narrow column the session's state is over
                            // the line, which keeps its words whole.
                            .children(voice_over.map(|words| div().px_2().pt_1().child(words)))
                            // One row: Attach at its leading edge, the line,
                            // the session's state in quiet words while one
                            // stands, and the one button, which is voice, send
                            // or stop. The buttons stay by the last line as
                            // the text grows.
                            .child(
                                div()
                                    .flex()
                                    .items_end()
                                    .child(self.attach_control(cx))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            // The kit's field keeps its
                                            // words high of its middle: down
                                            // to the buttons' own line.
                                            .relative()
                                            .top(px(3.))
                                            .child(self.composer_box_with(false, cx)),
                                    )
                                    .children(voice_beside.map(|words| {
                                        div()
                                            .flex_none()
                                            .h(rems(CONTROL_H / 16.))
                                            .max_w(relative(0.4))
                                            .px_2()
                                            .flex()
                                            .items_center()
                                            .child(words)
                                    }))
                                    // What the crew member runs on, in its
                                    // own conversation alone.
                                    .children(
                                        (thread == Thread::Pane)
                                            .then(|| self.run_control(palette, cx))
                                            .flatten(),
                                    )
                                    .child(self.composer_control(button, with, cx)),
                            )
                            // The draft stays as typed while the yard is
                            // reconnecting, with the reason under the line.
                            .when(self.reconnecting(), |el| {
                                el.child(div().px_2().pb_1().child(send_held(palette)))
                            }),
                    ),
                ),
            )
    }

    /// One bead whole. As a page (`page`) it stands under the pane's head,
    /// with the way back to where it was opened from and Open in Browser
    /// where the web view answers: its title, its depot, who works it, the
    /// stages of its route, when it arrives, its labels, its asks, its body
    /// and what happened to it. It answers its open asks where it stands and
    /// ends with the moves the yard offers, or on a yard from before them with
    /// the line that says who moves its stage. In the sidebar it has
    /// `inspector.rs`'s head and tabs, an ask opens in Decide, and it has no
    /// moves: the note of one would need the line of the row beside it.
    /// `scroll` is whose scroll it moves.
    pub(crate) fn talk_bead(
        &self,
        model: &Model,
        bead: &str,
        scroll: &ScrollHandle,
        page: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let detail = model.arrival_detail(bead);
        // The probe answered at this address, so it parses: the same
        // reading, not another. An id that is none opens nothing, and
        // there is no Open, as a page row behaves; with no view for the
        // yard there is none either.
        let url = match (&detail, self.view_base(), self.view_up_now()) {
            (Some(detail), Some(base), Some(Reach::Up)) => Address::parse_view(&base)
                .expect("the web view answered at this address")
                .bead_url(&detail.bead),
            _ => None,
        };
        let head = page.then(|| {
            let back = model.bead_opened_from();
            let parent = match &back {
                Selected::Conversation(who) if who == model.me() => YOUR_NOTES.to_string(),
                _ => bead_back_name(&back, model.departures()),
            };
            let mut head = pane_head("bead", bead.to_string(), palette).back(
                &parent,
                cx.listener(move |this, _, window, cx| this.select(back.clone(), window, cx)),
            );
            if let Some(yard) = self.yard_lead(palette, cx) {
                head = head.lead(yard);
            }
            if let Some(url) = url {
                let open = self.means.open.clone();
                head = head.trail(
                    button_bezel(format!("bead open {bead}"), OPEN_IN_BROWSER)
                        .on_click(move |_, _, cx| (open)(&url, cx)),
                );
            }
            head
        });
        let pane = div()
            // Over its cards, F6 walks on from the one that has the keys.
            .when(page, |el| el.key_context(super::keys::THREAD_CONTEXT))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .children(head)
            .children(page.then(|| self.lead_status(palette, cx)).flatten());
        let Some(detail) = detail else {
            return pane.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child("Reading the bead…"),
            );
        };
        if !page {
            let body = match self.inspector_tab_content(model, &detail, palette, cx) {
                Some(content) => content,
                None => self.bead_document(model, &detail, false, palette, cx),
            };
            return pane
                .child(self.inspector_head(model, &detail, palette, None, cx))
                .child(
                    div()
                        .id("bead")
                        .debug_selector(|| "bead content".to_string())
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(self.inspector.side.scroll(scroll))
                        .child(div().px_4().py_4().child(body)),
                );
        }
        let column = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.bead_title(model, &detail, palette, cx))
            .children(self.bead_asks(model, &detail, page, palette, cx))
            .child(self.bead_body(
                select::key(("bead", &detail.bead)),
                &detail,
                model.crew_note(&detail.bead),
                palette,
                cx,
            ))
            .children(self.bead_moves(model, &detail.bead, palette, cx));
        // The rows stand in one child with their room over them, so that a
        // page scrolled to its top shows that room too.
        pane.child(
            div()
                .id("bead")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .child(div().px(px(PANE_SIDE)).pt_4().pb(px(PANE_SIDE)).child(
                    measure(READING_WIDTH, true, column).debug_selector(|| "bead page".to_string()),
                )),
        )
    }

    /// What a bead says of itself in the sidebar and over the whole pane: its
    /// open asks, its description, and the newest crew member's note in one
    /// line. What happened to it is a tab of its own there. `here` is whether
    /// its asks are answered where they stand.
    pub(super) fn bead_document(
        &self,
        model: &Model,
        detail: &ArrivalDetail,
        here: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let body = match detail.body.trim().is_empty() {
            true => div()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .child("No description."),
            false => match self.bead_full {
                true => read_text(),
                false => div().text_size(rems(TYPE_BODY)).line_height(rems(1.375)),
            }
            .child(select::text(
                expanded_text_key(select::key(("bead", &detail.bead)), "body", 0, &detail.body),
                detail.body.clone(),
                &self.selection,
            )),
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .min_w_0()
            .children(self.bead_asks(model, detail, here, palette, cx))
            .child(body)
            .children(
                (model.crew_note(&detail.bead))
                    .map(|note| crew_note_line(&detail.bead, &note, palette)),
            )
    }

    /// The moves of the open bead, which are its card's own, from the same
    /// read: where the yard parks the bead for the person there is no other
    /// trigger, and the line of a yard without the read stands in their
    /// place, never beside them.
    pub(super) fn bead_moves(
        &self,
        model: &Model,
        bead: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if let Some(waiting) = model.waiting_detail(bead, &chrono::Utc::now()) {
            let noting = self.noting_move(model, bead, cx);
            return Some(self.moves_block_noting(&waiting, noting, palette, cx));
        }
        (model.stage_help(bead)).then(|| self.stage_help_line(bead, palette))
    }

    /// What a bead is, over all it says: its title, its depot and labels, the
    /// stages it goes through with the one it is at, what the yard remarks of
    /// it and when it is expected, and who works it.
    fn bead_title(
        &self,
        model: &Model,
        detail: &ArrivalDetail,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let named = |part: &str| {
            let selector = format!("bead {part} {}", detail.bead);
            div().min_w_0().debug_selector(move || selector.clone())
        };
        // The bead's route, as the board's rows show it, says the stage, so
        // the line over it drops the word. With no route the bead stands in
        // no served stage, and the line keeps it.
        let route = model.route_for(&detail.bead);
        let sub = bead_sub(detail, route.as_ref());
        let still = (model.bead_spot(&detail.bead))
            .and_then(|spot| super::words::stands_still(model, spot.bead, spot.stage));
        let labels = detail.labels.join(" · ");
        // Who works it, from the bead's flows row, which is where the
        // yard says so; nothing where no session does. Where the window
        // is the operator's the line carries Screen, which opens that
        // session's screen over the window.
        let worked = model
            .flow_bead(&detail.bead)
            .filter(|(found, _)| !found.is_away())
            .and_then(|(found, _)| worker_words(found).map(|(_, line)| line));
        let away = self.away_block(model, &detail.bead, palette, cx);
        let screen = model.screen_for_bead(&detail.bead);
        let dot = |before: bool, words: String| match before {
            true => format!("· {words}"),
            false => words,
        };
        let expected = arrives(&detail.expected);
        let remarked = !detail.remark.is_empty();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                named("title")
                    .text_size(rems(TYPE_QUESTION))
                    .line_height(rems(TYPE_QUESTION * LINE_QUESTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(select::verbatim(
                        select::key(("bead title", &detail.bead)),
                        detail.title.clone(),
                        &self.selection,
                    )),
            )
            .child(
                named("sub")
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(sub),
            )
            .children(worked.map(|line| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    // The line wraps where the drawer's 320 px have no
                    // room for it, and Screen keeps its width beside it.
                    .child(
                        named("worker")
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child(line),
                    )
                    .children(screen.clone().map(|session| {
                        screen_control(session, format!("bead screen {}", detail.bead), palette, cx)
                    }))
            }))
            .children(
                route
                    .as_ref()
                    .map(|route| self.route_strip(route, &detail.bead, palette, "bead")),
            )
            .children(away)
            .children(
                still.map(|still| super::inspector::still_line(&still, &detail.bead, palette)),
            )
            .when(remarked || expected.is_some(), |el| {
                let tone = remark_color(
                    &detail.remark,
                    &detail.tone,
                    &detail.held_by,
                    model.me(),
                    palette,
                );
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_x_1()
                        .text_size(rems(TYPE_BODY))
                        .when(remarked, |el| {
                            el.child(named("remark").text_color(tone).child(text_measured(
                                &format!("bead remark {}", detail.bead),
                                model::you_first(&detail.remark, model.me()),
                            )))
                        })
                        .children(expected.map(|words| {
                            div().text_color(palette.faint).child(dot(remarked, words))
                        })),
                )
            })
            .when(!labels.is_empty(), |el| {
                el.child(
                    named("labels")
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(labels),
                )
            })
    }

    /// The open asks of a bead, in the yard's order: on its page each that a
    /// card may answer outside Decide is answered here, and any other one, as
    /// each in the drawer, opens there. Where all are for others, how many.
    fn bead_asks(
        &self,
        model: &Model,
        detail: &ArrivalDetail,
        page: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let bead = detail.bead.clone();
        let block = div().debug_selector(move || format!("bead asks {bead}"));
        let asks = model.bead_previews(&detail.bead);
        if asks.is_empty() {
            return (detail.open_asks > 0).then(|| {
                block
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(ask_words(detail.open_asks))
            });
        }
        // Each card has its own room over it.
        Some(
            block
                .flex()
                .flex_col()
                .children(asks.iter().map(|ask| match page {
                    true => self.inline_ask(0, ask, palette, cx),
                    false => self.ask_preview(ask, palette, cx),
                })),
        )
    }

    /// One arrival's bead whole: the newest crew member's note in one
    /// line where the notes do not begin with it, its body, and its notes
    /// newest first, each with its author and time, a note's files.
    pub(crate) fn bead_body(
        &self,
        bead_key: u64,
        detail: &ArrivalDetail,
        crew: Option<model::CrewNote>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut out = div().flex().flex_col().children(
            crew.filter(|note| crew_note_leads(&detail.body, &detail.notes, note))
                .map(|note| {
                    div()
                        .pb_3()
                        .child(crew_note_line(&detail.bead, &note, palette))
                }),
        );
        if !detail.body.is_empty() {
            out = out.child(read_text().child(select::text(
                expanded_text_key(bead_key, "body", 0, &detail.body),
                detail.body.clone(),
                &self.selection,
            )));
        }
        if let Some(words) = detail
            .session
            .as_ref()
            .and_then(|s| at_work_words(s, &chrono::Local::now()))
        {
            out = out.child(
                div()
                    .debug_selector(|| "bead at work".to_string())
                    .pt_3()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(words),
            );
        }
        if !detail.notes.is_empty() || !detail.moves.is_empty() {
            // A note's files as a mail's: no run beside a page here, as on a
            // card.
            out = out.child(self.notes_block(
                bead_key,
                &detail.notes,
                (&detail.bead, &detail.moves),
                false,
                palette,
                cx,
            ));
        }
        out
    }

    /// A bead's notes under one head. Who wrote a note stands over it and not
    /// before it: a note's first line may be a heading or an item, which begin
    /// a line. The newest stands first, under the body, as the bead's latest
    /// word is what it is read for; each keeps its own index, so its
    /// selection's key is the same whatever the order. The stage changes the
    /// yard recorded (`moves`) stand between them by when they were made, one
    /// faint line each, and the head then says Activity. `run` is whether a
    /// note's page may be run from its row.
    fn notes_block(
        &self,
        key: u64,
        notes: &[model::CardNote],
        (bead, moves): (&str, &[crate::api::StageMove]),
        run: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let now = chrono::Local::now();
        let mut out = div().flex().flex_col().gap_3();
        for entry in activity_order(notes, moves) {
            let ix = match entry {
                Happened::Note(ix) => ix,
                Happened::Move(ix) => {
                    let when = super::providers::when(&moves[ix].at, &now);
                    let ids = move_words(&moves[ix], str::to_string);
                    let shown = move_words(&moves[ix], |stage| match self.model.as_ref() {
                        Some(model) => model.stage_shown(bead, stage),
                        None => stage.to_string(),
                    });
                    let words = match when.is_empty() {
                        true => shown.clone(),
                        false => format!("{shown} · {when}"),
                    };
                    let line = div()
                        .debug_selector(move || format!("bead moved {ix}"))
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(words);
                    let key = format!("bead move {bead} {ix}");
                    out = out.child(ui::named(line, key, &shown, &ids));
                    continue;
                }
            };
            let note = &notes[ix];
            let when = super::providers::when(&note.at, &now);
            let mut block = div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap_x_2()
                        .child(
                            div()
                                .text_size(rems(TYPE_BODY))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(note.author.clone()),
                        )
                        .when(!when.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_size(rems(TYPE_META))
                                    .text_color(palette.faint)
                                    .child(when),
                            )
                        }),
                )
                .child(read_text().child(select::text(
                    expanded_text_key(key, "note", ix, &note.text),
                    note.text.clone(),
                    &self.selection,
                )));
            // Where more than one of them opens through a view that is unset
            // or not reached, the rows keep their label without the
            // sentence, which stands once under them.
            let once = self.note_sentence_once(&note.files);
            for file in &note.files {
                block = block.child(self.picture(file, run, once, palette, cx));
            }
            if once {
                block = block.child(self.note_view_sentence(ix, palette, cx));
            }
            out = out.child(block);
        }
        div()
            .flex()
            .flex_col()
            .child(match moves.is_empty() {
                true => section_label("bead notes", "Notes", palette),
                false => section_label("bead activity", "Activity", palette),
            })
            .child(out)
    }

    /// The bead whole, expanded in place: its body, notes and about-beads.
    /// A design bead's document is named by path and branch, not fetched.
    pub(crate) fn expanded_body(
        &self,
        card_key: u64,
        content: Expanded<'_>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let Expanded {
            body,
            notes,
            about,
            doc,
        } = content;
        let mut out = div().flex().flex_col();
        if !body.is_empty() {
            out = out.child(read_text().child(select::text(
                expanded_text_key(card_key, "body", 0, body),
                body.to_string(),
                &self.selection,
            )));
        }
        if !notes.is_empty() {
            out = out.child(self.notes_block(card_key, notes, ("", &[]), true, palette, cx));
        }
        if !about.is_empty() {
            out = out
                .child(section_label("bead about", "Related Beads", palette))
                .children(about.iter().map(|bead| {
                    let shown = match self.model.as_ref() {
                        Some(model) => model.stage_shown(&bead.id, &bead.stage),
                        None => bead.stage.clone(),
                    };
                    let line = if bead.title.is_empty() {
                        format!("{} · {shown}", bead.id)
                    } else {
                        format!("{} · {} · {shown}", bead.id, bead.title)
                    };
                    let line = div().text_size(rems(TYPE_BODY)).child(line);
                    ui::named(
                        line,
                        format!("about stage {}", bead.id),
                        &shown,
                        &bead.stage,
                    )
                }));
        }
        if !doc.is_empty() {
            out = out.child(
                div()
                    .pt_2()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .child(format!("Document: {doc}")),
            );
        }
        out
    }
}

/// What happened to a bead: a note, or a stage change, by its own index.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Happened {
    Note(usize),
    Move(usize),
}

/// A bead's notes and stage changes, the newest first. With no change the
/// notes stand as they were served, the last first; else both go by the
/// instant, since two stamps may be of different zones.
pub(crate) fn activity_order(
    notes: &[model::CardNote],
    moves: &[crate::api::StageMove],
) -> Vec<Happened> {
    let mut all: Vec<_> = (0..notes.len()).rev().map(Happened::Note).collect();
    if !moves.is_empty() {
        all.extend((0..moves.len()).rev().map(Happened::Move));
        all.sort_by_cached_key(|one| {
            let at = match *one {
                Happened::Note(ix) => &notes[ix].at,
                Happened::Move(ix) => &moves[ix].at,
            };
            std::cmp::Reverse(chrono::DateTime::parse_from_rfc3339(at).ok())
        });
    }
    all
}

/// One stage change in words: where from and to, by which outcome, and what
/// the flow would have taken where another was picked. `called` is what a
/// stage of the bead's line is called.
pub(crate) fn move_words(moved: &crate::api::StageMove, called: impl Fn(&str) -> String) -> String {
    let way = match moved.from.is_empty() {
        true => format!("To {}", called(&moved.to)),
        false => format!("{} → {}", called(&moved.from), called(&moved.to)),
    };
    let mut parts = vec![way];
    if !moved.outcome.is_empty() {
        parts.push(moved.outcome.clone());
    }
    if !moved.instead_of.is_empty() {
        parts.push(format!("instead of {}", called(&moved.instead_of)));
    }
    model::plain(&parts.join(" · "))
}

/// Who is at work on a bead now: the group, the agent and its model, and
/// since when. None where the yard names no group.
pub(crate) fn at_work_words(
    session: &crate::api::BeadSession,
    now: &chrono::DateTime<chrono::Local>,
) -> Option<String> {
    if session.group.is_empty() {
        return None;
    }
    let mut parts = vec![format!("At work: {}", session.group)];
    parts.extend(
        [&session.kind, &session.model, &session.state]
            .into_iter()
            .filter(|part| !part.is_empty())
            .cloned(),
    );
    let since = super::providers::when(&session.started_at, now);
    if !since.is_empty() {
        parts.push(format!("since {since}"));
    }
    Some(model::plain(&parts.join(" · ")))
}

/// The bead's page in the yard's web view.
const OPEN_IN_BROWSER: &str = "Open in Browser";

/// Text a person came to read, at its own size and leading.
fn read_text() -> Div {
    div()
        .text_size(rems(TYPE_READ))
        .line_height(rems(TYPE_READ * LINE_READ))
}

/// Whether the crew's newest note stands as one line over a bead's `body` as
/// it is shown, with its `notes` under it, on its page and on its Decide card:
/// not where it is the newest of them and the body is short, since the same
/// words then stand right under it.
pub(super) fn crew_note_leads(body: &str, notes: &[CardNote], note: &model::CrewNote) -> bool {
    let newest =
        (notes.last()).is_some_and(|last| last.author == note.author && last.at == note.at);
    let long = body.lines().count() > CREW_NOTE_LINES || body.chars().count() > CREW_NOTE_CHARS;
    !newest || long
}

/// The body under which the newest note is still in view with the title, in
/// lines and in characters.
const CREW_NOTE_LINES: usize = 20;
const CREW_NOTE_CHARS: usize = 900;

/// The newest note a crew member wrote on a bead, as one faint line under
/// the bead's head and over its Decide card's Activity: `who: its first
/// line · when`, the words cut at the line's end and the time kept, so that
/// the person sees whether one of the crew is on it, and since when,
/// without reading the notes.
pub(crate) fn crew_note_line(bead: &str, note: &model::CrewNote, palette: Palette) -> Div {
    let when = super::providers::when(&note.at, &chrono::Local::now());
    let bead = bead.to_string();
    div()
        .debug_selector(move || format!("crew note {bead}"))
        .w_full()
        .min_w_0()
        .flex()
        .text_size(rems(TYPE_BODY))
        .text_color(palette.faint)
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(format!("{}: {}", note.author, note.line)),
        )
        .when(!when.is_empty(), |el| {
            el.child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .child(format!("\u{a0}\u{b7} {when}")),
            )
        })
}
