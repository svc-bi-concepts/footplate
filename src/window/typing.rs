//! Typing into the pane that a session's screen shows (`screen.rs`): turned
//! on by the head's Type or its key, after the system's unlock, and from then
//! on the window's keys are the pane's until typing ends. The yard types them
//! (`TypeSession`), and checks before each that the pane still runs what the
//! window saw and asks what it showed (docs/api.md of the yardr repository,
//! "Typing into a session's pane").
//!
//! What a key becomes, what waits and goes together, and which rows go with it
//! are plain rules, tested with no window. Nothing typed is logged, kept past
//! its call or put in an error, and no type that holds it has a `Debug`.

use std::cell::Cell;
use std::collections::VecDeque;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Bounds, Context, Div, ElementInputHandler, Entity, EntityInputHandler,
    Focusable as _, InputPreference, Keystroke, KeystrokeEvent, Pixels, Point, SharedString,
    Subscription, Task, UTF16Selection, WeakEntity, Window, canvas, deferred, div, prelude::*, px,
    size,
};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use sha2::{Digest as _, Sha256};

use super::Footplate;
use super::keys::SECONDARY;
use super::screen::{ScreenOpen, Shown};
use super::ui;
use crate::ansi::Span;
use crate::api::{self, PaneKey, PaneKeys};
use crate::theme::Palette;
use crate::{model, select, unlock};

/// How long the window must have shown the rows that go with a key: a question
/// that comes up under the finger is newer, and the yard refuses the key.
const SHOWN_BEFORE: Duration = Duration::from_millis(400);

/// The least between the starts of two calls.
const BETWEEN: Duration = Duration::from_millis(100);

/// Typing ends after this long without a key.
pub(crate) const IDLE: Duration = Duration::from_secs(10 * 60);

/// What one call takes at most.
const THINGS_MAX: usize = 100;
const TEXT_MAX: usize = 8 << 10;

const QUESTION_CHANGED: &str = "Not sent: the screen asks something new. Look, then press again.";
const NOT_READING: &str = "Not sent: the program is not taking keys.";
const CREW_TEXT: &str = "Write to them by mail: it is kept there.";
const ONE_LINE: &str = "Only one line can be pasted here.";
const TOO_LONG: &str = "That is too long to paste here.";
const PROGRAM_ENDED: &str =
    "The program in this pane has ended. Some of your text may be on the shell's line.";
const NO_ANSWER: &str = "The yard did not answer. Look at the pane before you type again.";
/// The name's field in the head: room for a session's longest name and the
/// words round it.
const NAME_FIELD: f32 = 220.;

const UNSEALED: &str = "Typing needs a sealed device. Pair this one again with the yard's QR code.";

/// The key that turns typing on and off, as the hints name it.
pub(crate) fn typing_key() -> String {
    format!("{SECONDARY}+shift+k")
}

/// What the head says while typing is on.
pub(super) fn typing_words() -> String {
    format!("Your keys go to the pane  ·  {} to stop", typing_key())
}

/// The marks of a screen's rows, from the pane's top.
type Rows = Arc<[String]>;

/// The mark by which the window and the yard compare a row: the first 16
/// bytes, in hex, of the SHA-256 of its text without the cursor's mark and the
/// white space around it, and nothing for a row with nothing else.
fn mark(row: &str) -> String {
    let row = row
        .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '❯' | '›'))
        .trim_end();
    if row.is_empty() {
        return String::new();
    }
    Sha256::digest(row.as_bytes())[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn marks(lines: &[Vec<Span>]) -> Rows {
    lines
        .iter()
        .map(|line| {
            mark(
                &line
                    .iter()
                    .map(|span| span.text.as_str())
                    .collect::<String>(),
            )
        })
        .collect()
}

/// The rows the window showed, with when each set came up. None is kept that a
/// key pressed from now on cannot need.
#[derive(Default)]
struct Seen(VecDeque<(Instant, Rows)>);

impl Seen {
    fn note(&mut self, at: Instant, rows: Rows) {
        self.0.push_back((at, rows));
        self.before(at);
    }

    /// The newest rows that had stood long enough at `press`, none where none
    /// had.
    fn before(&mut self, press: Instant) -> Rows {
        let stood = |at: &Instant| press.saturating_duration_since(*at) >= SHOWN_BEFORE;
        while self.0.get(1).is_some_and(|(at, _)| stood(at)) {
            self.0.pop_front();
        }
        match self.0.front() {
            Some((at, rows)) if stood(at) => rows.clone(),
            _ => Rows::default(),
        }
    }
}

/// One thing that waits to be sent, with the rows that go with it.
struct Wait {
    thing: PaneKey,
    rows: Rows,
    paste: bool,
}

/// What was typed and not sent yet, in order.
#[derive(Default)]
struct Waiting(VecDeque<Wait>);

impl Waiting {
    fn push(&mut self, thing: PaneKey, rows: Rows, paste: bool) {
        if let PaneKey::Text(more) = &thing
            && !paste
            && let Some(Wait {
                thing: PaneKey::Text(text),
                paste: false,
                ..
            }) = self.0.back_mut()
        {
            return text.push_str(more);
        }
        self.0.push_back(Wait { thing, rows, paste });
    }

    /// The next call's: a paste alone, or as many of the keys before the next
    /// paste as one call takes, with the rows of the first of them.
    fn next(&mut self, program: &str) -> Option<PaneKeys> {
        let first = self.0.front()?;
        let (rows, sentence) = (first.rows.clone(), first.paste);
        let mut keys = Vec::new();
        if sentence {
            keys.extend(self.0.pop_front().map(|wait| wait.thing));
        }
        let mut room = TEXT_MAX;
        while !sentence
            && keys.len() < THINGS_MAX
            && let Some(wait) = self.0.front_mut().filter(|wait| !wait.paste)
        {
            if let PaneKey::Text(text) = &mut wait.thing {
                if text.len() > room {
                    let rest = text.split_off(text.floor_char_boundary(room));
                    let part = std::mem::replace(text, rest);
                    if !part.is_empty() {
                        keys.push(PaneKey::Text(part));
                    }
                    break;
                }
                room -= text.len();
            }
            keys.extend(self.0.pop_front().map(|wait| wait.thing));
        }
        Some(PaneKeys {
            sentence,
            program: program.to_string(),
            rows,
            keys,
        })
    }
}

/// What a key pressed while typing is.
enum Taken {
    /// Not the pane's by itself: text, which comes back by the input handler,
    /// or a key of the window's or the system's.
    Not,
    /// The pane's, but the yard has no name for it.
    Nameless,
    Paste,
    Typed(PaneKey),
}

/// What the key is, on a Mac or elsewhere. A key's name is docs/api.md's.
fn taken(stroke: &Keystroke, mac: bool) -> Taken {
    let mods = stroke.modifiers;
    let secondary = match mac {
        true => mods.platform && !mods.control && !mods.alt,
        false => mods.control && !mods.platform && !mods.alt,
    };
    let key = match stroke.key.as_str() {
        "escape" => "esc",
        key => key,
    };
    if stroke.is_modifier_key() || (secondary && mods.shift && key == "k") {
        return Taken::Not;
    }
    // With shift where Ctrl+V is the pane's own key.
    if secondary && key == "v" && mods.shift != mac {
        return Taken::Paste;
    }
    // Cmd belongs to footplate on a Mac, including combinations whose base
    // key would otherwise be one of the pane's named keys.
    if mac && mods.platform {
        return Taken::Not;
    }
    if mods.platform {
        return match mac {
            true => Taken::Not,
            false => Taken::Nameless,
        };
    }
    let named = |name: &str| {
        let mut said = String::new();
        for (held, word) in [
            (mods.control, "ctrl+"),
            (mods.alt, "alt+"),
            (mods.shift, "shift+"),
        ] {
            if held {
                said.push_str(word);
            }
        }
        Taken::Typed(PaneKey::Key(said + name))
    };
    let chorded = mods.control || mods.alt;
    match key {
        "enter" | "tab" | "esc" => named(key),
        "backspace" | "up" | "down" | "left" | "right" | "home" | "end" | "insert" | "delete"
        | "pageup" | "pagedown" | "f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f7" | "f8" | "f9"
        | "f10" | "f11" | "f12" => match (chorded, mods.shift) {
            (false, false) => named(key),
            (true, _) if key == "backspace" => named(key),
            _ => Taken::Nameless,
        },
        _ if !chorded => Taken::Not,
        "space" => named(key),
        _ => {
            let sign = |text: &str| text.len() == 1 && text.as_bytes()[0].is_ascii_graphic();
            match stroke.key_char.as_deref() {
                // `@`, `[` and `|` are behind Option on many keyboards.
                Some(typed) if mac && !mods.control && sign(typed) => {
                    Taken::Typed(PaneKey::Text(typed.to_string()))
                }
                _ if sign(key) => named(&key.to_ascii_lowercase()),
                _ => Taken::Nameless,
            }
        }
    }
}

/// Whether the yard would find a line break or another control character.
fn breaks(text: &str) -> bool {
    text.contains(|c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

/// What the head says of a call that was stopped, and whether typing ends
/// with it. None where all of it was typed.
fn stopped(answer: api::Result<api::PaneTyped>) -> Option<(String, bool)> {
    let (words, ends) = match answer {
        Ok(api::PaneTyped { refused: None, .. }) => return None,
        Ok(api::PaneTyped {
            refused: Some(word),
            says,
        }) => match word.as_str() {
            "question_changed" => (QUESTION_CHANGED, false),
            "not_reading" => (NOT_READING, false),
            "crew_text" => (CREW_TEXT, false),
            "line_break" => (ONE_LINE, false),
            "program_ended" => (PROGRAM_ENDED, true),
            _ => return Some((says.unwrap_or(word), false)),
        },
        // A sealed answer that stops coming is said as a read's, whatever the
        // call was: this one may have run.
        Err(err)
            if model::answer_lost(&err) || matches!(err, api::Error::Slow { sent: true, .. }) =>
        {
            (NO_ANSWER, true)
        }
        Err(err) => return Some((err.to_string(), true)),
    };
    Some((words.to_string(), ends))
}

/// Typing, while it is on. It ends with this.
pub(super) struct Typing {
    /// The program that was in front as it began, which every call names.
    program: String,
    pub(super) text: Entity<PaneText>,
    _keys: Subscription,
    seen: Seen,
    /// Lines came that no frame of the window has shown yet.
    pub(super) fresh: bool,
    waiting: Waiting,
    pause: Option<Task<()>>,
    _idle: Task<()>,
}

/// The name asked for before typing, where the system has no unlock, and the
/// program that was in front at the press.
pub(super) struct Naming {
    program: String,
    field: Entity<InputState>,
}

/// The pane's text input, as gpui's input handler: all text comes this way,
/// typed plainly, by a compose sequence or by an input method. What an input
/// method has in progress is only kept and drawn; it goes once it is finished.
pub(super) struct PaneText {
    window: WeakEntity<Footplate>,
    marked: Option<String>,
    /// Where the pane's cursor is drawn, if it is.
    caret: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl PaneText {
    fn commit(&mut self, text: String, cx: &mut Context<Self>) {
        let from = cx.entity_id();
        self.window
            .update(cx, |this, cx| this.text_typed(from, text, cx))
            .ok();
    }

    fn mark(&mut self, text: Option<String>, cx: &mut Context<Self>) {
        self.marked = text;
        self.window.update(cx, |_, cx| cx.notify()).ok();
    }
}

impl EntityInputHandler for PaneText {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let at = self.marked_text_range(window, cx).map_or(0, |r| r.end);
        Some(UTF16Selection {
            range: at..at,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (self.marked.as_ref()).map(|text| 0..text.encode_utf16().count())
    }

    /// The text in progress stays as it stands: it is finished.
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.marked.take() {
            self.commit(text, cx);
        }
    }

    fn paste(&mut self, _: gpui::ClipboardItem, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.marked.is_some() {
            self.mark(None, cx);
        }
        self.commit(text.to_string(), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mark((!text.is_empty()).then(|| text.to_string()), cx);
    }

    /// Where an input method stands its candidates: at the pane's cursor, or
    /// at the foot of the pane where the program hides it.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        element: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some((self.caret.get()).unwrap_or(Bounds::new(element.bottom_left(), size(px(1.), px(1.)))))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Footplate {
    /// Whether the window's keys are a pane's.
    pub(crate) fn typing_on(&self) -> bool {
        (self.screen_open.as_ref()).is_some_and(|open| open.typing.is_some())
    }

    /// The head's Type and Stop, and their key.
    pub(crate) fn toggle_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        if open.typing.is_some() || open.naming.is_some() {
            return self.end_typing(None, cx);
        }
        let Some(program) = open.typeable().map(str::to_string) else {
            return;
        };
        if (self.client.as_ref()).is_some_and(|client| client.is_remote() && !client.sealed()) {
            open.said = Some(UNSEALED.into());
            return cx.notify();
        }
        if !self.unlock_available() {
            return self.ask_name(program, window, cx);
        }
        let Some(open) = self.screen_open.as_mut().filter(|open| !open.unlocking) else {
            return;
        };
        open.unlocking = true;
        let (screen, focused) = (open.same.clone(), window.focused(cx));
        let reason = unlock::type_reason(&open.session, &self.yard);
        let over = {
            let screen = screen.clone();
            move |this: &mut Self| {
                if let Some(open) = this.screen_open.as_mut().filter(|open| open.is(&screen)) {
                    open.unlocking = false;
                }
            }
        };
        let cancelled = over.clone();
        self.unlock_then(
            self.session,
            reason,
            cx,
            move |this, _, cx| {
                over(this);
                let (this, handle) = (cx.weak_entity(), this.handle);
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        this.update(cx, |this, cx| {
                            // Where the keys went elsewhere meanwhile, they
                            // are not taken from there.
                            if window.focused(cx) == focused {
                                this.begin_typing(&screen, program, window, cx);
                            }
                        })
                    });
                });
            },
            move |this, _, _| cancelled(this),
        );
    }

    /// Asks in the head for the name it shows, where the system has no unlock.
    fn ask_name(&mut self, program: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        let words = format!("Type {} to begin", open.session);
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(words));
        cx.subscribe_in(
            &field,
            window,
            |this, field, event: &InputEvent, window, cx| {
                let Some(open) = this.screen_open.as_mut() else {
                    return;
                };
                let Some(program) = (open.naming.as_ref())
                    .filter(|naming| naming.field == *field)
                    .map(|naming| naming.program.clone())
                else {
                    return;
                };
                if !matches!(event, InputEvent::PressEnter { .. }) {
                    return;
                }
                if field.read(cx).value().trim() != open.session {
                    open.said = Some(format!("That is not the name. Type {}.", open.session));
                    return cx.notify();
                }
                let screen = open.same.clone();
                this.begin_typing(&screen, program, window, cx);
            },
        )
        .detach();
        window.focus(&field.focus_handle(cx), cx);
        open.said = None;
        open.naming = Some(Naming { program, field });
        cx.notify();
    }

    /// Typing begins, where the screen is the one it was asked for on and is
    /// still live on the program it was asked for.
    fn begin_typing(
        &mut self,
        screen: &Rc<()>,
        program: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.weak_entity();
        let idle = Self::typing_idles(cx);
        let Some(open) = self.screen_open.as_mut().filter(|open| open.is(screen)) else {
            return;
        };
        if open.typeable() != Some(program.as_str()) {
            return self.end_typing(None, cx);
        }
        let keys = cx.intercept_keystrokes({
            let this = this.clone();
            move |event, window, cx| {
                this.update(cx, |this, cx| this.key_typed(event, window, cx))
                    .ok();
            }
        });
        window.focus(&self.pane_focus, cx);
        open.said = None;
        open.naming = None;
        open.typing = Some(Typing {
            program,
            text: cx.new(|_| PaneText {
                window: this,
                marked: None,
                caret: Rc::default(),
            }),
            _keys: keys,
            seen: Seen::default(),
            fresh: true,
            waiting: Waiting::default(),
            pause: None,
            _idle: idle,
        });
        cx.notify();
    }

    /// Typing ends, or is asked for no more, and what waits is dropped. The
    /// window has the keys again by its next frame ([`Self::sync_typing`]),
    /// unless something took them since. `said` is why, where it was not the
    /// person's doing.
    pub(super) fn end_typing(&mut self, said: Option<&str>, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        cx.notify();
        if open.typing.take().is_some() {
            if let Some(said) = said {
                open.said = Some(said.to_string());
            }
            return;
        }
        let Some(naming) = open.naming.take() else {
            return;
        };
        let field = naming.field.focus_handle(cx);
        let (back, handle) = (self.focus.clone(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                if field.is_focused(window) {
                    window.focus(&back, cx);
                }
            });
        });
    }

    /// The stream named the program in front: typing ends with another one, or
    /// with none.
    pub(super) fn program_told(&mut self, program: Option<String>, cx: &mut Context<Self>) {
        let Some(open) = self.screen_open.as_mut() else {
            return;
        };
        if open.program == program {
            return;
        }
        open.program = program;
        cx.notify();
        self.end_typing(Some(PROGRAM_ENDED), cx);
    }

    /// At each frame's start: typing whose keys went elsewhere in the window
    /// is over, and the rows this frame shows for the first time are noted.
    /// With typing over the pane has no use for the keys, also where a box
    /// that shut gave them back to it.
    pub(super) fn sync_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let has = self.pane_focus.is_focused(window);
        let typing = (self.screen_open.as_mut())
            .and_then(|open| open.typing.as_mut().map(|typing| (typing, &open.shown)));
        let Some((typing, shown)) = typing else {
            if has {
                window.focus(&self.focus, cx);
            }
            return;
        };
        if !has {
            return self.end_typing(None, cx);
        }
        if typing.fresh
            && let Shown::Here(screen) = shown
        {
            typing.fresh = false;
            let now = cx.background_executor().now();
            typing.seen.note(now, marks(&screen.lines));
        }
    }

    fn typing_idles(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(IDLE).await;
            this.update(cx, |this, cx| this.end_typing(None, cx)).ok();
        })
    }

    /// A key, before any binding of the window's sees it.
    fn key_typed(&mut self, event: &KeystrokeEvent, window: &Window, cx: &mut Context<Self>) {
        let Some(typing) = (self.screen_open.as_ref()).and_then(|open| open.typing.as_ref()) else {
            return;
        };
        // What an input method is at work on is its own, and AltGr is told as
        // Ctrl and Alt on Windows, where it types a character.
        if !self.pane_focus.is_focused(window)
            || event.input_preference == InputPreference::CharacterInput
            || typing.text.read(cx).marked.is_some()
        {
            return;
        }
        match taken(&event.keystroke, cfg!(target_os = "macos")) {
            Taken::Not => return,
            Taken::Nameless => {}
            Taken::Paste => {
                let text = cx.read_from_clipboard().and_then(|item| item.text());
                match text.unwrap_or_default() {
                    text if text.is_empty() => {}
                    text if breaks(&text) => self.typing_refused(ONE_LINE.into(), cx),
                    text if text.len() > TEXT_MAX => self.typing_refused(TOO_LONG.into(), cx),
                    text => self.type_in(PaneKey::Text(text), true, cx),
                }
            }
            Taken::Typed(key) => self.type_in(key, false, cx),
        }
        cx.stop_propagation();
    }

    /// Text that came by the input handler `from`.
    fn text_typed(&mut self, from: gpui::EntityId, text: String, cx: &mut Context<Self>) {
        let typing = (self.screen_open.as_ref()).and_then(|open| open.typing.as_ref());
        if text.is_empty() || typing.is_none_or(|typing| typing.text.entity_id() != from) {
            return;
        }
        match breaks(&text) {
            true => self.typing_refused(ONE_LINE.into(), cx),
            false => self.type_in(PaneKey::Text(text), false, cx),
        }
    }

    fn type_in(&mut self, thing: PaneKey, paste: bool, cx: &mut Context<Self>) {
        let (now, idle) = (cx.background_executor().now(), Self::typing_idles(cx));
        let Some(typing) = (self.screen_open.as_mut()).and_then(|open| open.typing.as_mut()) else {
            return;
        };
        let rows = typing.seen.before(now);
        typing.waiting.push(thing, rows, paste);
        typing._idle = idle;
        self.send_typed(cx);
    }

    /// Something was not typed: what waits behind it is dropped.
    fn typing_refused(&mut self, words: String, cx: &mut Context<Self>) {
        if let Some(open) = self.screen_open.as_mut() {
            open.said = Some(words);
            if let Some(typing) = open.typing.as_mut() {
                typing.waiting.0.clear();
            }
        }
        cx.notify();
    }

    /// Sends what waits, where no call is out and the last did not start just
    /// now.
    fn send_typed(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let Some(open) = self.screen_open.as_mut().filter(|open| !open.type_out) else {
            return;
        };
        let Some(typing) = open.typing.as_mut().filter(|t| t.pause.is_none()) else {
            return;
        };
        if self.client.is_none() || typing.waiting.0.is_empty() {
            return;
        }
        let since = open
            .type_started
            .map(|at| now.saturating_duration_since(at));
        if let Some(rest) = since.and_then(|since| BETWEEN.checked_sub(since))
            && !rest.is_zero()
        {
            typing.pause = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(rest).await;
                this.update(cx, |this, cx| {
                    let open = this.screen_open.as_mut();
                    if let Some(typing) = open.and_then(|open| open.typing.as_mut()) {
                        typing.pause = None;
                    }
                    this.send_typed(cx);
                })
                .ok();
            }));
            return;
        }
        let Some(keys) = typing.waiting.next(&typing.program) else {
            return;
        };
        open.type_started = Some(now);
        open.type_out = true;
        // Words that stood as the call went are answered by its going through,
        // and words said since are not.
        let (screen, session, said) =
            (open.same.clone(), open.session.clone(), open.said.is_some());
        self.ask(
            cx,
            move |client, _| client.type_session(&session, &keys),
            move |this, answer, cx| {
                let Some(open) = this.screen_open.as_mut().filter(|open| open.is(&screen)) else {
                    return;
                };
                open.type_out = false;
                match stopped(answer) {
                    None => {
                        if said {
                            open.said = None;
                            cx.notify();
                        }
                        this.send_typed(cx);
                    }
                    Some((words, ends)) => {
                        this.typing_refused(words, cx);
                        if ends {
                            this.end_typing(None, cx);
                        }
                    }
                }
            },
        );
    }

    /// What stands in the head for typing: the name's field, where one is
    /// asked for, and Type or Stop, where the pane takes keys.
    pub(super) fn typing_controls(
        &self,
        open: &ScreenOpen,
        dark: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if open.typeable().is_none() {
            return Vec::new();
        }
        let on = open.typing.is_some();
        let (word, tip) = match on {
            true => ("Stop", "Take the keys back"),
            false => ("Type", "Type into this pane"),
        };
        let tip = SharedString::from(format!("{tip}  ·  {}", typing_key()));
        let name = open.naming.as_ref().map(|naming| {
            div()
                .debug_selector(|| "screen type name".to_string())
                .flex_none()
                .w(px(NAME_FIELD))
                .child(ui::input(&naming.field).small())
                .into_any_element()
        });
        // Drawn here and not by the kit's Button, as the close button is.
        let button = div()
            .id("screen type")
            .debug_selector(|| "screen type".to_string())
            .flex_none()
            .px_2()
            .py(px(3.))
            .rounded_md()
            .border_1()
            .border_color(dark.strong)
            .bg(dark.raised)
            .text_sm()
            .cursor_pointer()
            .hover(|style| style.bg(dark.hover))
            .active(|style| style.top(px(1.)))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_typing(window, cx)))
            .child(word)
            .into_any_element();
        name.into_iter().chain([button]).collect()
    }

    /// The screen's body while typing: the ring round it, which moves nothing,
    /// the input handler its text comes by, and at the foot the text in
    /// progress of a program that hides its cursor.
    pub(super) fn typing_body(
        &self,
        open: &ScreenOpen,
        dark: Palette,
        body: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(typing) = open.typing.as_ref() else {
            return body;
        };
        let (focus, text) = (self.pane_focus.clone(), typing.text.clone());
        let cursor = match &open.shown {
            Shown::Here(screen) => (screen.lines.iter().flatten()).any(|span| span.style.cursor),
            _ => false,
        };
        let composing = (!cursor).then(|| Self::composing(open, dark, cx)).flatten();
        body.relative().child(
            div()
                .debug_selector(|| "screen ring".to_string())
                .absolute()
                .inset_0()
                .border_2()
                // Quiet while another program has the keys.
                .border_color(if self.front { dark.accent } else { dark.strong })
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            let handler = ElementInputHandler::new(bounds, text.clone());
                            window.handle_input(&focus, handler, cx);
                        },
                    )
                    .size_full(),
                )
                .children(composing.map(|text| text.absolute().bottom_1().left_4())),
        )
    }

    /// The pane while typing has the keys: a press in it leaves them there.
    pub(super) fn typing_focus(&self, open: &ScreenOpen, pane: Div) -> Div {
        match open.typing.is_some() {
            true => pane.track_focus(&self.pane_focus),
            false => pane,
        }
    }

    /// What stands on the pane's cursor while typing: its place, noted for an
    /// input method's candidates, and the text that is in progress there.
    pub(super) fn typing_cursor(
        open: &ScreenOpen,
        dark: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(typing) = open.typing.as_ref() else {
            return Vec::new();
        };
        let caret = typing.text.read(cx).caret.clone();
        let place = canvas(move |bounds, _, _| caret.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .inset_0();
        let mut on = vec![place.into_any_element()];
        on.extend(
            Self::composing(open, dark, cx)
                .map(|text| deferred(text.absolute().top_0().left_0()).into_any_element()),
        );
        on
    }

    /// The text an input method has in progress, underlined.
    pub(super) fn composing(
        open: &ScreenOpen,
        dark: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let typing = open.typing.as_ref()?;
        let marked = typing.text.read(cx).marked.clone()?;
        Some(
            div()
                .debug_selector(|| "screen composing".to_string())
                .whitespace_nowrap()
                .when_some(select::mono(cx), |text, mono| text.font_family(mono))
                .bg(dark.raised)
                .text_color(dark.text)
                .underline()
                .child(marked),
        )
    }

    /// The two shots of typing: begun past no unlock once the stream names the
    /// program, and in the refused one with a key pressed. A debug build's
    /// alone.
    #[cfg(all(debug_assertions, unix))]
    pub(super) fn shot_typing(&mut self, cx: &mut Context<Self>) {
        let shot = std::env::var("FOOTPLATE_SHOT").unwrap_or_default();
        let refused = match shot.as_str() {
            "screen-typing" => false,
            "screen-typing-refused" => true,
            _ => return,
        };
        let handle = self.handle;
        cx.spawn(async move |this, cx| {
            let on = |cx: &mut gpui::AsyncApp| {
                handle.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| {
                        let open = this.screen_open.as_ref()?;
                        let (screen, program) = (open.same.clone(), open.typeable()?.to_string());
                        this.begin_typing(&screen, program, window, cx);
                        Some(())
                    })
                    .ok()?
                })
            };
            while !matches!(on(cx), Ok(Some(()))) {
                cx.background_executor().timer(BETWEEN).await;
            }
            if refused {
                this.update(cx, |this, cx| {
                    this.type_in(PaneKey::Text("1".into()), false, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    /// The caret is told anew by each frame that draws one.
    pub(super) fn typing_caret_gone(open: &ScreenOpen, cx: &mut Context<Self>) {
        if let Some(typing) = open.typing.as_ref() {
            typing.text.read(cx).caret.set(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Keystroke, OperatingSystem};
    use serde::Deserialize;

    use super::*;

    /// The yard's own rows with their marks, copied from the yardr repository
    /// (internal/runner/herdr/testdata/type/rows.json): the yard compares the
    /// window's marks with its own.
    #[test]
    fn a_row_s_mark_is_the_yard_s() {
        #[derive(Deserialize)]
        struct Row {
            row: String,
            mark: String,
        }
        let rows: Vec<Row> =
            serde_json::from_str(include_str!("../fixtures/type-rows.json")).unwrap();
        assert!(rows.len() > 10);
        for Row { row, mark: said } in rows {
            assert_eq!(mark(&row), said, "{row:?}");
        }
        // A row is what it reads, however it is painted.
        let screen = crate::ansi::parse("\u{1b}[1m❯ 1\u{1b}[0m. Yes\n\n");
        assert_eq!(marks(&screen.lines)[0], mark("  1. Yes"));
    }

    #[test]
    fn a_key_takes_the_rows_that_had_stood_a_moment() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let rows = |word: &str| -> Rows { vec![word.to_string()].into() };
        let mut seen = Seen::default();
        assert!(seen.before(at(0)).is_empty());
        seen.note(at(0), rows("a"));
        assert!(seen.before(at(399)).is_empty());
        assert_eq!(seen.before(at(400)), rows("a"));
        seen.note(at(1000), rows("b"));
        seen.note(at(1100), rows("c"));
        assert_eq!(seen.before(at(1399)), rows("a"));
        assert_eq!(seen.before(at(1450)), rows("b"));
        assert_eq!(seen.before(at(1500)), rows("c"));
        // What no later key can need is not kept.
        assert_eq!(seen.0.len(), 1);
    }

    fn said(keys: &PaneKeys) -> (bool, String, Vec<String>) {
        let keyed = keys.keys.iter().map(|key| match key {
            PaneKey::Text(text) => text.clone(),
            PaneKey::Key(key) => format!("<{key}>"),
        });
        let rows = keys.rows.first().cloned().unwrap_or_default();
        (keys.sentence, rows, keyed.collect())
    }

    #[test]
    fn what_waits_goes_together_in_order_and_a_paste_alone() {
        let rows = |word: &str| -> Rows { vec![word.to_string()].into() };
        let text = |text: &str| PaneKey::Text(text.into());
        let mut waiting = Waiting::default();
        assert!(waiting.next("4711").is_none());
        waiting.push(text("l"), rows("first"), false);
        waiting.push(text("s"), rows("second"), false);
        waiting.push(PaneKey::Key("enter".into()), rows("second"), false);
        waiting.push(text("pasted"), rows("third"), true);
        waiting.push(text("again"), rows("third"), true);
        waiting.push(text("x"), rows("last"), false);
        let mut calls = Vec::new();
        while let Some(call) = waiting.next("4711") {
            assert_eq!(call.program, "4711");
            calls.push(said(&call));
        }
        let call = |sentence, rows: &str, keys: &[&str]| {
            let keys = keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
            (sentence, rows.to_string(), keys)
        };
        assert_eq!(
            calls,
            [
                call(false, "first", &["ls", "<enter>"]),
                call(true, "third", &["pasted"]),
                call(true, "third", &["again"]),
                call(false, "last", &["x"]),
            ]
        );
    }

    #[test]
    fn a_call_takes_no_more_than_the_yard_does() {
        let mut waiting = Waiting::default();
        for _ in 0..THINGS_MAX + 1 {
            waiting.push(PaneKey::Key("up".into()), Rows::default(), false);
        }
        assert_eq!(waiting.next("").unwrap().keys.len(), THINGS_MAX);
        assert_eq!(waiting.next("").unwrap().keys.len(), 1);
        // A text over the limit is cut between two characters.
        let long = "é".repeat(TEXT_MAX / 2 + 10);
        waiting.push(PaneKey::Text("a".into()), Rows::default(), false);
        waiting.push(PaneKey::Text(long.clone()), Rows::default(), false);
        waiting.push(PaneKey::Key("enter".into()), Rows::default(), false);
        let (_, _, first) = said(&waiting.next("").unwrap());
        let (_, _, rest) = said(&waiting.next("").unwrap());
        assert_eq!(first[0].len(), TEXT_MAX - 1);
        assert_eq!(first.concat() + &rest.concat(), format!("a{long}<enter>"));
        assert!(waiting.next("").is_none());
    }

    #[test]
    fn a_key_goes_by_the_yard_s_name_for_it() {
        let is = |source: &str, mac: bool| {
            let os = match mac {
                true => OperatingSystem::Mac,
                false => OperatingSystem::Linux,
            };
            let stroke = Keystroke::parse_with_os(source, os).unwrap();
            match taken(&stroke.with_simulated_ime(), mac) {
                Taken::Not => "not".to_string(),
                Taken::Nameless => "nameless".into(),
                Taken::Paste => "paste".into(),
                Taken::Typed(PaneKey::Text(text)) => format!("text {text}"),
                Taken::Typed(PaneKey::Key(key)) => key,
            }
        };
        for mac in [true, false] {
            for (source, said) in [
                ("escape", "esc"),
                ("enter", "enter"),
                ("shift-enter", "shift+enter"),
                ("tab", "tab"),
                ("shift-tab", "shift+tab"),
                ("up", "up"),
                ("pagedown", "pagedown"),
                ("f5", "f5"),
                ("backspace", "backspace"),
                ("alt-backspace", "alt+backspace"),
                ("ctrl-c", "ctrl+c"),
                ("ctrl-k", "ctrl+k"),
                ("ctrl-space", "ctrl+space"),
                ("ctrl-alt-x", "ctrl+alt+x"),
                ("alt-l", "alt+l"),
                // No name of the yard's.
                ("shift-up", "nameless"),
                ("ctrl-left", "nameless"),
                ("ctrl-é", "nameless"),
                // Text, which comes by the input handler.
                ("a", "not"),
                ("shift-a", "not"),
                ("space", "not"),
                ("é", "not"),
                ("shift", "not"),
                // The window's own.
                ("secondary-shift-k", "not"),
            ] {
                assert_eq!(is(source, mac), said, "{source}, on a Mac {mac}");
            }
        }
        // Option types what is behind it on a Mac, where that is a sign of
        // ASCII, and is Alt for the rest.
        assert_eq!(is("alt-l->@", true), "text @");
        assert_eq!(is("alt-l->¬", true), "alt+l");
        assert_eq!(is("alt-l->@", false), "alt+l");
        assert_eq!(is("cmd-v", true), "paste");
        assert_eq!(is("ctrl-v", true), "ctrl+v");
        assert_eq!(is("cmd-enter", true), "not");
        assert_eq!(is("cmd-shift-tab", true), "not");
        assert_eq!(is("cmd-alt-enter", true), "not");
        assert_eq!(is("cmd-alt-l->@", true), "not");
        assert_eq!(is("cmd-k", true), "not");
        assert_eq!(is("ctrl-shift-v", false), "paste");
        assert_eq!(is("ctrl-v", false), "ctrl+v");
    }

    #[test]
    fn each_refusal_has_its_words() {
        let refused = |word: &str| {
            let says = Some("in the yard's words".to_string());
            let refused = Some(word.to_string());
            stopped(Ok(api::PaneTyped { refused, says }))
        };
        assert_eq!(stopped(Ok(api::PaneTyped::default())), None);
        for (word, words, ends) in [
            ("question_changed", QUESTION_CHANGED, false),
            ("not_reading", NOT_READING, false),
            ("crew_text", CREW_TEXT, false),
            ("line_break", ONE_LINE, false),
            ("program_ended", PROGRAM_ENDED, true),
            ("something_new", "in the yard's words", false),
        ] {
            assert_eq!(refused(word), Some((words.to_string(), ends)), "{word}");
        }
        let slow = api::Error::Slow {
            sent: true,
            idempotent: true,
        };
        assert_eq!(stopped(Err(slow)), Some((NO_ANSWER.into(), true)));
        let unread = api::Error::Protocol("TypeSession".into());
        assert_eq!(stopped(Err(unread)), Some((NO_ANSWER.into(), true)));
        let other = api::Error::Refused {
            code: "error".into(),
            message: "no session".into(),
        };
        let words = other.to_string();
        assert_eq!(stopped(Err(other)), Some((words, true)));
    }
}
