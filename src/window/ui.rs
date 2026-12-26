//! The small pieces the window draws with: its glyphs, the band of its
//! top, its links, its fields and its selects.

use std::cell::Cell;

use gpui::{
    AnyElement, AnyView, AnyWindowHandle, App, BoxShadow, ClickEvent, ClipboardItem, Context,
    DismissEvent, Div, Entity, FocusHandle, Focusable, FontWeight, Hsla, Length, Pixels, Rgba,
    ScrollHandle, SharedString, Stateful, Task, Window, div, prelude::*, px, rems,
};
use gpui_kit::base::actions::SelectDown;
#[cfg(debug_assertions)]
use gpui_kit::component::Disableable as _;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Sizable, Size, Theme,
    button::{Button, ButtonVariants as _},
    input::{Input, InputState, Textarea, TextareaState},
    link::Link,
    scroll::ScrollableElement as _,
    select::{SearchableVec, Select, SelectDelegate, SelectEvent, SelectItem, SelectState},
    switch::Switch,
    tab::{Tab, TabBar},
};

use super::Footplate;
#[cfg(debug_assertions)]
use super::metrics::FORM_WIDTH;
use super::metrics::{
    ALONE_WIDTH, CONTROL_H, CONTROL_ROW_H, PANE_HEAD, PANE_SIDE, RADIUS_CARD, RADIUS_CONTROL,
    RAIL_GLYPH, ROW_LAMP, ROW_TWO, SETTING_ROW,
};
use crate::model::Outcome;
use crate::select::{self, Selection, Tooltip};
use crate::theme::{
    LINE_QUESTION, Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_QUESTION, TYPE_TITLE,
    yard_color,
};

/// Words to compare or to type elsewhere, a code or a key: in the mono face
/// at `size`, as they are, selectable.
pub(crate) fn mono_words(
    selector: String,
    key: u64,
    words: String,
    size: f32,
    selection: &Entity<Selection>,
    cx: &App,
) -> Div {
    let said = div()
        .debug_selector(move || selector.clone())
        .text_size(rems(size))
        .child(select::whole(key, words, selection));
    match select::mono(cx) {
        Some(mono) => said.font_family(mono),
        None => said,
    }
}

/// A rail glyph's canvas: [`RAIL_GLYPH`] pixels, drawn from the mock's geometry
/// (docs/design/2026-10-16-footplate-zj5f-rail-mock.html), a 24-grid with
/// its strokes, scaled to the canvas. Fixed pixels, not rems, as the
/// labels under the glyphs are: the rail keeps its size whatever the
/// text.
pub(crate) fn glyph_canvas(
    paint: impl Fn(gpui::Point<Pixels>, f32, &mut Window) + 'static,
) -> impl IntoElement {
    glyph_canvas_at(RAIL_GLYPH, paint)
}

/// A glyph's canvas at `size` pixels, its 24-grid scaled to it.
fn glyph_canvas_at(
    size: f32,
    paint: impl Fn(gpui::Point<Pixels>, f32, &mut Window) + 'static,
) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            paint(bounds.origin, f32::from(bounds.size.width) / 24., window);
        },
    )
    .size(px(size))
    .flex_none()
}

/// Joined straight lines through `points` on `path`, in the grid.
fn glyph_poly(path: &mut gpui::PathBuilder, o: gpui::Point<Pixels>, s: f32, points: &[(f32, f32)]) {
    let at = |x: f32, y: f32| gpui::point(o.x + px(x * s), o.y + px(y * s));
    if let Some(&(x, y)) = points.first() {
        path.move_to(at(x, y));
    }
    for &(x, y) in &points[1.min(points.len())..] {
        path.line_to(at(x, y));
    }
}

/// A clockwise arc of radius `r` on `path` from where it stands to
/// (`x`, `y`), in the grid.
fn glyph_arc(path: &mut gpui::PathBuilder, o: gpui::Point<Pixels>, s: f32, r: f32, x: f32, y: f32) {
    let at = gpui::point(o.x + px(x * s), o.y + px(y * s));
    path.arc_to(gpui::point(px(r * s), px(r * s)), px(0.), false, true, at);
}

/// A dealt with ask's mark, first on its history row: Lucide's glyph for
/// its outcome (the design system's icon set, which allows no unicode
/// character as an icon), drawn from Lucide's 24-grid paths at its
/// stroke, at `size` pixels: `check` approved, `message-square` words or a
/// secret given, `undo-2` taken back, `clock` put aside (Later: it can
/// still be answered), `x` declined. An approved command that failed has
/// `triangle-alert`, and one that still runs the filled dot of what runs
/// ([`status_mark`]), as large as a row's lamp where the mark is a row's.
pub(crate) fn outcome_glyph(outcome: Outcome, size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = match outcome {
            Outcome::Carrying => gpui::PathBuilder::fill(),
            _ => gpui::PathBuilder::stroke(px(2. * s)),
        };
        match outcome {
            Outcome::Carrying => glyph_circle(&mut path, o, s, 12., 12., 8.),
            Outcome::Failed => {
                glyph_poly(&mut path, o, s, &[(10.25, 4.)]);
                glyph_arc(&mut path, o, s, 2., 13.75, 4.);
                path.line_to(gpui::point(o.x + px(21.73 * s), o.y + px(18. * s)));
                glyph_arc(&mut path, o, s, 2., 20., 21.);
                path.line_to(gpui::point(o.x + px(4. * s), o.y + px(21. * s)));
                glyph_arc(&mut path, o, s, 2., 2.25, 18.);
                path.line_to(gpui::point(o.x + px(10.25 * s), o.y + px(4. * s)));
                glyph_line(&mut path, o, s, 12., 9., 12., 13.);
                glyph_line(&mut path, o, s, 12., 16., 12., 18.);
            }
            Outcome::Approved => glyph_poly(&mut path, o, s, &[(20., 6.), (9., 17.), (4., 12.)]),
            Outcome::Declined => {
                glyph_line(&mut path, o, s, 18., 6., 6., 18.);
                glyph_line(&mut path, o, s, 6., 6., 18., 18.);
            }
            Outcome::TakenBack => {
                glyph_poly(&mut path, o, s, &[(9., 14.), (4., 9.), (9., 4.)]);
                glyph_poly(&mut path, o, s, &[(4., 9.), (14.5, 9.)]);
                glyph_arc(&mut path, o, s, 5.5, 20., 14.5);
                glyph_arc(&mut path, o, s, 5.5, 14.5, 20.);
                path.line_to(gpui::point(o.x + px(11. * s), o.y + px(20. * s)));
            }
            Outcome::PutAside => {
                glyph_circle(&mut path, o, s, 12., 12., 10.);
                glyph_poly(&mut path, o, s, &[(12., 6.), (12., 12.), (16., 14.)]);
            }
            Outcome::Words => {
                glyph_poly(&mut path, o, s, &[(21., 5.), (21., 15.)]);
                glyph_arc(&mut path, o, s, 2., 19., 17.);
                path.line_to(gpui::point(o.x + px(7. * s), o.y + px(17. * s)));
                path.line_to(gpui::point(o.x + px(3. * s), o.y + px(21. * s)));
                path.line_to(gpui::point(o.x + px(3. * s), o.y + px(5. * s)));
                glyph_arc(&mut path, o, s, 2., 5., 3.);
                path.line_to(gpui::point(o.x + px(19. * s), o.y + px(3. * s)));
                glyph_arc(&mut path, o, s, 2., 21., 5.);
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// The colour of a dealt with ask's mark: green for what was approved and
/// what runs, red for a command that failed, and the rest quiet.
pub(crate) fn outcome_color(outcome: Outcome, palette: Palette) -> Rgba {
    match outcome {
        Outcome::Approved | Outcome::Carrying => palette.ok,
        Outcome::Failed => palette.warn,
        _ => palette.faint,
    }
}

/// A straight line on `path`, in the mock's grid: `o` is the glyph's
/// origin, `s` the grid's scale into it.
pub(crate) fn glyph_line(
    path: &mut gpui::PathBuilder,
    o: gpui::Point<Pixels>,
    s: f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
) {
    let at = |x: f32, y: f32| gpui::point(o.x + px(x * s), o.y + px(y * s));
    path.move_to(at(x1, y1));
    path.line_to(at(x2, y2));
}

/// A circle on `path`, stroked or filled as the path is: two half arcs.
pub(crate) fn glyph_circle(
    path: &mut gpui::PathBuilder,
    o: gpui::Point<Pixels>,
    s: f32,
    cx: f32,
    cy: f32,
    r: f32,
) {
    let at = |x: f32, y: f32| gpui::point(o.x + px(x * s), o.y + px(y * s));
    let radii = gpui::point(px(r * s), px(r * s));
    path.move_to(at(cx - r, cy));
    path.arc_to(radii, px(0.), false, true, at(cx + r, cy));
    path.arc_to(radii, px(0.), false, true, at(cx - r, cy));
}

/// The kit's track glyph: two rails with three sleepers, the
/// timetable's. Its strokes are the track-icon asset's (two rails 10
/// apart, three sleepers, 24 by 24).
pub(crate) fn track_glyph(color: Rgba) -> impl IntoElement {
    track_glyph_at(RAIL_GLYPH, color)
}

/// The track glyph at `size` pixels: Build's Linked yard tile draws it at a
/// tile glyph's size, beside the agents' and the script's.
pub(crate) fn track_glyph_at(size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut rails = gpui::PathBuilder::stroke(px(2. * s));
        glyph_line(&mut rails, o, s, 7., 1.5, 7., 22.5);
        glyph_line(&mut rails, o, s, 17., 1.5, 17., 22.5);
        if let Ok(path) = rails.build() {
            window.paint_path(path, color);
        }
        let mut sleepers = gpui::PathBuilder::stroke(px(3. * s));
        for y in [5.5, 12., 18.5] {
            glyph_line(&mut sleepers, o, s, 4.5, y, 19.5, y);
        }
        if let Ok(path) = sleepers.build() {
            window.paint_path(path, color);
        }
    })
}

/// A signal lamp on its post: chat's glyph, the signal that talks.
pub(crate) fn lamp_glyph(color: Rgba) -> impl IntoElement {
    glyph_canvas(move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2. * s));
        glyph_line(&mut path, o, s, 12., 21., 12., 13.);
        glyph_circle(&mut path, o, s, 12., 7., 4.);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// A semaphore arm, diagonal on its post: decisions' glyph, stop or go.
pub(crate) fn semaphore_glyph(color: Rgba) -> impl IntoElement {
    semaphore_glyph_at(RAIL_GLYPH, color)
}

/// The semaphore at `size` pixels: larger over Decide's empty pane.
pub(crate) fn semaphore_glyph_at(size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2. * s));
        glyph_line(&mut path, o, s, 6., 21., 6., 4.);
        glyph_line(&mut path, o, s, 6., 5., 17., 11.);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
        let mut pivot = gpui::PathBuilder::fill();
        glyph_circle(&mut pivot, o, s, 6., 4., 1.4);
        pivot.close();
        if let Ok(path) = pivot.build() {
            window.paint_path(path, color);
        }
    })
}

/// A ladder of tracks seen from above, one lead that fans into three: the
/// Yard's glyph.
pub(crate) fn yard_glyph(color: Rgba) -> impl IntoElement {
    glyph_canvas(move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(0.)).with_style(gpui::PathStyle::Stroke(
            gpui::StrokeOptions {
                line_width: 1.75 * s,
                line_cap: gpui::LineCap::Round,
                ..Default::default()
            },
        ));
        glyph_poly(&mut path, o, s, &[(12., 21.), (12., 3.)]);
        glyph_poly(&mut path, o, s, &[(12., 13.), (6., 8.), (6., 3.)]);
        glyph_poly(&mut path, o, s, &[(12., 13.), (18., 8.), (18., 3.)]);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// The settings' gear: a hub with a dashed ring for teeth, in the mock's
/// stroke.
pub(crate) fn gear_glyph(color: Rgba) -> impl IntoElement {
    glyph_canvas(move |o, s, window| {
        let mut hub = gpui::PathBuilder::stroke(px(2. * s));
        glyph_circle(&mut hub, o, s, 12., 12., 3.2);
        if let Ok(path) = hub.build() {
            window.paint_path(path, color);
        }
        let dashes = [px(3.2 * s), px(2.6 * s)];
        let mut teeth = gpui::PathBuilder::stroke(px(2. * s)).dash_array(&dashes);
        glyph_circle(&mut teeth, o, s, 12., 12., 7.);
        if let Ok(path) = teeth.build() {
            window.paint_path(path, color);
        }
    })
}

/// The terminal at `size` pixels: Octicons', a rounded square holding a
/// ">" prompt and an underscore, on the mock's grid. The one Build's disc
/// draws for a stage a script serves.
pub(crate) fn terminal_glyph_at(size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2. * s));
        // The rounded square, drawn clockwise from the top edge: the
        // corner arcs join the straight sides.
        let at = |x: f32, y: f32| gpui::point(o.x + px(x * s), o.y + px(y * s));
        let radii = gpui::point(px(4. * s), px(4. * s));
        path.move_to(at(7., 3.));
        path.line_to(at(17., 3.));
        path.arc_to(radii, px(0.), false, true, at(21., 7.));
        path.line_to(at(21., 17.));
        path.arc_to(radii, px(0.), false, true, at(17., 21.));
        path.line_to(at(7., 21.));
        path.arc_to(radii, px(0.), false, true, at(3., 17.));
        path.line_to(at(3., 7.));
        path.arc_to(radii, px(0.), false, true, at(7., 3.));
        path.close();
        glyph_line(&mut path, o, s, 9., 8.5, 12.5, 12.);
        glyph_line(&mut path, o, s, 12.5, 12., 9., 15.5);
        glyph_line(&mut path, o, s, 8., 17.5, 16., 17.5);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// Lucide's bot, the face with its antenna and its two eyes, drawn from
/// Lucide's 24-grid paths at its stroke, at `size` pixels: Build's glyph for
/// a stage a herdr group serves, an agent.
pub(crate) fn bot_glyph(size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2. * s));
        // The antenna, then the head, drawn clockwise from the top edge:
        // the corner arcs join the straight sides.
        glyph_poly(&mut path, o, s, &[(12., 8.), (12., 4.), (8., 4.)]);
        glyph_poly(&mut path, o, s, &[(6., 8.), (18., 8.)]);
        glyph_arc(&mut path, o, s, 2., 20., 10.);
        glyph_poly(&mut path, o, s, &[(20., 10.), (20., 18.)]);
        glyph_arc(&mut path, o, s, 2., 18., 20.);
        glyph_poly(&mut path, o, s, &[(18., 20.), (6., 20.)]);
        glyph_arc(&mut path, o, s, 2., 4., 18.);
        glyph_poly(&mut path, o, s, &[(4., 18.), (4., 10.)]);
        glyph_arc(&mut path, o, s, 2., 6., 8.);
        path.close();
        // The ears and the eyes.
        glyph_line(&mut path, o, s, 2., 14., 4., 14.);
        glyph_line(&mut path, o, s, 20., 14., 22., 14.);
        glyph_line(&mut path, o, s, 15., 13., 15., 15.);
        glyph_line(&mut path, o, s, 9., 13., 9., 15.);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// Lucide's user, a head over shoulders, drawn from Lucide's 24-grid paths
/// at its stroke, at `size` pixels: Build's glyph for a stage a manual group
/// serves, a person.
pub(crate) fn person_glyph(size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2. * s));
        // The shoulders, from the right foot up, over and down to the left:
        // the corners turn the other way to the head's, counter-clockwise.
        let at = |x: f32, y: f32| gpui::point(o.x + px(x * s), o.y + px(y * s));
        let corner = gpui::point(px(4. * s), px(4. * s));
        path.move_to(at(19., 21.));
        path.line_to(at(19., 19.));
        path.arc_to(corner, px(0.), false, false, at(15., 15.));
        path.line_to(at(9., 15.));
        path.arc_to(corner, px(0.), false, false, at(5., 19.));
        path.line_to(at(5., 21.));
        glyph_circle(&mut path, o, s, 12., 7., 4.);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// Lucide's file-text: the page with its folded corner and two lines,
/// drawn from Lucide's 24-grid paths at its stroke, at `size` pixels.
/// The conversation head's Context button; no icon font is loaded for
/// the one glyph.
pub(crate) fn file_glyph(size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2. * s));
        // The page, drawn clockwise from the fold's top: the corner
        // arcs join the straight sides, and the last side closes at the
        // fold.
        glyph_poly(&mut path, o, s, &[(15., 2.), (6., 2.)]);
        glyph_arc(&mut path, o, s, 2., 4., 4.);
        glyph_poly(&mut path, o, s, &[(4., 4.), (4., 20.)]);
        glyph_arc(&mut path, o, s, 2., 6., 22.);
        glyph_poly(&mut path, o, s, &[(6., 22.), (18., 22.)]);
        glyph_arc(&mut path, o, s, 2., 20., 20.);
        glyph_poly(&mut path, o, s, &[(20., 20.), (20., 7.), (15., 2.)]);
        // The folded corner and the two lines of text.
        glyph_poly(&mut path, o, s, &[(14., 2.), (14., 6.)]);
        glyph_arc(&mut path, o, s, 2., 16., 8.);
        glyph_poly(&mut path, o, s, &[(16., 8.), (20., 8.)]);
        glyph_line(&mut path, o, s, 10., 13., 14., 13.);
        glyph_line(&mut path, o, s, 10., 17., 14., 17.);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// Lucide's plus, the "+" of Build's track, at `size` pixels: its two
/// strokes at the kit's weight of 2.25 on the 24 grid.
pub(crate) fn plus_glyph(size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2.25 * s));
        glyph_line(&mut path, o, s, 5., 12., 19., 12.);
        glyph_line(&mut path, o, s, 12., 5., 12., 19.);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// The window's top band, where the content reaches up into the title bar
/// and the traffic lights stand over the rail's top: `top` pixels high, with
/// the hairline at its foot. The rail, the list's head and the settings'
/// sheet each start with one, side by side, so the hairline is one line from
/// the window's left edge across all of them, and no line of theirs runs
/// down through the band, under the lights. It is a least height: the words
/// in it, at the larger text sizes, make it taller.
pub(crate) fn band(top: f32, palette: Palette) -> Div {
    div()
        .flex_none()
        .w_full()
        .min_h(px(top))
        .border_b_1()
        .border_color(palette.line)
}

/// Why Send does nothing while the yard is reconnecting, beside the
/// control that sends: the draft stays as typed, and goes on Enter once
/// the yard answers.
pub(crate) fn send_held(palette: Palette) -> impl IntoElement {
    div()
        .debug_selector(|| "send held".to_string())
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child("Sends when the yard answers")
}

/// A control that is a word and no button, for what acts on the text it
/// stands beside: the kit's `Link` in the meta role, as the run block's
/// `Copy` is. `id` names it and the test finds it by that name, on the
/// words inside, since `Link` takes no selector of its own.
pub(crate) fn kit_link(id: String, label: impl Into<SharedString>) -> Link {
    let label = text_measured(&id, label);
    Link::new(SharedString::from(id.clone()))
        .flex_none()
        .text_size(rems(TYPE_META))
        // The kit's underline shows under the pointer alone: at rest the
        // colour says it is a link.
        .text_decoration_0()
        .child(div().debug_selector(move || id).child(label))
}

#[cfg(test)]
thread_local! {
    static KEY_TIPS: std::cell::RefCell<std::collections::HashMap<String, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Keeps for a test what `id` says under the pointer; nothing in a build
/// that is no test.
fn key_tip_kept(id: &str, tip: &str) {
    #[cfg(test)]
    KEY_TIPS.with(|tips| {
        tips.borrow_mut().insert(id.to_string(), tip.to_string());
    });
    #[cfg(not(test))]
    let _ = (id, tip);
}

/// The tooltip [`tipped`] or [`tipped_row`] last gave `id`, or none: a test
/// forgets them with [`key_tips_forget`] before the frame it asks about.
#[cfg(test)]
pub(crate) fn key_tip_given(id: &str) -> Option<String> {
    KEY_TIPS.with(|tips| tips.borrow().get(id).cloned())
}

/// Forgets every tooltip kept so.
#[cfg(test)]
pub(crate) fn key_tips_forget() {
    KEY_TIPS.with(|tips| tips.borrow_mut().clear());
}

/// What a control says under the pointer: the act's title, its key where it
/// has one, and one sentence more where it takes one. A consent, a cost, what
/// an approval runs, a refusal's words and a failure never stand here alone:
/// they are in view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tip {
    title: SharedString,
    key: Option<String>,
    help: Option<SharedString>,
    rows: Vec<SharedString>,
}

/// The tip of a command: its `title` as its menu says it, and its `key` as
/// `keys::spell` spells it, quiet at the line's end.
pub(crate) fn tip_of(title: impl Into<SharedString>, key: Option<String>) -> Tip {
    Tip {
        title: title.into(),
        key,
        help: None,
        rows: Vec::new(),
    }
}

/// The tip of what is no command: a sentence, and no key.
pub(crate) fn tip_words(words: impl Into<SharedString>) -> Tip {
    tip_of(words, None)
}

/// A tip's three parts as it says them: the title, the key and the sentence.
pub(crate) fn tip_text(tip: &Tip) -> (String, Option<String>, Option<String>) {
    (
        tip.title.to_string(),
        tip.key.clone(),
        tip.help.as_ref().map(|help| help.to_string()),
    )
}

/// A tip as one line, which a screen reader is told and a test reads back
/// (`key_tip_given`): the title, the key in brackets, then the sentence.
fn tip_said(tip: &Tip) -> String {
    let (title, key, help) = tip_text(tip);
    let title = match key {
        Some(key) => format!("{title} ({key})"),
        None => title,
    };
    let rows = tip.rows.iter().map(|words| words.to_string());
    let said: Vec<String> = [title].into_iter().chain(rows).chain(help).collect();
    said.join(" \u{b7} ")
}

impl Tip {
    /// One sentence under the title, wrapped.
    pub(crate) fn help(mut self, sentence: impl Into<SharedString>) -> Self {
        self.help = Some(sentence.into());
        self
    }

    /// A row for each part of a chart the tip is of, over its sentence: a
    /// line that says which part it is and what it stands for.
    pub(crate) fn rows(mut self, rows: Vec<SharedString>) -> Self {
        self.rows = rows;
        self
    }

    /// The view gpui shows under the pointer, for `.tooltip(..)`: the small
    /// text of a tooltip, at most as wide as a line of it reads well.
    pub(crate) fn build(self) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        move |window, cx| {
            let tip = self.clone();
            Tooltip::element(move |_, cx| {
                let quiet = cx.theme().muted_foreground;
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .max_w(rems(TIP_WIDTH))
                    .text_size(rems(TYPE_META))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_baseline()
                            .justify_between()
                            .gap_3()
                            .child(div().min_w_0().child(tip.title.clone()))
                            .children(
                                tip.key
                                    .clone()
                                    .map(|key| div().flex_none().text_color(quiet).child(key)),
                            ),
                    )
                    .children(tip.rows.iter().cloned())
                    .children(
                        tip.help
                            .clone()
                            .map(|help| div().text_color(quiet).child(help)),
                    )
            })
            .py_1()
            .build(window, cx)
        }
    }
}

/// The most a tip is wide, in rems: some 45 characters of its text.
const TIP_WIDTH: f32 = 17.5;

/// `button` with `tip` under the pointer. `id` is the button's selector: a
/// test reads what the button was given by it (`key_tip_given`), since a
/// tooltip has no selector and the test platform reads no text back. The
/// kit's own `Button::tooltip` takes words alone, so the tip goes past it,
/// and a screen reader has the button's name and not the sentence.
pub(crate) fn tipped(mut button: Button, id: &str, tip: Tip) -> Button {
    let said = tip_said(&tip);
    key_tip_kept(id, &said);
    button.interactivity().tooltip(tip.build());
    button
}

/// [`tipped`] for what is no kit button: a row, a tile, a chip.
pub(crate) fn tipped_row(row: Stateful<Div>, id: &str, tip: Tip) -> Stateful<Div> {
    let said = tip_said(&tip);
    key_tip_kept(id, &said);
    row.aria_description(said).tooltip(tip.build())
}

/// `el`, which says a stage or a flow by its name (`shown`), with the `id` that
/// name stands for under the pointer where it is another word.
pub(crate) fn named(el: Div, key: String, shown: &str, id: &str) -> AnyElement {
    match crate::names::real(shown, id) {
        Some(real) => tipped_row(
            el.id(SharedString::from(key.clone())),
            &key,
            tip_words(real),
        )
        .into_any_element(),
        None => el.into_any_element(),
    }
}

/// The five buttons of the window, each over the kit's own, at the height of
/// a control in a head or a form ([`CONTROL_H`]); [`in_row`] makes any of
/// them a row's. A view has at most one filled button, and it is what Return
/// does there. The words of each are at the label's size, which the kit has
/// no size for, so they are its child, and its name for a screen reader.
/// The id is its selector too.
fn button_of(id: SharedString, label: SharedString, color: Option<Rgba>) -> Button {
    let selector = id.to_string();
    Button::new(id)
        .debug_selector(move || selector)
        .h(rems(CONTROL_H / 16.))
        .px_3()
        .accessibility_label(label.clone())
        .child(
            div()
                .min_w_0()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(rems(TYPE_LABEL))
                .child(match color {
                    Some(color) => Worded { label, color }.into_any_element(),
                    None => label.into_any_element(),
                }),
        )
}

/// A button's label in a colour of its own, which it keeps under the pointer
/// and pressed. A button that is off has the kit's quiet words like any other.
#[derive(IntoElement)]
struct Worded {
    label: SharedString,
    color: Rgba,
}

impl RenderOnce for Worded {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let given = window.text_style().color;
        div()
            .text_color(word_color(given, cx.theme().button_foreground, self.color))
            .child(self.label)
    }
}

/// What the words of a button with a colour of its own are drawn in: that
/// `own` colour where the kit gave them a live button's (`live`), and what it
/// gave (`given`) where the button is off.
fn word_color(given: Hsla, live: Hsla, own: Rgba) -> Hsla {
    match given == live {
        true => own.into(),
        false => given,
    }
}

/// The one act of a view, filled.
pub(crate) fn button_filled(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Button {
    button_of(id.into(), label.into(), None).primary()
}

/// Any other act: a raised ground with the strong edge.
pub(crate) fn button_bezel(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Button {
    button_of(id.into(), label.into(), None)
}

/// An act beside the others that asks for no notice: words alone.
pub(crate) fn button_plain(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Button {
    button_of(id.into(), label.into(), None).ghost()
}

/// An act that takes something away: a bezel with its words in the error
/// red, which they keep under the pointer.
pub(crate) fn button_danger(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Button {
    button_of(id.into(), label.into(), Some(palette.warn))
}

/// A glyph alone in a square of a control's height, with `tip` under the
/// pointer, which is its name for a screen reader too.
pub(crate) fn button_symbol(
    id: impl Into<SharedString>,
    icon: impl Into<Icon>,
    tip: Tip,
) -> Button {
    let id = id.into();
    let selector = id.to_string();
    let name = tip.title.clone();
    let button = Button::new(id)
        .ghost()
        .size(rems(CONTROL_H / 16.))
        .icon(icon.into())
        .accessibility_label(name);
    let button = tipped(button, &selector, tip);
    button.debug_selector(move || selector)
}

/// One of the five at the height of a control inside a row
/// ([`CONTROL_ROW_H`]), a symbol's square with it. The kit's own `.small()`
/// does nothing to them, since the height they set stands over its.
pub(crate) fn in_row(mut button: Button) -> Button {
    let low = rems(CONTROL_ROW_H / 16.);
    // A symbol alone is given a width.
    match button.style().size.width.is_some() {
        true => button.size(low),
        false => button.h(low).px_2(),
    }
}

/// How high a thing stands over the window's content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Level {
    /// What hangs from a control and leaves the rest in use: a popover, a
    /// menu, a toast.
    Pop,
    /// What the window waits behind: a sheet, a dialog.
    Sheet,
}

/// `el` as what floats at `level`: the raised ground, a radius, and the
/// lift, whose edge is a shadow of one pixel's spread, so that no bounds
/// move by it. An element that had an edge of its own gives it up.
pub(crate) fn floating<E: Styled>(el: E, level: Level, palette: Palette) -> E {
    let (drop, blur) = match level {
        Level::Pop => (8., 24.),
        Level::Sheet => (16., 40.),
    };
    el.bg(palette.raised).rounded(px(RADIUS_CARD)).shadow(vec![
        BoxShadow::new(px(0.), px(drop), palette.shadow.into()).blur_radius(px(blur)),
        BoxShadow::new(px(0.), px(0.), palette.line.into()).spread_radius(px(1.)),
    ])
}

/// The head of a pane: one row [`PANE_HEAD`] high over a hairline, the
/// title at its leading edge and at most two groups of controls at its
/// trailing one. Built by [`pane_head`] and the calls that follow it.
///
/// What gives way where the pane is narrow: the quiet words first, then the
/// title, which ends in an ellipsis. What trails never shrinks, wraps or
/// leaves the pane.
#[derive(IntoElement)]
pub(crate) struct PaneHead {
    code: SharedString,
    title: SharedString,
    tip: Option<Tip>,
    quiet: Option<SharedString>,
    leads: Vec<AnyElement>,
    back: Option<Button>,
    after: Option<AnyElement>,
    trails: Vec<AnyElement>,
    second: Option<AnyElement>,
    side: f32,
    palette: Palette,
}

/// A pane's head titled `title`. `code` names it for a test, and stays where
/// the title's words change: `{code} head`, `{code} title`, `{code} quiet`,
/// `{code} back`.
/// An empty title is none, for a head whose `lead` stands in its place.
pub(crate) fn pane_head(code: &str, title: impl Into<SharedString>, palette: Palette) -> PaneHead {
    PaneHead {
        code: code.to_string().into(),
        title: title.into(),
        tip: None,
        quiet: None,
        leads: Vec::new(),
        back: None,
        after: None,
        trails: Vec::new(),
        second: None,
        side: PANE_SIDE,
        palette,
    }
}

impl PaneHead {
    /// How far in from the pane's sides the head stands, where its rows
    /// stand nearer to them than [`PANE_SIDE`].
    pub(crate) fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }

    /// Words beside the title that are the first to go.
    pub(crate) fn quiet(mut self, words: impl Into<SharedString>) -> Self {
        self.quiet = Some(words.into());
        self
    }

    /// What the title says under the pointer (`{code} title`): what the pane
    /// holds in one sentence, where its rows say it too.
    pub(crate) fn tip(mut self, tip: Tip) -> Self {
        self.tip = Some(tip);
        self
    }

    /// What stands before the title and its way back, or in the title's
    /// place where the head has none: crumbs, a picker, the yard's button.
    pub(crate) fn lead(mut self, el: impl IntoElement) -> Self {
        self.leads.push(el.into_any_element());
        self
    }

    /// The way back to `parent`, before the title. Its tip names no key:
    /// Esc leaves what a place opened, and no page of one.
    pub(crate) fn back(
        mut self,
        parent: &str,
        on: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let id = format!("{} back", self.code);
        let tip = tip_of(format!("Back to {parent}"), None);
        self.back =
            Some(button_symbol(SharedString::from(id), IconName::ChevronLeft, tip).on_click(on));
        self
    }

    /// What stands beside the title and is of it: what picks the part of the
    /// pane's rows that shows. It keeps its size where the title gives way.
    pub(crate) fn after(mut self, el: impl IntoElement) -> Self {
        self.after = Some(el.into_any_element());
        self
    }

    /// A group of controls at the trailing end, in the order of the calls:
    /// two at the most.
    pub(crate) fn trail(mut self, el: impl IntoElement) -> Self {
        debug_assert!(self.trails.len() < 2, "a third group in a pane's head");
        self.trails.push(el.into_any_element());
        self
    }

    /// A second row, for what one row was never meant to hold.
    pub(crate) fn second(mut self, el: impl IntoElement) -> Self {
        self.second = Some(el.into_any_element());
        self
    }
}

/// How much sooner than the title the quiet words of a pane's head give
/// way: they are gone before the title loses a letter.
const QUIET_SHRINK: f32 = 10_000.;

/// The height of a pane head's second row, in pixels.
const PANE_HEAD_SECOND: f32 = 36.;

impl RenderOnce for PaneHead {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let palette = self.palette;
        let (head, title, quiet) = (
            format!("{} head", self.code),
            format!("{} title", self.code),
            format!("{} quiet", self.code),
        );
        let titled = !self.title.is_empty();
        // With the hairline under it it is a pane's head high, so that the
        // line is one with that under the list's head beside it.
        let row = div()
            .w_full()
            .min_h(px(PANE_HEAD - 1.))
            .px(px(self.side))
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .overflow_hidden()
                    // Beside a title a lead is a control, at its own size;
                    // in the title's place it is what ends in an ellipsis.
                    .children(self.leads.into_iter().map(|lead| {
                        div()
                            .min_w_0()
                            .when(titled, |el| el.flex_none())
                            .child(lead)
                    }))
                    // Set back by its own padding, so that the chevron and
                    // not its square stands at the pane's edge.
                    .children(
                        self.back
                            .map(|back| div().flex_none().ml(px(-6.)).child(back)),
                    )
                    .when(titled, |el| {
                        let named = title.clone();
                        let words = div()
                            .id(SharedString::from(title.clone()))
                            .debug_selector(move || title)
                            .min_w_0()
                            .truncate()
                            .text_size(rems(TYPE_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title);
                        el.child(match self.tip {
                            Some(tip) => tipped_row(words, &named, tip),
                            None => words,
                        })
                    })
                    .children(self.after.map(|el| div().flex_none().child(el)))
                    .children(self.quiet.map(|words| {
                        // Where a test reads what the head says.
                        let says = format!("{quiet}: {words}");
                        div()
                            .relative()
                            .debug_selector(move || quiet)
                            .child(div().absolute().size_0().debug_selector(move || says))
                            .min_w_0()
                            .flex_shrink(QUIET_SHRINK)
                            .truncate()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(words)
                    })),
            )
            .children(
                self.trails
                    .into_iter()
                    .map(|el| div().flex_none().flex().items_center().gap_1().child(el)),
            );
        div()
            .debug_selector(move || head)
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(palette.line)
            .child(row)
            .children(self.second.map(|el| {
                div()
                    .w_full()
                    .min_h(px(PANE_HEAD_SECOND))
                    .px(px(self.side))
                    .pb_2()
                    .flex()
                    .items_center()
                    .child(el)
            }))
    }
}

/// The head of a group of rows in a pane or a column: small, semibold and
/// quiet, with room over it. `code` names it for a test (`section {code}`),
/// whatever its words become.
pub(crate) fn section_label(code: &str, title: &str, palette: Palette) -> Div {
    let selector = format!("section {code}");
    div()
        .flex_none()
        .pt_4()
        .pb(px(6.))
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .child(
            div()
                .debug_selector(move || selector)
                .child(title.to_string()),
        )
}

/// The rows that belong together, in one container of the pane: a raised
/// ground in a hairline, which clips them. `id` is its selector.
pub(crate) fn group(id: &str, palette: Palette) -> Div {
    let selector = id.to_string();
    div()
        .debug_selector(move || selector)
        .w_full()
        .flex()
        .flex_col()
        .bg(palette.raised)
        .border_1()
        .border_color(palette.line)
        .rounded(px(RADIUS_CARD))
        .overflow_hidden()
}

/// One row of a [`group`], its id its selector: a line over it that starts
/// where its words do, unless it is the first.
pub(crate) fn group_row(
    id: impl Into<SharedString>,
    first: bool,
    palette: Palette,
) -> Stateful<Div> {
    let id = id.into();
    let selector = id.to_string();
    let line = format!("{selector} line");
    div()
        .id(id)
        .debug_selector(move || selector)
        .relative()
        .w_full()
        .min_h(px(ROW_TWO))
        .px(px(GROUP_SIDE))
        .py_2()
        .flex()
        .items_center()
        .gap_3()
        .when(!first, |el| {
            el.child(
                div()
                    .debug_selector(move || line)
                    .absolute()
                    .top_0()
                    .left(px(GROUP_SIDE))
                    .right_0()
                    .h(px(1.))
                    .bg(palette.line),
            )
        })
}

/// The room at both sides of a group's row, in pixels.
pub(crate) const GROUP_SIDE: f32 = 16.;

/// The heads of a group's columns, said once over its first row: each cell's
/// words and the width its column has in the rows.
pub(crate) fn group_heads(cells: Vec<(SharedString, Length)>, palette: Palette) -> Div {
    div()
        .w_full()
        .px(px(GROUP_SIDE))
        .pt_2()
        .pb_1()
        .flex()
        .items_center()
        .gap_3()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .children(
            cells
                .into_iter()
                .map(|(words, width)| div().w(width).min_w_0().truncate().child(words)),
        )
}

/// One setting in a [`group`]: its label with its help line under it, two
/// lines at the most, and its control at the trailing end. What is said in
/// consent or of a consequence is no help line: it is a [`setting_note`],
/// which is never cut. `id` is the row's selector.
pub(crate) fn setting_row(
    id: &str,
    label: &str,
    help: Option<&str>,
    control: impl IntoElement,
    first: bool,
    palette: Palette,
) -> Stateful<Div> {
    group_row(id.to_string(), first, palette)
        .min_h(px(SETTING_ROW))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .text_size(rems(TYPE_LABEL))
                .child(label.to_string())
                .children(help.map(|help| {
                    div()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(help.to_string())
                })),
        )
        .child(div().flex_none().child(control))
}

/// Words of consent, cost or consequence under a setting: quiet, always
/// whole, and at the size of what is read, never a caption's.
pub(crate) fn setting_note(id: &str, words: impl Into<SharedString>, palette: Palette) -> Div {
    let selector = id.to_string();
    let words = text_measured(id, words);
    div()
        .debug_selector(move || selector)
        .w_full()
        .text_size(rems(TYPE_BODY))
        .text_color(palette.faint)
        .child(words)
}

/// What a pane says that has nothing to show: one glyph (32 pixels, in
/// `faint`, the caller's), a title, a sentence and at most one button, in the
/// middle of its parent. `id` is its selector.
pub(crate) fn empty_state(
    id: &str,
    glyph: AnyElement,
    title: &str,
    sentence: &str,
    button: Option<Button>,
    palette: Palette,
) -> Div {
    let sentence = sentence.to_string().into_any_element();
    empty_state_with(id, glyph, title, sentence, button, palette)
}

/// [`empty_state`] with a sentence that is more than words: one with a link
/// in it.
pub(crate) fn empty_state_with(
    id: &str,
    glyph: AnyElement,
    title: &str,
    sentence: AnyElement,
    button: Option<Button>,
    palette: Palette,
) -> Div {
    let selector = id.to_string();
    div()
        .size_full()
        .p(px(PANE_SIDE))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .debug_selector(move || selector)
                .w_full()
                .max_w(rems(ALONE_WIDTH / 16.))
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .text_center()
                .child(glyph)
                .child(
                    div()
                        .w_full()
                        .text_size(rems(TYPE_QUESTION))
                        .line_height(rems(TYPE_QUESTION * LINE_QUESTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .w_full()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(sentence),
                )
                .children(button.map(|button| div().pt_2().child(button))),
        )
}

/// A choice of a few that stand side by side, one of them chosen: the kit's
/// segmented tabs. Each segment is its selector, its label and what it says
/// under the pointer where it says anything. A press leaves the keys where
/// they are, in a field or with the view: the kit's own tabs take them.
pub(crate) fn segmented(
    id: &str,
    segments: &[(&str, &str, Option<Tip>)],
    chosen: usize,
    on: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Segmented {
        id: id.to_string().into(),
        segments: segments
            .iter()
            .map(|(code, label, tip)| (code.to_string(), label.to_string(), tip.clone()))
            .collect(),
        chosen,
        on: Box::new(on),
    }
}

/// What a press on a segment does, told which.
type Chosen = Box<dyn Fn(&usize, &mut Window, &mut App)>;

/// What [`segmented`] draws, which only a window knows the text's size of.
#[derive(IntoElement)]
struct Segmented {
    id: SharedString,
    segments: Vec<(String, String, Option<Tip>)>,
    chosen: usize,
    on: Chosen,
}

/// The kit's size of a segment at a rem of `rem` pixels: its tabs have fixed
/// heights, 18 pixels for the words of a small one and 24 of the next, and cut
/// what is taller, so the segment grows as its words do.
fn segment_size(rem: f32) -> Size {
    // The kit's line of a tab's words.
    let line = TYPE_LABEL * rem * 1.25;
    match line <= 18. {
        true => Size::Small,
        false => Size::Medium,
    }
}

/// What a segment lays over the ground the kit gave it, in the look of
/// `theme`. The kit marks the chosen one with the window's own ground, which
/// in the dark look is darker than the track: there the chosen one has the
/// theme's fill for it, which is lighter, and the rest the track's, so that
/// the kit's mark is seen at none of them while it moves to the chosen one.
pub(super) fn segment_fill(chosen: bool, theme: &Theme) -> Option<Hsla> {
    theme.is_dark().then_some(match chosen {
        true => theme.tab_active,
        false => theme.tab_bar_segmented,
    })
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = segment_size(window.rem_size().into());
        let theme = cx.theme();
        // The kit's own radius of what stands in the track.
        let inner = match size {
            Size::Small => theme.radius - px(2.),
            _ => theme.radius_lg - px(2.),
        };
        let mut bar = TabBar::new(self.id)
            .segmented()
            .with_size(size)
            .flex_none()
            .selected_index(self.chosen)
            .on_click(self.on);
        for (at, (code, label, tip)) in self.segments.into_iter().enumerate() {
            let fill = segment_fill(at == self.chosen, theme)
                .map(|fill| div().absolute().inset_0().rounded(inner).bg(fill));
            // The words are a child with a size of their own: a tab sets its
            // label at the kit's, over what it is given.
            let mut tab = Tab::new()
                .aria_label(label.clone())
                .children(fill)
                .child(div().text_size(rems(TYPE_LABEL)).child(label));
            if let Some(tip) = tip {
                key_tip_kept(&code, &tip_said(&tip));
                tab = tab.tooltip(tip.build());
            }
            bar = bar.child(tab.debug_selector(move || code));
        }
        div()
            .flex_none()
            .capture_any_mouse_down(|_, window, _| window.prevent_default())
            .child(bar)
    }
}

/// A choice of on and off, which acts at once: the kit's small switch. A
/// press is on `{name} switch`, whose state is `{name} switch on` or `off`.
/// (`agents::switch_control` is the same switch under the selectors its
/// callers gave it.)
pub(crate) fn switch(
    name: &str,
    on: bool,
    tip: Option<Tip>,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id = format!("{name} switch");
    let state = format!("{id} {}", if on { "on" } else { "off" });
    let selector = id.clone();
    let control = Switch::new(SharedString::from(id.clone()))
        .checked(on)
        .small()
        .tab_stop(false)
        .accessibility_label(name.to_string())
        .on_click(on_click);
    let outer = div()
        .id(SharedString::from(format!("{id} place")))
        .debug_selector(move || selector)
        .flex_none()
        .child(div().debug_selector(move || state).child(control));
    match tip {
        Some(tip) => tipped_row(outer, &id, tip),
        None => outer,
    }
}

/// Text in the code face at the size its parent set, which only a window
/// knows the name of.
#[derive(IntoElement)]
struct Coded(SharedString);

impl RenderOnce for Coded {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .when_some(crate::select::mono(cx), |el, face| el.font_family(face))
            .child(self.0)
    }
}

/// Code, a command or a path, on its own ground: it wraps and is never cut.
/// With `copy`, a button at its top trailing corner puts the whole text on
/// the clipboard (`{id} copy`). `id` is its selector.
pub(crate) fn code_block(
    id: &str,
    text: impl Into<SharedString>,
    copy: bool,
    palette: Palette,
) -> Div {
    let text = text.into();
    let (selector, copy_id) = (id.to_string(), format!("{id} copy"));
    div()
        .debug_selector(move || selector)
        .w_full()
        .p_3()
        .flex()
        .items_start()
        .gap_2()
        .bg(palette.code)
        .rounded(px(RADIUS_CONTROL))
        .text_size(rems(TYPE_CODE))
        .child(div().flex_1().min_w_0().child(Coded(text.clone())))
        .when(copy, |el| {
            let button = button_symbol(
                SharedString::from(copy_id),
                IconName::Copy,
                tip_of("Copy", None),
            )
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()))
            });
            // Its square stands in the block's own padding, so that a line
            // of text and not the button sets the block's height.
            el.child(
                div()
                    .flex_none()
                    .my(px(-4.))
                    .mr(px(-4.))
                    .child(in_row(button)),
            )
        })
}

/// The ring round what the keys reached: 3 pixels of the accent at half
/// strength, outside the edge, and none for what the pointer pressed.
pub(crate) fn focus_ring<E: Styled + InteractiveElement>(el: E, palette: Palette) -> E {
    let ring = Rgba {
        a: 0.5,
        ..palette.accent
    };
    el.focus_visible(move |style| {
        style.shadow(vec![
            BoxShadow::new(px(0.), px(0.), ring.into()).spread_radius(px(3.)),
        ])
    })
}

/// `child` at most `width` wide, a number of pixels at the usual text size
/// that grows with the text, and as wide as its parent under it: in the
/// middle, or at the leading edge.
pub(crate) fn measure(width: f32, centred: bool, child: impl IntoElement) -> Div {
    div()
        .w_full()
        .min_w_0()
        .max_w(rems(width / 16.))
        .when(centred, |el| el.mx_auto())
        .child(child)
}

/// `body`, which scrolls by `handle`, with the kit's scrollbar over its
/// trailing edge: it takes no room, and shows as the system shows its own.
/// The body is the one that takes the room its parent leaves.
pub(crate) fn scrolls(body: impl IntoElement, handle: &ScrollHandle) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .child(body)
        .vertical_scrollbar(handle)
}

/// The shape a status is drawn in, beside its colour, so that neither is
/// read alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkShape {
    /// It runs, or it waits on the person.
    Dot,
    /// It rests: off, paused, next, idle.
    Ring,
    /// It went wrong.
    Triangle,
}

/// A status in the room of a row's lamp ([`ROW_LAMP`]): a dot, a ring or a
/// triangle. A ring is always in `disabled`, the quietest colour that is
/// seen on every ground; `color` is the others'.
pub(crate) fn status_mark(shape: MarkShape, color: Rgba, palette: Palette) -> Div {
    let mark = div().flex_none().size(px(ROW_LAMP));
    match shape {
        MarkShape::Dot => mark.rounded_full().bg(color),
        MarkShape::Ring => mark.child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    window.paint_quad(gpui::quad(
                        bounds,
                        bounds.size.width / 2.,
                        gpui::transparent_black(),
                        px(1.5),
                        palette.disabled,
                        gpui::BorderStyle::Solid,
                    ));
                },
            )
            .size_full(),
        ),
        MarkShape::Triangle => mark.child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    // Half a pixel wider than its room at each side, since a
                    // triangle of a dot's width looks smaller than the dot.
                    let mut path = gpui::PathBuilder::fill();
                    path.move_to(gpui::point(bounds.center().x, bounds.top()));
                    path.line_to(gpui::point(bounds.right() + px(0.5), bounds.bottom()));
                    path.line_to(gpui::point(bounds.left() - px(0.5), bounds.bottom()));
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        ),
    }
}

/// A yard's own mark, in its colour ([`yard_color`]), wherever its name stands:
/// the size of a row's lamp and square, since a yard's colour can be the
/// accent's own and a round mark in it says that something waits on the person.
pub(crate) fn yard_mark(name: &str, palette: Palette) -> Div {
    div()
        .flex_none()
        .size(px(ROW_LAMP))
        .rounded(px(2.))
        .bg(yard_color(name, palette.dark))
}

/// "? all keys", which opens the cheatsheet of the open view's keys:
/// the hint where keys are listed in prose, and where `?` is the
/// line's text. It takes its size from where it stands. `id` names
/// the place, one per hint, and the test finds it by that name: two
/// hints can stand at once, as the switcher's does over a card's. It is
/// a key hint: asked for only while the window draws them
/// (`Footplate::hints`).
pub(crate) fn keys_hint(id: &'static str, cx: &mut Context<Footplate>) -> Link {
    Link::new(id)
        .on_click(cx.listener(|this, _, _, cx| this.toggle_keys(cx)))
        .child(
            div()
                .debug_selector(move || id.to_string())
                .child("? all keys"),
        )
}

/// The row of keys under a card: its `keys` in words, a dot, and the
/// cheatsheet's hint (`keys_hint`, named `hint`). A card that carries each
/// key on its control lists none, and its hint stands alone. `words` names
/// the words' bounds for a test, as `hint` names the hint's. Asked for
/// only while the window draws its key hints: where it draws none,
/// [`promise_row`] has what of the line is no key hint.
pub(crate) fn keys_row(
    keys: String,
    words: &'static str,
    hint: &'static str,
    palette: Palette,
    cx: &mut Context<Footplate>,
) -> Div {
    let prose = !keys.is_empty();
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_baseline()
        .gap_1()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .children(prose.then(|| {
            div()
                .debug_selector(move || words.to_string())
                // gpui measures a text it has no width for as its whole line,
                // and a flex item does not shrink under what it measures: with
                // no bound the words keep that width, the row wraps between its
                // items, and a long line runs past the card's edge. No flex_1
                // with it, which would spread the row and push the hint to the
                // right edge.
                .min_w_0()
                .child(keys)
        }))
        .children(prose.then(|| div().child("·")))
        .child(keys_hint(hint, cx))
}

/// What stays of a row of keys while the window draws no key hints: the
/// sentences in it that are no key hint but a promise or a consequence
/// (that Enter alone approves nothing, that nothing is sent), as a quiet
/// line where the row stood. `selector` names its bounds for a test. Not
/// asked for where there is no such sentence.
pub(crate) fn promise_row(words: String, selector: &'static str, palette: Palette) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_baseline()
        .gap_1()
        .text_size(rems(TYPE_BODY))
        .text_color(palette.faint)
        .child(
            div()
                .debug_selector(move || selector.to_string())
                .min_w_0()
                .child(words),
        )
}

/// Counts keep the same type, ink and surface in headings and tabs.
pub(crate) fn count_chip(count: usize, p: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(p.faint)
        .px_2()
        .py_0p5()
        .rounded(px(RADIUS_CONTROL))
        .bg(p.open)
        .child(count.to_string())
}

/// Keep unknown counts distinct from a known zero. TabBar handles the
/// gap and alignment of the suffix, even when the label grows.
pub(super) fn counted_tab(label: &'static str, count: Option<usize>, p: Palette) -> Tab {
    Tab::new().label(label).when_some(count, |tab, n| {
        tab.suffix(
            count_chip(n, p)
                .px_1p5()
                .debug_selector(move || format!("{label} tab count {n}")),
        )
    })
}

/// Which way a chevron points.
#[derive(Clone, Copy)]
enum Chevron {
    Right,
    Down,
    Up,
}

/// A fold's chevron, which says that a head opens its rows: Lucide's
/// chevron-right folded and chevron-down open, drawn with two strokes
/// at the row mark's size, in the head's own colour. A character would
/// draw on one desktop and stand in for a missing glyph on the next.
pub(crate) fn fold_chevron(open: bool, color: Rgba) -> impl IntoElement {
    chevron(if open { Chevron::Down } else { Chevron::Right }, color)
}

/// The chevron of a note that opens in place: down folded, and up open.
pub(crate) fn note_chevron(open: bool, color: Rgba) -> impl IntoElement {
    chevron(if open { Chevron::Up } else { Chevron::Down }, color)
}

fn chevron(way: Chevron, color: Rgba) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let scale = f32::from(bounds.size.width) / 16.;
            let at = |x: f32, y: f32| {
                gpui::point(
                    bounds.origin.x + px(x * scale),
                    bounds.origin.y + px(y * scale),
                )
            };
            let mut path = gpui::PathBuilder::stroke(px(1.8 * scale));
            match way {
                Chevron::Down => {
                    path.move_to(at(3.5, 6.));
                    path.line_to(at(8., 10.5));
                    path.line_to(at(12.5, 6.));
                }
                Chevron::Up => {
                    path.move_to(at(3.5, 10.));
                    path.line_to(at(8., 5.5));
                    path.line_to(at(12.5, 10.));
                }
                Chevron::Right => {
                    path.move_to(at(6., 3.5));
                    path.line_to(at(10.5, 8.));
                    path.line_to(at(6., 12.5));
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(super::metrics::ROW_MARK))
    .flex_none()
}

#[cfg(test)]
thread_local! {
    static TEXT_LAYOUTS: std::cell::RefCell<std::collections::HashMap<String, gpui::TextLayout>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Renders `text`, capturing its gpui `TextLayout` under `key` in tests so
/// window tests can assert the drawn text ends in `"…"` inside its element's
/// bounds. In non-test builds this hands the string straight to gpui.
pub(crate) fn text_measured(key: &str, text: impl Into<SharedString>) -> AnyElement {
    #[cfg(test)]
    {
        let styled = gpui::StyledText::new(text.into());
        let layout = styled.layout().clone();
        TEXT_LAYOUTS.with(|map| {
            map.borrow_mut().insert(key.to_string(), layout);
        });
        styled.into_any_element()
    }
    #[cfg(not(test))]
    {
        let _ = key;
        text.into().into_any_element()
    }
}

/// As [`text_measured`], with the part `at` of the text in `color`: one text,
/// so that it ends in one ellipsis where it is cut.
pub(crate) fn text_measured_in(
    key: &str,
    text: impl Into<SharedString>,
    at: std::ops::Range<usize>,
    color: Rgba,
) -> AnyElement {
    let styled = gpui::StyledText::new(text.into()).with_highlights([(
        at,
        gpui::HighlightStyle {
            color: Some(color.into()),
            ..Default::default()
        },
    )]);
    #[cfg(test)]
    TEXT_LAYOUTS.with(|map| {
        (map.borrow_mut()).insert(key.to_string(), styled.layout().clone());
    });
    #[cfg(not(test))]
    let _ = key;
    styled.into_any_element()
}

/// Returns the last painted `(text, bounds)` captured by [`text_measured`]
/// under `key`.
#[cfg(test)]
pub(crate) fn measured_text(key: &str) -> (String, gpui::Bounds<Pixels>) {
    TEXT_LAYOUTS.with(|map| {
        let map = map.borrow();
        let layout = map
            .get(key)
            .unwrap_or_else(|| panic!("no measured text layout recorded for {key:?}"));
        (layout.text(), layout.bounds())
    })
}

/// The rightmost point any character boundary of the text captured by
/// [`text_measured`] under `key` was painted at: the bounds are the text's
/// box, which a line kept from wrapping runs past (footplate-4ffe).
#[cfg(test)]
pub(crate) fn measured_reach(key: &str) -> Pixels {
    TEXT_LAYOUTS.with(|map| {
        let map = map.borrow();
        let layout = map
            .get(key)
            .unwrap_or_else(|| panic!("no measured text layout recorded for {key:?}"));
        let text = layout.text();
        text.char_indices()
            .map(|(at, _)| at)
            .chain([text.len()])
            .filter_map(|at| layout.position_for_index(at))
            .map(|at| at.x)
            .fold(layout.bounds().left(), Pixels::max)
    })
}

/// The fewest choices a Select offers before the kit adds its search box.
pub(crate) const SEARCH_AT: usize = 10;

/// One choice of a kit Select ([`ChoiceSelect`]): the value the pick
/// carries, the words its row and field say, the debug selector its row is
/// found by in a test, and an optional quiet note drawn at the row's right
/// (the Voice and Microphone pickers), with its own name and note selectors
/// where a test measures them separately.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Choice {
    pub value: String,
    pub words: SharedString,
    pub selector: SharedString,
    pub note: Option<SharedString>,
    pub name_selector: Option<SharedString>,
    pub note_selector: Option<SharedString>,
}

impl Choice {
    pub(crate) fn new(
        value: impl Into<String>,
        words: impl Into<SharedString>,
        selector: impl Into<SharedString>,
    ) -> Self {
        Self {
            value: value.into(),
            words: words.into(),
            selector: selector.into(),
            note: None,
            name_selector: None,
            note_selector: None,
        }
    }

    pub(crate) fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub(crate) fn part_selectors(
        mut self,
        name: impl Into<SharedString>,
        note: impl Into<SharedString>,
    ) -> Self {
        self.name_selector = Some(name.into());
        self.note_selector = Some(note.into());
        self
    }
}

impl SelectItem for Choice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.words.clone()
    }

    fn value(&self) -> &String {
        &self.value
    }

    /// A row is found by its note too, as it is read.
    fn matches(&self, query: &str) -> bool {
        let query = query.to_lowercase();
        (std::iter::once(&self.words).chain(&self.note))
            .any(|words| words.to_lowercase().contains(&query))
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let selector = self.selector.clone();
        div()
            .debug_selector(move || selector.to_string())
            .flex_1()
            .w_full()
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .child(self.words.clone())
    }
}

/// A searchable list of [`Choice`]s for the kit's Select. Two-part rows
/// (Voice and Microphone, which carry a quiet note) render through
/// [`SelectDelegate::render_item`] so the row spans the full width with the
/// name on the left and the note at the right before the kit's check mark
/// (the default adapter wraps `SelectItem::render` in a non-growing div).
pub(crate) struct ChoiceList(SearchableVec<Choice>);

impl ChoiceList {
    pub(crate) fn new(items: Vec<Choice>) -> Self {
        Self(SearchableVec::new(items))
    }
}

impl SelectDelegate for ChoiceList {
    type Item = Choice;

    fn items_count(&self, section: usize) -> usize {
        self.0.items_count(section)
    }

    fn item(&self, ix: IndexPath) -> Option<&Choice> {
        self.0.item(ix)
    }

    fn position<V>(&self, value: &V) -> Option<IndexPath>
    where
        Choice: SelectItem<Value = V>,
        V: PartialEq,
    {
        self.0.position(value)
    }

    fn perform_search(&mut self, query: &str, window: &mut Window, cx: &mut App) -> Task<()> {
        self.0.perform_search(query, window, cx)
    }

    fn render_item(
        &self,
        _ix: IndexPath,
        item: &Choice,
        checked: bool,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let note = item.note.as_ref()?;
        let selector = item.selector.clone();
        // A short note is whole and the name is cut for it, but where the two
        // are measured apart: a device's name has the most of the row there.
        let measured = item.name_selector.is_some();
        let name = div()
            .when_some(item.name_selector.clone(), |el, at| {
                el.debug_selector(move || at.to_string())
                    .max_w(rems(16.))
                    .flex_shrink_0()
            })
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .child(match item.name_selector.as_deref() {
                Some(key) => text_measured(key, item.words.clone()),
                None => item.words.clone().into_any_element(),
            });
        let right = div()
            .debug_selector({
                let row = item.selector.clone();
                let at = item.note_selector.clone();
                move || at.map_or_else(|| format!("{row} note"), |at| at.to_string())
            })
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .text_size(rems(TYPE_META))
            .text_color(cx.theme().muted_foreground)
            .child(match item.note_selector.as_deref() {
                Some(key) => text_measured(key, note.clone()),
                None => note.clone().into_any_element(),
            });
        let check = Icon::new(IconName::Check)
            .xsmall()
            .flex_shrink_0()
            .when(!checked, |el| el.invisible());
        Some(
            div()
                .debug_selector(move || selector.to_string())
                .flex_1()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(name)
                .child(
                    div()
                        .min_w_0()
                        .when(!measured, |el| el.flex_none())
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(right)
                        .child(check),
                )
                .into_any_element(),
        )
    }
}

/// The kit's Select element over a [`Picker`]'s state, capped at the
/// 14-rem list height so a long list fits under its field inside the
/// window instead of covering its own field.
pub(crate) fn select(picker: &Picker) -> Select<ChoiceList> {
    Select::new(&picker.state)
        .menu_max_h(rems(14.))
        .icon(IconName::ChevronsUpDown)
}

/// The kit's one-line Input element over an [`InputState`].
pub(crate) fn input(state: &Entity<InputState>) -> Input {
    Input::new(state)
}

/// The kit's multi-line Textarea element over a [`TextareaState`].
pub(crate) fn textarea(state: &Entity<TextareaState>) -> Textarea {
    Textarea::new(state)
}

/// Sets a kit [`InputState`]'s text where the caller has no `&mut Window` in
/// hand (an async callback or a model change): updates the window at once
/// where it is not borrowed on the call stack, else defers until the current
/// update finishes.
pub(crate) fn set_input_value(
    handle: AnyWindowHandle,
    field: &Entity<InputState>,
    text: String,
    cx: &mut App,
) {
    let field = field.clone();
    let again = text.clone();
    if handle
        .update(cx, |_, window, cx| {
            field.update(cx, |input, cx| input.set_value(text, window, cx))
        })
        .is_err()
    {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                field.update(cx, |input, cx| input.set_value(again, window, cx))
            });
        });
    }
}

/// Sets a kit [`TextareaState`]'s text where the caller has no `&mut Window`
/// in hand (an async callback or a model change): updates the window at once
/// where it is not borrowed on the call stack, else defers until the current
/// update finishes.
pub(crate) fn set_textarea_value(
    handle: AnyWindowHandle,
    field: &Entity<TextareaState>,
    text: String,
    cx: &mut App,
) {
    let field = field.clone();
    let again = text.clone();
    if handle
        .update(cx, |_, window, cx| {
            field.update(cx, |input, cx| input.set_value(text, window, cx))
        })
        .is_err()
    {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                field.update(cx, |input, cx| input.set_value(again, window, cx))
            });
        });
    }
}

/// Sets a kit [`TextareaState`]'s text and places the caret at its end without
/// moving focus, where the caller has no `&mut Window` in hand: updates the
/// window at once where it is not borrowed on the call stack, else defers
/// until the current update finishes.
pub(crate) fn set_textarea_value_at_end(
    handle: AnyWindowHandle,
    field: &Entity<TextareaState>,
    text: String,
    cx: &mut App,
) {
    let apply = |field: &Entity<TextareaState>, text: String, window: &mut Window, cx: &mut App| {
        field.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            let end = input.text().len();
            input.set_selected_range(end..end, cx);
        });
    };
    let field = field.clone();
    let again = text.clone();
    if handle
        .update(cx, |_, window, cx| apply(&field, text, window, cx))
        .is_err()
    {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| apply(&field, again, window, cx));
        });
    }
}

/// Sets a kit [`TextareaState`]'s placeholder where the caller has no
/// `&mut Window` in hand: updates the window at once where it is not
/// borrowed, else defers until the current update finishes.
pub(crate) fn set_textarea_placeholder(
    handle: AnyWindowHandle,
    field: &Entity<TextareaState>,
    placeholder: String,
    cx: &mut App,
) {
    let field = field.clone();
    let again = placeholder.clone();
    if handle
        .update(cx, |_, window, cx| {
            field.update(cx, |input, cx| {
                input.set_placeholder(placeholder, window, cx)
            })
        })
        .is_err()
    {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                field.update(cx, |input, cx| input.set_placeholder(again, window, cx))
            });
        });
    }
}

/// Sets a kit [`InputState`]'s placeholder where the caller has no
/// `&mut Window` in hand: updates the window at once where it is not
/// borrowed, else defers until the current update finishes.
pub(crate) fn set_input_placeholder(
    handle: AnyWindowHandle,
    field: &Entity<InputState>,
    placeholder: String,
    cx: &mut App,
) {
    let field = field.clone();
    let again = placeholder.clone();
    if handle
        .update(cx, |_, window, cx| {
            field.update(cx, |input, cx| {
                input.set_placeholder(placeholder, window, cx)
            })
        })
        .is_err()
    {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                field.update(cx, |input, cx| input.set_placeholder(again, window, cx))
            });
        });
    }
}

/// Sets a kit [`InputState`]'s masked flag where the caller has no
/// `&mut Window` in hand: updates the window at once where it is not
/// borrowed, else defers until the current update finishes.
pub(crate) fn set_input_masked(
    handle: AnyWindowHandle,
    field: &Entity<InputState>,
    masked: bool,
    cx: &mut App,
) {
    let field = field.clone();
    if handle
        .update(cx, |_, window, cx| {
            field.update(cx, |input, cx| input.set_masked(masked, window, cx))
        })
        .is_err()
    {
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                field.update(cx, |input, cx| input.set_masked(masked, window, cx))
            });
        });
    }
}

/// The kit's Select state for every picker in footplate.
pub(crate) type ChoiceSelect = SelectState<ChoiceList>;

/// One kit Select held by the window: its [`ChoiceSelect`], its focus
/// handle while shut (the kit hands the list's focus while open, and says
/// so no other way), the choices it was last given (so each frame tells it
/// only what changed), and whether it was made searchable (lists past
/// [`SEARCH_AT`] items; the kit has no setter, so crossing the line remakes
/// the state while shut).
pub(crate) struct Picker {
    pub state: Entity<ChoiceSelect>,
    closed: FocusHandle,
    given: Vec<Choice>,
    searchable: bool,
}

impl Picker {
    pub(crate) fn new(
        searchable: bool,
        on_pick: impl Fn(&mut Footplate, String, &mut Window, &mut Context<Footplate>) + 'static,
        window: &mut Window,
        cx: &mut Context<Footplate>,
    ) -> Self {
        let state = cx.new(|cx| {
            SelectState::new(ChoiceList::new(Vec::new()), None, window, cx).searchable(searchable)
        });
        cx.subscribe_in(
            &state,
            window,
            move |this, _, event: &SelectEvent<ChoiceList>, window, cx| {
                let SelectEvent::Confirm(Some(value)) = event else {
                    return;
                };
                on_pick(this, value.clone(), window, cx);
            },
        )
        .detach();
        // The kit's cancel restores the cursor with `ListState::set_selected_index`,
        // which does not scroll: re-applying the committed value on dismiss puts
        // the scroll back on the chosen row for the next open.
        cx.subscribe_in(&state, window, |_, state, _: &DismissEvent, window, cx| {
            state.update(cx, |select, cx| {
                if let Some(value) = select.selected_value().cloned() {
                    select.set_selected_value(&value, window, cx);
                }
            });
        })
        .detach();
        let closed = state.focus_handle(cx);
        Self {
            state,
            closed,
            given: Vec::new(),
            searchable,
        }
    }

    pub(crate) fn is_open(&self, cx: &App) -> bool {
        self.state.focus_handle(cx) != self.closed
    }

    /// Calls `opened` whenever this Select's list transitions from shut to
    /// open.
    pub(crate) fn on_open(
        &self,
        opened: impl Fn(&mut Footplate, &mut Context<Footplate>) + 'static,
        cx: &mut Context<Footplate>,
    ) {
        let closed = self.closed.clone();
        let was_open = Cell::new(false);
        cx.observe(&self.state, move |this, state, cx| {
            let open = state.focus_handle(cx) != closed;
            let prev = was_open.replace(open);
            if open && !prev {
                opened(this, cx);
            }
        })
        .detach();
    }

    /// Gives the Select its choices and chosen value where either changed,
    /// remaking the state while shut if its length crossed [`SEARCH_AT`].
    /// A chosen value not among `items` leaves no row checked so the
    /// Select's placeholder stands in its trigger.
    pub(crate) fn sync(
        &mut self,
        items: Vec<Choice>,
        chosen: &str,
        make: impl FnOnce(bool, &mut Window, &mut Context<Footplate>) -> Self,
        window: &mut Window,
        cx: &mut Context<Footplate>,
    ) {
        let want_search = items.len() > SEARCH_AT;
        if want_search != self.searchable && !self.is_open(cx) {
            *self = make(want_search, window, cx);
        }
        if self.given != items {
            self.given = items.clone();
            self.state.update(cx, |select, cx| {
                select.set_items(ChoiceList::new(items), window, cx)
            });
        }
        let expected = self
            .given
            .iter()
            .any(|choice| choice.value == chosen)
            .then_some(chosen);
        let shown = self.state.read(cx).selected_value().cloned();
        if shown.as_deref() != expected {
            self.state.update(cx, |select, cx| match expected {
                Some(value) => select.set_selected_value(&value.to_string(), window, cx),
                None => select.set_selected_index(None, window, cx),
            });
        }
    }

    /// Opens the list as a press on its field opens it, by the kit's own
    /// action on the field, once the frame that draws the field is done.
    pub(crate) fn open_later(&self, window: &mut Window, cx: &mut Context<Footplate>) {
        let select = self.state.clone();
        cx.defer_in(window, move |_, window, cx| {
            let focus = select.read(cx).focus_handle(cx);
            focus.focus(window, cx);
            focus.dispatch_action(&SelectDown, window, cx);
        });
    }
}

/// A raised signal cabin above the track, on the rail's 24-unit grid.
pub(crate) fn signalbox_glyph(color: Rgba) -> impl IntoElement {
    glyph_canvas(move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(1.8 * s));
        for (x, y, u, v) in [
            (2., 8., 12., 2.),
            (12., 2., 22., 8.),
            (4., 8., 20., 8.),
            (5., 8., 5., 15.),
            (19., 8., 19., 15.),
            (4., 15., 20., 15.),
            (10., 8., 10., 15.),
            (14., 8., 14., 15.),
            (7., 15., 7., 21.),
            (17., 15., 17., 21.),
            (3., 21., 21., 21.),
        ] {
            glyph_line(&mut path, o, s, x, y, u, v);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
}

/// A ribbed shipping container on a flat wagon.
pub(super) fn work_glyph(color: Rgba) -> impl IntoElement {
    glyph_canvas(move |o, s, w| {
        let mut path = gpui::PathBuilder::stroke(px(1.85 * s));
        glyph_poly(
            &mut path,
            o,
            s,
            &[(3., 15.), (3., 3.), (21., 3.), (21., 15.)],
        );
        for x in [7.5, 12., 16.5] {
            glyph_line(&mut path, o, s, x, 6., x, 12.);
        }
        glyph_line(&mut path, o, s, 1., 15., 23., 15.);
        for x in [6.5, 17.5] {
            glyph_circle(&mut path, o, s, x, 18., 2.25);
        }
        if let Ok(path) = path.build() {
            w.paint_path(path, color);
        }
    })
}

/// Every shared piece in each of its states, over the pane's ground, for the
/// picture `pieces` (`src/shot.rs`): what a view of the window is made of,
/// seen at once. A debug build's alone, and no view of the window.
#[cfg(debug_assertions)]
pub(crate) fn gallery(palette: Palette) -> impl IntoElement {
    let row = || div().flex().flex_row().flex_wrap().items_center().gap_3();
    let buttons = |small: bool| {
        let at = |name: &str| match small {
            true => format!("piece {name} row"),
            false => format!("piece {name}"),
        };
        let sized = move |button: Button| match small {
            true => in_row(button),
            false => button,
        };
        row()
            .child(sized(tipped(
                button_filled(at("filled"), "Approve in Home"),
                &at("filled"),
                tip_of("Approve", Some("\u{2318}\u{21a9}".into()))
                    .help("Runs the command on the card, once, on the yard\u{2019}s own machine and as its operator."),
            )))
            .child(sized(button_bezel(at("bezel"), "Copy Path")))
            .child(sized(button_plain(at("plain"), "Put Aside")))
            .child(sized(button_danger(at("danger"), "Delete Route\u{2026}", palette)))
            .child(sized(button_symbol(
                at("symbol"),
                IconName::Plus,
                tip_of("New Group", Some("N".into())),
            )))
            .child(sized(button_bezel(at("off"), "Save").disabled(true)))
            .child(sized(button_filled(at("filled off"), "Send").disabled(true)))
            .child(sized(button_danger(at("danger off"), "Delete", palette).disabled(true)))
    };
    let float = |level: Level, name: &'static str| {
        floating(div(), level, palette)
            .debug_selector(move || format!("piece {name}"))
            .w(px(240.))
            .p_4()
            .text_size(rems(TYPE_LABEL))
            .child(name)
    };
    div()
        .id("gallery")
        .debug_selector(|| "gallery".to_string())
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .bg(palette.ground)
        .child(
            div()
                .p_6()
                .flex()
                .flex_col()
                .gap_5()
                .child(buttons(false))
                .child(buttons(true))
                .child(pieces_of_a_pane(palette))
                .child(
                    row()
                        .gap_8()
                        .child(float(Level::Pop, "popover"))
                        .child(float(Level::Sheet, "sheet")),
                ),
        )
}

/// The gallery's heads, groups and what stands in them.
#[cfg(debug_assertions)]
fn pieces_of_a_pane(palette: Palette) -> Div {
    let mark = |shape, color| status_mark(shape, color, palette);
    let marks = div()
        .flex()
        .items_center()
        .gap_3()
        .child(mark(MarkShape::Dot, palette.ok))
        .child(mark(MarkShape::Dot, palette.accent))
        .child(mark(MarkShape::Ring, palette.ok))
        .child(mark(MarkShape::Triangle, palette.warn))
        .child(kit_link("piece link".into(), "A Link"));
    let name = |words: &'static str| div().w(px(140.)).text_size(rems(TYPE_LABEL)).child(words);
    let heads: Vec<(SharedString, Length)> = vec![
        ("Group".into(), px(140.).into()),
        ("Runs".into(), px(140.).into()),
    ];
    let views: [(&str, &str, Option<Tip>); 3] = [
        ("piece list", "List", Some(tip_of("List", None))),
        ("piece board", "Board", None),
        ("piece build", "Build", None),
    ];
    let head = pane_head("piece", "Agent Groups", palette)
        .back("Decide", |_, _, _| {})
        .quiet("4 groups, 2 at work, and words that are the first to go")
        .trail(segmented("piece views", &views, 1, |_, _, _| {}))
        .trail(button_bezel("piece new", "New Group\u{2026}"));
    let settings = group("piece settings", palette)
        .child(setting_row(
            "piece setting one",
            "Reduce Motion",
            Some("What opens stands at once."),
            switch("piece one", true, Some(tip_words("On")), |_, _, _| {}),
            true,
            palette,
        ))
        .child(setting_row(
            "piece setting two",
            "Start at Login",
            None,
            switch("piece two", false, None, |_, _, _| {}),
            false,
            palette,
        ));
    let table = group("piece table", palette)
        .child(group_heads(heads, palette))
        .child(
            group_row("piece row one", true, palette)
                .child(name("builders"))
                .child(marks),
        )
        .child(group_row("piece row two", false, palette).child(name("reviewers")));
    let glyph = Icon::new(IconName::Inbox)
        .size(px(32.))
        .text_color(palette.faint)
        .into_any_element();
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(div().mx(px(-PANE_SIDE)).child(head))
        .child(measure(
            FORM_WIDTH,
            false,
            div()
                .child(section_label("piece", "General", palette))
                .child(settings)
                .child(div().pt_2().child(setting_note(
                    "piece note",
                    "What this sends stands here whole, however long it is, since it is what the person agrees to.",
                    palette,
                )))
                .child(section_label("piece table", "Agents", palette))
                .child(table),
        ))
        .child(code_block(
            "piece code",
            "yardr serve --home /Users/jo/.yardr --at 127.0.0.1:4780",
            true,
            palette,
        ))
        .child(div().h(px(220.)).child(empty_state(
            "piece empty",
            glyph,
            "Nothing Waits for You",
            "What a crew asks of you comes here.",
            Some(button_bezel("piece empty button", "Show Answered")),
            palette,
        )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_that_is_off_has_no_colour_of_its_own() {
        let (live, off) = (gpui::black(), gpui::black().opacity(0.5));
        let red = gpui::rgb(0xb01e2b);
        assert_eq!(word_color(live, live, red), red.into());
        assert_eq!(word_color(off, live, red), off);
    }

    #[test]
    fn a_tip_says_its_title_its_key_and_its_sentence() {
        let tip = tip_of("Undo", Some("\u{2318}Z".into()));
        assert_eq!(
            tip_text(&tip),
            ("Undo".into(), Some("\u{2318}Z".into()), None)
        );
        assert_eq!(tip_said(&tip), "Undo (\u{2318}Z)");
        let tip = tip.help("Writes back the group as it was.");
        assert_eq!(
            tip_text(&tip).2.as_deref(),
            Some("Writes back the group as it was.")
        );
        assert_eq!(
            tip_said(&tip),
            "Undo (\u{2318}Z) \u{b7} Writes back the group as it was."
        );
        // What is no command names no key.
        let tip = tip_words("Read from the yard a minute ago");
        assert_eq!(
            tip_text(&tip),
            ("Read from the yard a minute ago".into(), None, None)
        );
        assert_eq!(tip_said(&tip), "Read from the yard a minute ago");
    }
}
