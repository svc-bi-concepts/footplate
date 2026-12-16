//! A kept page painted in the Pages pane (design footplate-fpfs, sections
//! 3.3 and 3.4): where the system's web view is no native view over the
//! window (Linux's WPE WebKit), the page thread paints the page into memory,
//! and the pane draws each frame as a gpui image in the page's element and
//! passes the person's input back in.
//!
//! `Painted` is that page as the pane keeps it (a `pages::Drawn`), over a
//! `Source`: on Linux `wpe::page::PageView`, in a test a stand-in that
//! records what it was asked. Its frames come in on the page's events, the
//! newest kept until the pane paints it; it is acknowledged once drawn, so
//! WebKit paints no faster than the window draws (pacing, 3.3). A layer of
//! the window's draws over it as over any image, so it is never hidden for
//! one; it is unmapped where the sheet or window is hidden or the page
//! stopped.
//!
//! The mappings from gpui's input to WPE's are plain functions, tested on
//! any system: the cursor's CSS name, the buttons, the modifiers, a key's
//! keysym (`wpe::keysym`) and where a frame stands.
//!
//! Only Linux paints a page, so elsewhere the painting is a test's alone.
#![cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, CursorStyle, EntityInputHandler, Keystroke, Modifiers, MouseButton,
    Pixels, Point, RenderImage, Task, UTF16Selection, Window, fill, px, size,
};

use super::pages::{Drawn, Live};
use crate::theme::Palette;
use crate::webview::{Event, Rect};
use crate::wpe;

/// What a painted page asks of the page thread.
pub(crate) trait Source {
    /// The pane's size in logical pixels, and the window's scale.
    fn resize(&self, size: wpe::Size);
    /// The frame painted last was drawn: the next may be painted.
    fn drawn(&self);
    /// The page is in view, or not.
    fn shown(&self, shown: bool);
    /// What the person did in the page.
    fn input(&self, input: wpe::Input);
    /// The window is dark, or light.
    fn dark(&self, dark: bool);
}

#[cfg(target_os = "linux")]
impl Source for wpe::page::PageView {
    fn resize(&self, size: wpe::Size) {
        wpe::page::PageView::resize(self, size)
    }
    fn drawn(&self) {
        wpe::page::PageView::drawn(self)
    }
    fn shown(&self, shown: bool) {
        wpe::page::PageView::shown(self, shown)
    }
    fn input(&self, input: wpe::Input) {
        wpe::page::PageView::input(self, input)
    }
    fn dark(&self, dark: bool) {
        wpe::page::PageView::dark(self, dark)
    }
}

/// What a painted page keeps between frames.
#[derive(Default)]
struct State {
    /// The newest frame, not yet drawn.
    fresh: Option<wpe::Frame>,
    /// The image of the frame drawn last, painted at each frame until a
    /// newer one replaces it.
    image: Option<Arc<RenderImage>>,
    /// A frame was drawn and not yet said to be.
    owed: bool,
    /// The pointer's shape over the page, by its CSS name.
    cursor: Option<String>,
    /// Where the page's caret stands, in its own logical pixels.
    caret: Option<Bounds<Pixels>>,
    /// The size last told to the page.
    size: Option<wpe::Size>,
    /// Whether the page was last told it is in view.
    shown: Option<bool>,
    /// Whether the page was last told the window is dark.
    dark: Option<bool>,
}

/// What a test reads of a painted page: the images it drew, in order, and
/// the ones it let go of.
#[derive(Default)]
pub(crate) struct Trace {
    pub(crate) drawn: Vec<gpui::ImageId>,
    pub(crate) dropped: Vec<gpui::ImageId>,
}

/// A page painted by its `Source`, as the pane keeps it.
pub(crate) struct Painted<S: Source> {
    source: S,
    state: Rc<RefCell<State>>,
    events: async_channel::Receiver<(Instant, Event)>,
    /// Where the image drawn last goes when the page goes: the window lets
    /// go of it at its next frame (`Footplate::sync_page_view`), since a
    /// drop has no window to do it with.
    retired: Rc<RefCell<Vec<Arc<RenderImage>>>>,
    trace: Rc<RefCell<Trace>>,
    _pump: Task<()>,
}

/// A page can tell faster than the pane reads: a bounded tail, the oldest
/// dropped, as the Mac's view keeps.
const EVENT_CAPACITY: usize = 32;

impl<S: Source + 'static> Painted<S> {
    /// A painted page over `source`, whose events come on `told`: its
    /// frames and cursor are kept for the paint, and what the pane hears of
    /// a page (an address asked, the page stopped, the cage not set up) is
    /// told on as the Mac's view tells it. Each frame or cursor draws the
    /// window again.
    pub(crate) fn new(
        source: S,
        told: async_channel::Receiver<wpe::Event>,
        retired: Rc<RefCell<Vec<Arc<RenderImage>>>>,
        trace: Rc<RefCell<Trace>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let state = Rc::new(RefCell::new(State::default()));
        let (tell, events) = async_channel::bounded(EVENT_CAPACITY);
        let kept = state.clone();
        let dropped = events.clone();
        let pump = window.spawn(cx, async move |cx| {
            while let Ok(event) = told.recv().await {
                let event = match event {
                    wpe::Event::Frame(frame) => {
                        kept.borrow_mut().fresh = Some(frame);
                        None
                    }
                    wpe::Event::Cursor(name) => {
                        kept.borrow_mut().cursor = Some(name);
                        None
                    }
                    // The page thread tells a copy only where the person's
                    // copy key asked for it (`wpe::CopyWatch`).
                    wpe::Event::Copied(text) => {
                        let item = gpui::ClipboardItem::new_string(text);
                        if cx.update(|_, cx| cx.write_to_clipboard(item)).is_err() {
                            break;
                        }
                        None
                    }
                    wpe::Event::Caret {
                        x,
                        y,
                        width,
                        height,
                    } => {
                        kept.borrow_mut().caret = Some(caret_bounds(x, y, width, height));
                        None
                    }
                    wpe::Event::Asked(address) => Some(Event::Asked(address)),
                    wpe::Event::Stopped => Some(Event::Stopped),
                    wpe::Event::Failed(why) => Some(Event::Failed(why)),
                };
                if let Some(event) = event
                    && let Err(async_channel::TrySendError::Full(event)) =
                        tell.try_send((Instant::now(), event))
                {
                    let _ = dropped.try_recv();
                    let _ = tell.try_send(event);
                }
                if cx.update(|window, _| window.refresh()).is_err() {
                    break;
                }
            }
        });
        Painted {
            source,
            state,
            events,
            retired,
            trace,
            _pump: pump,
        }
    }
}

impl<S: Source> Drop for Painted<S> {
    fn drop(&mut self) {
        if let Some(image) = self.state.borrow_mut().image.take() {
            self.retired.borrow_mut().push(image);
        }
    }
}

impl<S: Source> Drawn for Painted<S> {
    /// Its size is told as it paints, where the window's scale is known.
    fn place(&self, _: Rect) {}

    /// Unmapped where the sheet or window is hidden, or the page stopped: a
    /// layer draws over the image, so none hides it.
    fn hide(&self, hidden: bool) {
        let mut state = self.state.borrow_mut();
        if state.shown != Some(!hidden) {
            state.shown = Some(!hidden);
            self.source.shown(!hidden);
        }
    }

    /// gpui holds the keys: a press elsewhere moves its focus, and the page
    /// hears of that from its element's focus (`Input::Focus`).
    fn keys_back(&self) {}

    fn events(&self) -> async_channel::Receiver<(Instant, Event)> {
        self.events.clone()
    }

    fn painted(&self) -> bool {
        true
    }

    /// Tells the page its size and the window's look, then draws the newest
    /// frame over the pane's ground in `bounds`, letting go of the image
    /// before it, and says the frame was drawn.
    fn paint(&self, bounds: Bounds<Pixels>, palette: Palette, window: &mut Window) {
        let scale = window.scale_factor();
        let size = page_size(bounds, scale);
        let mut state = self.state.borrow_mut();
        if state.dark != Some(palette.dark) {
            state.dark = Some(palette.dark);
            self.source.dark(palette.dark);
        }
        if state.size != Some(size) {
            state.size = Some(size);
            self.source.resize(size);
        }
        if let Some(frame) = state.fresh.take()
            && let Some(image) = render_image(frame)
        {
            let image = Arc::new(image);
            self.trace.borrow_mut().drawn.push(image.id);
            if let Some(old) = state.image.replace(image) {
                self.trace.borrow_mut().dropped.push(old.id);
                let _ = window.drop_image(old);
            }
            state.owed = true;
        }
        window.paint_quad(fill(bounds, palette.ground));
        if let Some(image) = state.image.clone() {
            let drawn = image.size(0);
            let at = frame_bounds(
                bounds.origin,
                drawn.width.0 as u32,
                drawn.height.0 as u32,
                scale,
            );
            let _ = window.paint_image(bounds, at, Default::default(), image, 0, false);
        }
        if state.owed && state.shown != Some(false) {
            state.owed = false;
            self.source.drawn();
        }
    }

    fn input(&self, input: wpe::Input) {
        self.source.input(input);
    }

    fn cursor(&self) -> Option<CursorStyle> {
        Some(cursor_style(self.state.borrow().cursor.as_deref()))
    }

    fn caret(&self) -> Option<Bounds<Pixels>> {
        self.state.borrow().caret
    }
}

/// The caret WebKit tells, as bounds in the page's own logical pixels; a
/// caret of no width is given one, so that it has somewhere to stand.
pub(crate) fn caret_bounds(x: i32, y: i32, width: i32, height: i32) -> Bounds<Pixels> {
    Bounds::new(
        gpui::point(px(x as f32), px(y as f32)),
        size(px(width.max(1) as f32), px(height.max(0) as f32)),
    )
}

/// An input method's text in progress, as gpui hands it (its selection in
/// UTF-16 units of `text`), in WPE's terms: offsets in characters, as WPE's
/// own input method contexts count them; the selected part underlined, and
/// no underline where none is selected, which WebKit draws as the whole
/// text underlined; the cursor at the selection's start, or the text's end
/// where gpui gives none, as WPE's own Wayland context puts it.
pub(crate) fn preedit(text: &str, selected: Option<Range<usize>>) -> wpe::Preedit {
    // The character a UTF-16 offset falls in or after, counted from the
    // start; past the end is the end.
    let characters = |utf16: usize| {
        let mut units = 0;
        let mut count = 0;
        for c in text.chars() {
            if units >= utf16 {
                break;
            }
            units += c.len_utf16();
            count += 1;
        }
        count as u32
    };
    let end = text.chars().count() as u32;
    let (cursor, underlines) = match selected {
        Some(range) => {
            let (start, stop) = (range.start.min(range.end), range.start.max(range.end));
            let (start, stop) = (characters(start), characters(stop));
            let underlines = match start < stop {
                true => vec![(start, stop)],
                false => Vec::new(),
            };
            (start, underlines)
        }
        None => (end, Vec::new()),
    };
    wpe::Preedit {
        text: text.to_string(),
        underlines,
        cursor,
    }
}

/// A frame's bytes as gpui's image: B, G, R, A, as a `RenderImage` holds
/// them. None where the bytes are not the frame's size.
fn render_image(frame: wpe::Frame) -> Option<RenderImage> {
    let buffer = image::RgbaImage::from_raw(frame.width, frame.height, frame.bytes)?;
    Some(RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// The page's size for an element of `bounds` at the window's `scale`:
/// whole logical pixels, which WebKit multiplies by the scale, fractional
/// ones (sway's 1.5) as they are.
pub(crate) fn page_size(bounds: Bounds<Pixels>, scale: f32) -> wpe::Size {
    wpe::Size {
        width: f32::from(bounds.size.width).round().max(1.) as u32,
        height: f32::from(bounds.size.height).round().max(1.) as u32,
        scale: f64::from(scale),
    }
}

/// Where a frame of `width` by `height` device pixels stands: at its own
/// size from the element's top left, so that until a frame of a new size
/// comes the last one is drawn as it was, the rest the pane's ground.
pub(crate) fn frame_bounds(
    origin: Point<Pixels>,
    width: u32,
    height: u32,
    scale: f32,
) -> Bounds<Pixels> {
    let scale = scale.max(f32::EPSILON);
    Bounds::new(
        origin,
        size(px(width as f32 / scale), px(height as f32 / scale)),
    )
}

/// The pointer's shape for the CSS cursor name WebKit hands: the nearest
/// of gpui's, and the arrow where none fits (a page's own picture of a
/// cursor among them).
pub(crate) fn cursor_style(name: Option<&str>) -> CursorStyle {
    match name.unwrap_or_default() {
        "pointer" => CursorStyle::PointingHand,
        "text" => CursorStyle::IBeam,
        "vertical-text" => CursorStyle::IBeamCursorForVerticalLayout,
        "crosshair" => CursorStyle::Crosshair,
        "grab" => CursorStyle::OpenHand,
        "grabbing" => CursorStyle::ClosedHand,
        "not-allowed" | "no-drop" => CursorStyle::OperationNotAllowed,
        "context-menu" => CursorStyle::ContextualMenu,
        "alias" => CursorStyle::DragLink,
        "copy" => CursorStyle::DragCopy,
        "w-resize" => CursorStyle::ResizeLeft,
        "e-resize" => CursorStyle::ResizeRight,
        "ew-resize" => CursorStyle::ResizeLeftRight,
        "n-resize" => CursorStyle::ResizeUp,
        "s-resize" => CursorStyle::ResizeDown,
        "ns-resize" => CursorStyle::ResizeUpDown,
        "nw-resize" | "se-resize" | "nwse-resize" => CursorStyle::ResizeUpLeftDownRight,
        "ne-resize" | "sw-resize" | "nesw-resize" => CursorStyle::ResizeUpRightDownLeft,
        "col-resize" => CursorStyle::ResizeColumn,
        "row-resize" => CursorStyle::ResizeRow,
        _ => CursorStyle::Arrow,
    }
}

/// WPE's button for gpui's: none for a navigation button.
pub(crate) fn button(button: MouseButton) -> Option<u32> {
    match button {
        MouseButton::Left => Some(wpe::BUTTON_PRIMARY),
        MouseButton::Middle => Some(wpe::BUTTON_MIDDLE),
        MouseButton::Right => Some(wpe::BUTTON_SECONDARY),
        MouseButton::Navigate(_) => None,
    }
}

/// WPE's keyboard modifiers for gpui's: the super key is WPE's meta.
pub(crate) fn modifiers(modifiers: &Modifiers) -> u32 {
    let mut bits = 0;
    for (on, bit) in [
        (modifiers.control, wpe::MODIFIER_CONTROL),
        (modifiers.shift, wpe::MODIFIER_SHIFT),
        (modifiers.alt, wpe::MODIFIER_ALT),
        (modifiers.platform, wpe::MODIFIER_META),
    ] {
        if on {
            bits |= bit;
        }
    }
    bits
}

/// A point of the window as the page has it: in its element's own logical
/// pixels, from the element's top left.
pub(crate) fn page_point(position: Point<Pixels>, bounds: &Bounds<Pixels>) -> (f64, f64) {
    (
        f64::from(f32::from(position.x - bounds.origin.x)),
        f64::from(f32::from(position.y - bounds.origin.y)),
    )
}

/// A key gone down or up, as the page takes it: None where the table has
/// no keysym for it. A key that types a character, alone or with shift,
/// goes as that character's keysym, so a composed one (`é`) types itself.
pub(crate) fn key(keystroke: &Keystroke, down: bool) -> Option<wpe::Input> {
    let typing = keystroke.modifiers.is_subset_of(&Modifiers::shift());
    let typed = keystroke.key_char.as_deref().filter(|_| typing);
    Some(wpe::Input::Key {
        down,
        keysym: wpe::keysym(&keystroke.key, typed)?,
        modifiers: modifiers(&keystroke.modifiers),
    })
}

/// The page's text input, as gpui's input handler: what an input method
/// or a compose sequence commits with no key of its own, and the text in
/// progress before that, go to the page's input method context, and the
/// input method's candidates stand by the page's caret. It reads no text
/// out of the page: the composition is the only text it knows, and the
/// clipboard reaches the page by its paste key alone.
pub(crate) struct PageText {
    pub(crate) web: Rc<RefCell<Option<Live>>>,
    /// The input method's text in progress, as gpui handed it.
    pub(crate) marked: Option<String>,
}

impl PageText {
    /// Hands `input` to the page, where one is painted.
    fn tell(&self, input: wpe::Input) {
        if let Some(Live { view: Ok(view), .. }) = self.web.borrow().as_ref()
            && view.painted()
        {
            view.input(input);
        }
    }

    /// The text in progress, its length in UTF-16 units.
    fn marked_len(&self) -> Option<usize> {
        (self.marked.as_ref()).map(|text| text.encode_utf16().count())
    }

    /// The page's caret, in the page's own logical pixels.
    fn caret(&self) -> Option<Bounds<Pixels>> {
        match self.web.borrow().as_ref() {
            Some(Live { view: Ok(view), .. }) => view.caret(),
            _ => None,
        }
    }
}

impl EntityInputHandler for PageText {
    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    /// The caret at the end of the text in progress, where the page has
    /// told where its caret is: what places the candidates.
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        self.caret()?;
        let at = self.marked_len().unwrap_or(0);
        Some(UTF16Selection {
            range: at..at,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_len().map(|len| 0..len)
    }

    /// The text in progress stays as it stands: it is committed.
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(text) = self.marked.take() {
            match text.is_empty() {
                true => self.tell(wpe::Input::Preedit(wpe::Preedit::default())),
                false => self.tell(wpe::Input::Text(text)),
            }
        }
    }

    fn paste(&mut self, _: gpui::ClipboardItem, _: &mut Window, _: &mut Context<Self>) {}

    /// Text committed; or, where gpui hands nothing over the text in
    /// progress (the input method let it go), that text let go of.
    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        let composing = self.marked.take().is_some();
        match text.is_empty() {
            false => self.tell(wpe::Input::Text(text.to_string())),
            true if composing => self.tell(wpe::Input::Preedit(wpe::Preedit::default())),
            true => {}
        }
    }

    /// The input method's text in progress, shown in the page's field
    /// with the part it selects underlined, until it is committed.
    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        if text.is_empty() && self.marked.is_none() {
            return;
        }
        self.marked = (!text.is_empty()).then(|| text.to_string());
        self.tell(wpe::Input::Preedit(preedit(text, selected)));
    }

    /// The page's caret, in the window: where an input method stands its
    /// candidates.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        element: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let caret = self.caret()?;
        Some(Bounds::new(element.origin + caret.origin, caret.size))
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::point;

    #[test]
    fn a_page_s_cursor_is_the_nearest_of_gpui_s_and_the_arrow_where_none_fits() {
        for (name, style) in [
            (Some("pointer"), CursorStyle::PointingHand),
            (Some("text"), CursorStyle::IBeam),
            (Some("grab"), CursorStyle::OpenHand),
            (Some("ns-resize"), CursorStyle::ResizeUpDown),
            (Some("nwse-resize"), CursorStyle::ResizeUpLeftDownRight),
            (Some("not-allowed"), CursorStyle::OperationNotAllowed),
            (Some("default"), CursorStyle::Arrow),
            (Some("progress"), CursorStyle::Arrow),
            (Some("zoom-in"), CursorStyle::Arrow),
            (Some(""), CursorStyle::Arrow),
            (None, CursorStyle::Arrow),
        ] {
            assert_eq!(cursor_style(name), style, "{name:?}");
        }
    }

    #[test]
    fn buttons_and_modifiers_are_wpe_s() {
        assert_eq!(button(MouseButton::Left), Some(wpe::BUTTON_PRIMARY));
        assert_eq!(button(MouseButton::Middle), Some(wpe::BUTTON_MIDDLE));
        assert_eq!(button(MouseButton::Right), Some(wpe::BUTTON_SECONDARY));
        assert_eq!(
            button(MouseButton::Navigate(gpui::NavigationDirection::Back)),
            None
        );
        assert_eq!(modifiers(&Modifiers::default()), 0);
        assert_eq!(
            modifiers(&Modifiers {
                control: true,
                shift: true,
                alt: true,
                platform: true,
                function: true,
            }),
            wpe::MODIFIER_CONTROL | wpe::MODIFIER_SHIFT | wpe::MODIFIER_ALT | wpe::MODIFIER_META
        );
    }

    #[test]
    fn a_point_is_the_element_s_own_and_a_frame_stands_at_its_own_size() {
        let bounds = Bounds::new(point(px(240.), px(52.)), size(px(800.), px(600.)));
        assert_eq!(page_point(point(px(250.), px(72.)), &bounds), (10., 20.));
        assert_eq!(
            page_size(bounds, 1.5),
            wpe::Size {
                width: 800,
                height: 600,
                scale: 1.5
            }
        );
        // A frame painted at 1.5 for 640 by 480 stands at that size until a
        // frame of the pane's new size comes.
        assert_eq!(
            frame_bounds(bounds.origin, 960, 720, 1.5),
            Bounds::new(bounds.origin, size(px(640.), px(480.)))
        );
    }

    #[test]
    fn a_key_goes_as_its_keysym_and_a_typed_one_as_its_character() {
        let stroke = |text: &'static str| Keystroke::parse(text).unwrap();
        let sym = |stroke: Keystroke| match key(&stroke, true) {
            Some(wpe::Input::Key { keysym, .. }) => Some(keysym),
            _ => None,
        };
        let typed = |key: &str, char: &str| Keystroke {
            modifiers: Modifiers::default(),
            key: key.into(),
            key_char: Some(char.into()),
        };
        assert_eq!(sym(stroke("enter")), Some(0xff0d));
        assert_eq!(sym(stroke("left")), Some(0xff51));
        assert_eq!(sym(stroke("f5")), Some(0xffc2));
        assert_eq!(sym(typed("a", "a")), Some(0x61));
        // A composed key comes with its keysym's name and its character.
        assert_eq!(sym(typed("eacute", "é")), Some(0xe9));
        assert_eq!(sym(typed("EuroSign", "€")), Some(0x0100_20ac));
        // With ctrl the key types nothing: its own name is the keysym, and
        // the modifier goes with it.
        assert_eq!(
            key(&stroke("ctrl-a"), false),
            Some(wpe::Input::Key {
                down: false,
                keysym: 0x61,
                modifiers: wpe::MODIFIER_CONTROL
            })
        );
        assert_eq!(sym(stroke("ctrl-shift-p")), Some(0x70));
    }

    /// gpui's text in progress, counted in UTF-16, is WPE's in characters:
    /// the part selected underlined and the cursor at its start, or no
    /// underline and the cursor at the end where nothing is selected.
    #[test]
    fn the_text_in_progress_is_counted_in_characters() {
        let at = |text: &str, selected: Option<Range<usize>>, underlines: &[(u32, u32)], cursor| {
            assert_eq!(
                preedit(text, selected.clone()),
                wpe::Preedit {
                    text: text.into(),
                    underlines: underlines.to_vec(),
                    cursor
                },
                "{text} {selected:?}"
            );
        };
        at("にほん", None, &[], 3);
        at("にほん", Some(1..3), &[(1, 3)], 1);
        at("にほん", Some(2..2), &[], 2);
        // A selection made backwards is the same part.
        at("にほん", Some(Range { start: 3, end: 1 }), &[(1, 3)], 1);
        // An emoji is two UTF-16 units and one character.
        at("😀ab", Some(2..3), &[(1, 2)], 1);
        at("😀ab", Some(1..1), &[], 1);
        // Past the end is the end.
        at("ab", Some(1..9), &[(1, 2)], 1);
        at("", None, &[], 0);
        // A caret of no width is given one.
        assert_eq!(
            caret_bounds(10, 20, 0, 16),
            Bounds::new(point(px(10.), px(20.)), size(px(1.), px(16.)))
        );
    }
}
