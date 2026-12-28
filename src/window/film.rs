//! A film played in the window ([`crate::film`] is the player): the box of an
//! ask's film while it plays, the layer it fills the window in, the bar both
//! have, and the line that says why a film went to the system's player
//! instead. One film plays at a time, `Footplate::film`, and it is one film
//! wherever it is drawn: filling the window moves the picture, and starts
//! nothing over.
//!
//! The player is turned by a task of its own ([`Footplate::run_film`]), which
//! asks it for the frame that is due and sleeps until the next is, so that
//! the window is drawn as often as the film has frames and no more. A film
//! whose box the last frame did not draw pauses at its next turn: that is a card
//! left, whichever way it was.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Bounds, Context, Div, FocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, RenderImage, SharedString, Stateful, Task, Window, black, canvas, div, point,
    prelude::*, px, relative, rems, size,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Disableable as _, Sizable as _, Size as KitSize, button::Button};

use super::metrics::{ASK_FILM_PLAY, FILM_BAR, FILM_CONTROL, FILM_KNOB, FILM_LINE, RADIUS_CONTROL};
use super::rail::SavedCopy;
use super::{Footplate, PlayFilm};
use crate::api::BlobRef;
use crate::film::{Frame, Player, place_words};
use crate::model;
use crate::theme::{Palette, TYPE_META};

/// Why a film went to the system's player: the machine has no ffmpeg, or
/// this film is none that plays here (nor does any on Windows).
pub(crate) const FILM_NEEDS: &str = "Install ffmpeg to play films here.";
pub(crate) const FILM_CANNOT: &str = "This film cannot play here.";

/// The film that plays, or stands paused.
pub(crate) struct FilmOpen {
    file: BlobRef,
    /// None while its bytes are fetched and its first frame is decoded.
    player: Option<Player>,
    /// Tells it from the film before it, whose answers may still come.
    id: u64,
    /// It plays in a card's box, which it goes back to from the window. One
    /// from a note's or a mail's row has none, and ends as it is left.
    boxed: bool,
    /// Whether it fills the window, and what had the focus before that.
    fills: bool,
    back: Option<FocusHandle>,
    /// The frame shown, as gpui's image.
    image: Option<Arc<RenderImage>>,
    /// The room its picture is drawn in, in the screen's pixels.
    room: Rc<Cell<(u32, u32)>>,
    /// Where on the bar's line the pointer holds it, from nought to one: the
    /// film goes there once it is let go.
    held: Option<f32>,
    /// The bar's line, as it was last drawn.
    line: Rc<Cell<Bounds<Pixels>>>,
    turning: Option<Task<()>>,
}

/// `film`'s frame as gpui's image, which holds B, G, R, A as ffmpeg wrote it.
fn image_of(frame: Frame) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(frame.size.0, frame.size.1, frame.bytes)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// Where a picture of `film`'s shape stands in `room`: as large as fits, in
/// the middle.
fn laid(film: (u32, u32), room: Bounds<Pixels>) -> Bounds<Pixels> {
    let (width, height) = (film.0 as f32, film.1 as f32);
    let scale = (f32::from(room.size.width) / width).min(f32::from(room.size.height) / height);
    let shown = size(px(width * scale), px(height * scale));
    let at = room.center() - point(shown.width / 2., shown.height / 2.);
    Bounds::new(at, shown)
}

/// How far along `line` the pointer at `x` is, from nought to one.
fn along(line: Bounds<Pixels>, x: Pixels) -> f32 {
    match line.size.width > px(0.) {
        true => ((x - line.left()) / line.size.width).clamp(0., 1.),
        false => 0.,
    }
}

impl Footplate {
    /// Play on a film: on the one that is open it plays or pauses, and any
    /// other is fetched and plays here. In the box it was pressed in where
    /// `boxed`, and over the whole window from a row, which has no box. Where
    /// it cannot play here the system's player has it, as
    /// [`Footplate::open_file`] opens it, and a line says why.
    pub(crate) fn play_film(
        &mut self,
        file: &BlobRef,
        boxed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.film.as_ref().is_some_and(|f| f.file.hash == file.hash) {
            return match boxed {
                true => self.turn_film_over(cx),
                false => {
                    self.set_film_playing(true, cx);
                    self.fill_film(window, cx)
                }
            };
        }
        if self.copies.get(&file.hash) == Some(&SavedCopy::Fetching) {
            return;
        }
        // One that was tried and cannot play is not fetched to try again.
        let tried = self.film_said == Some((file.hash.clone(), FILM_CANNOT));
        let Some(tools) = (self.means.films)().filter(|_| !tried) else {
            let why = match cfg!(windows) || tried {
                true => FILM_CANNOT,
                false => FILM_NEEDS,
            };
            self.film_said = Some((file.hash.clone(), why));
            cx.notify();
            return self.open_file(file, cx);
        };
        self.end_film();
        self.film_said = None;
        self.films += 1;
        let id = self.films;
        let room = Rc::new(Cell::new((0, 0)));
        self.film = Some(FilmOpen {
            file: file.clone(),
            player: None,
            id,
            boxed,
            fills: false,
            back: None,
            image: None,
            room: room.clone(),
            held: None,
            line: Rc::default(),
            turning: None,
        });
        if !boxed {
            self.fill_film(window, cx);
        }
        let hash = file.hash.clone();
        self.ask(
            cx,
            move |client, _| client.blob(&hash),
            move |this, answer, cx| {
                if this.film.as_ref().is_none_or(|film| film.id != id) {
                    return;
                }
                let bytes = match answer {
                    Ok(Some(bytes)) => bytes,
                    Ok(None) => {
                        this.film_ends_early(cx);
                        let why = "not played: the yard no longer holds this film";
                        return this.notice(why.to_string(), cx);
                    }
                    Err(err) => {
                        this.film_ends_early(cx);
                        return this.notice(format!("not played: {err}"), cx);
                    }
                };
                let room = room.get();
                let opened = cx
                    .background_executor()
                    .spawn(async move { Player::open(tools, &bytes, room) });
                cx.spawn(async move |this, cx| {
                    let opened = opened.await;
                    // A film that was left meanwhile is dropped here, and its
                    // children end.
                    let _ = this.update(cx, |this, cx| this.film_opened(id, opened, cx));
                })
                .detach();
            },
        );
        cx.notify();
    }

    fn film_opened(
        &mut self,
        id: u64,
        opened: Result<Player, crate::film::Trouble>,
        cx: &mut Context<Self>,
    ) {
        let Some(film) = self.film.as_mut().filter(|film| film.id == id) else {
            return;
        };
        match opened {
            Ok(player) => {
                film.player = Some(player);
                #[cfg(all(debug_assertions, unix))]
                if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("decide-film-filled") {
                    self.shot_film_stands(cx);
                    return;
                }
                self.set_film_playing(true, cx);
            }
            Err(why) => {
                crate::voice::say(&format!("a film cannot play here: {why}"));
                let file = film.file.clone();
                self.film_said = Some((file.hash.clone(), FILM_CANNOT));
                self.film_ends_early(cx);
                self.open_file(&file, cx);
            }
        }
    }

    /// Lets the film go, whatever stands of it: its children end, its file
    /// goes, and its last frame leaves the window's memory with the next one
    /// drawn.
    pub(crate) fn end_film(&mut self) {
        if let Some(image) = self.film.take().and_then(|film| film.image) {
            self.film_images.push(image);
        }
    }

    /// Ends a film that did not come to play, with no window at hand: the
    /// focus goes back where it was once there is one.
    fn film_ends_early(&mut self, cx: &mut Context<Self>) {
        let film = self.film.as_mut().filter(|film| film.fills);
        if let Some(back) = film.and_then(|film| film.back.take()) {
            let handle = self.handle;
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| window.focus(&back, cx));
            });
        }
        self.end_film();
        cx.notify();
    }

    /// Whether the film fills the window, over whatever stands there.
    pub(crate) fn film_fills(&self) -> bool {
        self.film.as_ref().is_some_and(|film| film.fills)
    }

    /// Has the film fill the window, which holds the keys while it does.
    fn fill_film(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(film) = self.film.as_mut().filter(|film| !film.fills) {
            film.fills = true;
            film.back = window.focused(cx);
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Leaves the window the film fills: back to its box, where the same film
    /// goes on at the same place, or away with it where it has none. Nothing
    /// where no film fills it.
    pub(crate) fn leave_film(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(film) = self.film.as_mut().filter(|film| film.fills) else {
            return;
        };
        film.fills = false;
        let back = film.back.take().unwrap_or_else(|| self.focus.clone());
        if !film.boxed {
            self.end_film();
        }
        window.focus(&back, cx);
        cx.notify();
    }

    /// Plays the film where it is paused, and pauses it where it plays.
    pub(crate) fn turn_film_over(&mut self, cx: &mut Context<Self>) {
        let playing = |film: &FilmOpen| film.player.as_ref().map(Player::playing);
        if let Some(on) = self.film.as_ref().and_then(playing) {
            self.set_film_playing(!on, cx);
        }
    }

    fn set_film_playing(&mut self, on: bool, cx: &mut Context<Self>) {
        let now = (self.means.now)();
        let Some(film) = self.film.as_mut() else {
            return;
        };
        let id = film.id;
        let Some(player) = film.player.as_mut().filter(|player| player.playing() != on) else {
            return;
        };
        player.play(on, now);
        if on {
            // It plays in a window that shows: a stamp as old as the last
            // frame would pause it at once where that is read (`shown`).
            self.means.frame.set(now);
            self.watch_frames(
                move |this| {
                    this.film.as_ref().is_some_and(|film| {
                        film.id == id && film.player.as_ref().is_some_and(Player::playing)
                    })
                },
                cx,
            );
        }
        self.run_film(cx);
        cx.notify();
    }

    /// Pauses the film, if one plays: its card was left, the window is out of
    /// view, or a voice session starts.
    pub(crate) fn pause_film(&mut self, cx: &mut Context<Self>) {
        self.set_film_playing(false, cx);
    }

    /// Turns the player from here on, for as long as it has something to
    /// show: each turn says when the next is.
    fn run_film(&mut self, cx: &mut Context<Self>) {
        let Some(film) = self.film.as_mut().filter(|film| film.player.is_some()) else {
            return;
        };
        film.turning = Some(cx.spawn(async move |this, cx| {
            while let Ok(Some(again)) = this.update(cx, |this, cx| this.film_turn(cx)) {
                cx.background_executor().timer(again).await;
            }
        }));
    }

    /// One turn: the frame that is due is the one drawn, and the window is
    /// drawn where that or the bar changed.
    fn film_turn(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let now = (self.means.now)();
        let hidden = (self.means.hidden)();
        let film = self.film.as_mut()?;
        let player = film.player.as_mut()?;
        // Between two frames this is still what the last one drew.
        let left = !self.film_drawn.get();
        if (hidden || left) && player.playing() {
            player.play(false, now);
            cx.notify();
        }
        let was = (player.playing(), player.place(now).as_secs());
        if film.room.get() != (0, 0) {
            player.set_room(film.room.get(), now);
        }
        let turn = player.turn(now);
        if let Some(image) = turn.frame.and_then(image_of) {
            self.film_images.extend(film.image.replace(image));
            cx.notify();
        } else if was != (player.playing(), player.place(now).as_secs()) {
            cx.notify();
        }
        turn.again
    }

    /// At the start of each frame: lets go of the images no longer drawn, and
    /// forgets that the last frame had the film in it.
    pub(crate) fn sync_film(&mut self, window: &mut Window) {
        for image in self.film_images.drain(..) {
            let _ = window.drop_image(image);
        }
        self.film_drawn.set(false);
    }

    /// Whether `file` is on its way to its first frame.
    pub(crate) fn film_coming(&self, file: &BlobRef) -> bool {
        (self.film.as_ref()).is_some_and(|f| f.player.is_none() && f.file.hash == file.hash)
    }

    /// The film in the box of its card, where `file` is the one open there:
    /// its picture and its bar. None while it fills the window.
    pub(crate) fn film_in_box(
        &self,
        file: &BlobRef,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let film =
            (self.film.as_ref()).filter(|film| film.file.hash == file.hash && !film.fills)?;
        self.film_shown(film, palette, cx)
    }

    /// The film over the whole window, on black, with the bar it has in its
    /// box. No press on it reaches what stands under it.
    pub(crate) fn film_layer(&self, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let film = self.film.as_ref().filter(|film| film.fills)?;
        let shown = self.film_shown(film, palette, cx).unwrap_or_else(|| {
            div()
                .size_full()
                .relative()
                .child(self.film_room(film, cx))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(play_button("film coming".into(), true)),
                )
        });
        Some(
            div()
                .debug_selector(|| "film layer".to_string())
                .block_mouse_except_scroll()
                .absolute()
                .inset_0()
                .bg(black())
                .child(shown),
        )
    }

    /// The film's picture over its bar, in whatever it stands in: none before
    /// its first frame.
    fn film_shown(&self, film: &FilmOpen, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let player = film.player.as_ref()?;
        let picture = div()
            .id("film picture")
            .debug_selector(|| "film picture".to_string())
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .when(!film.fills, |el| el.rounded_t(px(RADIUS_CONTROL - 1.)))
            .bg(black())
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.turn_film_over(cx)
            }))
            .child(self.film_room(film, cx));
        Some(
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(picture)
                .child(self.film_bar(film, player, palette, cx)),
        )
    }

    /// The room a film's picture has, over the bar's: it paints the frame
    /// shown, and keeps the room's size, which the film is decoded to.
    pub(crate) fn film_room_in_box(
        &self,
        file: &BlobRef,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let film =
            (self.film.as_ref()).filter(|film| film.file.hash == file.hash && !film.fills)?;
        Some(self.film_room(film, cx).bottom(px(FILM_BAR)))
    }

    fn film_room(&self, film: &FilmOpen, cx: &mut Context<Self>) -> Div {
        self.film_drawn.set(true);
        let room = film.room.clone();
        let this = cx.weak_entity();
        let image = film.image.clone();
        let shape = (film.player.as_ref()).map(|player| (player.film.width, player.film.height));
        div().absolute().inset_0().child(
            canvas(
                move |bounds, window, cx| {
                    let scale = window.scale_factor();
                    let side = |side: Pixels| (f32::from(side) * scale).round().max(1.) as u32;
                    let now = (side(bounds.size.width), side(bounds.size.height));
                    if room.replace(now) != now {
                        // A paused film is turned by nothing else.
                        cx.defer(move |cx| {
                            let _ = this.update(cx, |this, cx| this.run_film(cx));
                        });
                    }
                },
                move |bounds, _, window, _| {
                    if let (Some(image), Some(shape)) = (image, shape) {
                        let at = laid(shape, bounds);
                        let _ = window.paint_image(bounds, at, Default::default(), image, 0, false);
                    }
                },
            )
            .size_full(),
        )
    }

    /// The bar under a film: Play or Pause, the place and the length, the
    /// line, the sound, and the window it fills or is left for its box.
    fn film_bar(
        &self,
        film: &FilmOpen,
        player: &Player,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let length = player.film.length;
        let part = film.held.unwrap_or_else(|| {
            player.place((self.means.now)()).as_secs_f32() / length.as_secs_f32()
        });
        let place = length.mul_f32(part.clamp(0., 1.));
        let control = |id: &'static str, icon: IconName, tip: String| {
            Button::new(id)
                .outline()
                .with_size(KitSize::Size(px(FILM_CONTROL)))
                .icon(icon)
                .tooltip(tip)
                .tab_stop(false)
                .debug_selector(move || id.to_string())
        };
        // The keys are the window's while the film fills it, and the card's
        // while it does not.
        let keyed = |tip: &str, key: &str| match film.fills {
            true => format!("{tip}  ·  {key}"),
            false => tip.to_string(),
        };
        let (play, play_tip) = match player.playing() {
            true => (IconName::Pause, "Pause"),
            false => (IconName::Play, "Play"),
        };
        let (sound, sound_tip) = match player.sound_on() {
            Some(true) => (IconName::Volume2, "Turn the sound off"),
            Some(false) => (IconName::VolumeX, "Turn the sound on"),
            None if player.film.sound => (IconName::VolumeX, "No speaker was found"),
            None => (IconName::VolumeX, "This film has no sound"),
        };
        let (fill, fill_tip) = match (film.fills, film.boxed) {
            (false, _) => (IconName::Maximize, "Fill the window".to_string()),
            (true, true) => (IconName::Minimize, keyed("Back to the card", "esc")),
            (true, false) => (IconName::Close, keyed("Close", "esc")),
        };
        let words = |place| format!("{} / {}", place_words(place), place_words(length));
        div()
            .id("film bar")
            .debug_selector(|| "film bar".to_string())
            .on_click(|_, _, cx| cx.stop_propagation())
            .flex_none()
            .h(px(FILM_BAR))
            .w_full()
            .px_1()
            .flex()
            .items_center()
            .gap_2()
            .when(!film.fills, |el| el.rounded_b(px(RADIUS_CONTROL - 1.)))
            .bg(palette.side)
            .border_t_1()
            .border_color(palette.line)
            .child(
                control("film play", play, keyed(play_tip, "space")).on_click(cx.listener(
                    |this, _, _, cx| {
                        cx.stop_propagation();
                        this.turn_film_over(cx)
                    },
                )),
            )
            .child(
                // As wide as it gets, so that the line does not move as the
                // seconds pass.
                div()
                    .debug_selector(|| "film place".to_string())
                    .flex_none()
                    .min_w(rems(TYPE_META * 0.55 * words(length).len() as f32))
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(super::ui::text_measured("film place", words(place))),
            )
            .child(self.film_line(film, part, palette, cx))
            .child(
                control("film sound", sound, sound_tip.to_string())
                    .disabled(player.sound_on().is_none())
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        let player = this.film.as_mut().and_then(|film| film.player.as_mut());
                        if let Some(player) = player
                            && let Some(on) = player.sound_on()
                        {
                            player.set_sound(!on);
                        }
                        cx.notify();
                    })),
            )
            .child(control("film fill", fill, fill_tip).on_click(cx.listener(
                |this, _, window, cx| {
                    cx.stop_propagation();
                    match this.film_fills() {
                        true => this.leave_film(window, cx),
                        false => this.fill_film(window, cx),
                    }
                },
            )))
    }

    /// The line of the bar, `part` of it behind the film: a press on it, or a
    /// drag from it, puts the film to another place as the pointer lets go.
    fn film_line(
        &self,
        film: &FilmOpen,
        part: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let line = film.line.clone();
        let this = cx.weak_entity();
        let rail = |color| div().h(px(FILM_LINE)).rounded_full().bg(color);
        div()
            .id("film line")
            .debug_selector(|| "film line".to_string())
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(FILM_CONTROL))
            .mx_1()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    if let Some(film) = this.film.as_mut() {
                        film.held = Some(along(film.line.get(), event.position.x));
                        cx.notify();
                    }
                }),
            )
            // The pointer may leave the line while it holds it: the window
            // tells of it then.
            .child(
                canvas(
                    move |bounds, _, _| line.set(bounds),
                    move |_, _, window, _| {
                        let moved = this.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase.capture() {
                                let _ = moved.update(cx, |this, cx| {
                                    this.film_held(event.position.x, event.dragging(), cx)
                                });
                            }
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase.capture() {
                                let _ = this
                                    .update(cx, |this, cx| this.film_let_go(event.position.x, cx));
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .child(rail(palette.strong).w_full()),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .child(rail(palette.text).w(relative(part)))
                    .child(
                        div()
                            .flex_none()
                            .size(px(FILM_KNOB))
                            .ml(px(-FILM_KNOB / 2.))
                            .rounded_full()
                            .bg(palette.text),
                    ),
            )
    }

    /// The pointer moved to `x` with the line held. One whose button is up
    /// was let go outside the window, and holds it no longer.
    fn film_held(&mut self, x: Pixels, down: bool, cx: &mut Context<Self>) {
        if self.film.as_ref().is_none_or(|film| film.held.is_none()) {
            return;
        }
        if !down {
            return self.film_let_go(x, cx);
        }
        if let Some(film) = self.film.as_mut() {
            film.held = Some(along(film.line.get(), x));
            cx.notify();
        }
    }

    fn film_let_go(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let now = (self.means.now)();
        let Some(film) = self.film.as_mut() else {
            return;
        };
        if film.held.take().is_some()
            && let Some(player) = film.player.as_mut()
        {
            let part = along(film.line.get(), x);
            player.go_to(player.film.length.mul_f32(part), now);
            self.run_film(cx);
            cx.notify();
        }
    }

    /// The line that says why `file` went to the system's player, under it.
    pub(crate) fn film_why(&self, file: &BlobRef, palette: Palette) -> Option<Div> {
        let (hash, why) = self.film_said.as_ref()?;
        (*hash == file.hash && model::is_film(file)).then(|| {
            let hash = hash.clone();
            div()
                .debug_selector(move || format!("film why {hash}"))
                .w_full()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(*why)
        })
    }
}

#[cfg(all(debug_assertions, unix))]
impl Footplate {
    /// The `decide-film-playing` and `decide-film-filled` shots: Play pressed
    /// on the card's film, which goes on by itself in the box, or fills the
    /// window and stands at its twelfth second.
    pub(crate) fn shot_film(&mut self, filled: bool, cx: &mut Context<Self>) {
        let (this, handle) = (cx.weak_entity(), self.handle);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| {
                    this.play_film(&crate::shot::film(), true, window, cx);
                    if filled {
                        this.fill_film(window, cx);
                    }
                })
            });
        });
    }

    fn shot_film_stands(&mut self, cx: &mut Context<Self>) {
        let now = (self.means.now)();
        if let Some(player) = self.film.as_mut().and_then(|film| film.player.as_mut()) {
            player.go_to(Duration::from_secs(12), now);
        }
        self.run_film(cx);
        cx.notify();
    }
}

#[cfg(test)]
impl Footplate {
    /// The first byte of the frame shown, which a stand-in's film numbers its
    /// frames by.
    pub(crate) fn film_frame(&self) -> Option<u8> {
        let image = self.film.as_ref()?.image.as_ref()?;
        image.as_bytes(0)?.first().copied()
    }

    pub(crate) fn film_plays(&self) -> bool {
        let player = self.film.as_ref().and_then(|film| film.player.as_ref());
        player.is_some_and(Player::playing)
    }
}

/// The round Play in the middle of a film, turning while the film comes.
pub(crate) fn play_button(id: SharedString, coming: bool) -> Button {
    let selector = id.to_string();
    Button::new(id)
        .outline()
        .with_size(KitSize::Size(px(ASK_FILM_PLAY)))
        .rounded(px(ASK_FILM_PLAY / 2.))
        .icon(IconName::Play)
        .loading(coming)
        .tooltip(match coming {
            true => "Fetching…",
            false => "Play",
        })
        .tab_stop(false)
        .debug_selector(move || selector)
}

/// Space, while the film fills the window.
pub(crate) fn play_pause(
    this: &mut Footplate,
    _: &PlayFilm,
    _: &mut Window,
    cx: &mut Context<Footplate>,
) {
    this.turn_film_over(cx)
}
