//! The small pieces the window draws with: its glyphs, the band of its
//! top, its links, its fields and its selects.

use std::cell::Cell;

use gpui::{
    AnyElement, AnyWindowHandle, App, Context, DismissEvent, Div, Entity, FocusHandle, Focusable,
    Pixels, Rgba, SharedString, Task, Window, div, prelude::*, px, rems,
};
use gpui_kit::base::actions::SelectDown;
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Sizable,
    input::{Input, InputState, Textarea, TextareaState},
    link::Link,
    select::{SearchableVec, Select, SelectDelegate, SelectEvent, SelectItem, SelectState},
    tab::Tab,
};

use super::Footplate;
use crate::model::Outcome;
use crate::select::{self, Selection};
use crate::theme::{Palette, TYPE_META};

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

/// Counts keep the same type, ink and surface in headings and tabs.
pub(super) fn count_chip(count: usize, p: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(p.faint)
        .px_2()
        .py_0p5()
        .rounded_md()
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

/// A rail glyph's side in pixels. Its 24-unit grid is then a pixel a unit,
/// and every icon of the rail is drawn on it in one line ([`RAIL_LINE`]).
/// Fixed pixels, not rems, as the labels under the glyphs are: the rail
/// keeps its size whatever the text.
pub(crate) const RAIL_GLYPH: f32 = 24.;

/// The line of the rail's icons in pixels, and of the menu's beside them.
const RAIL_LINE: f32 = 1.5;

/// An icon of the rail or of the menu at its chip, `size` pixels a side:
/// what `trace` draws, in the rail's line with round ends. The line keeps
/// its pixels where the icon is drawn smaller.
fn line_glyph(
    size: f32,
    color: Rgba,
    trace: impl Fn(&mut gpui::PathBuilder, gpui::Point<Pixels>, f32) + 'static,
) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let round = gpui::StrokeOptions {
            line_width: RAIL_LINE,
            line_cap: gpui::LineCap::Round,
            line_join: gpui::LineJoin::Round,
            ..Default::default()
        };
        let mut path = gpui::PathBuilder::default().with_style(gpui::PathStyle::Stroke(round));
        trace(&mut path, o, s);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    })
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
/// still be answered), `x` declined.
pub(crate) fn outcome_glyph(outcome: Outcome, size: f32, color: Rgba) -> impl IntoElement {
    glyph_canvas_at(size, move |o, s, window| {
        let mut path = gpui::PathBuilder::stroke(px(2. * s));
        match outcome {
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

/// The kit's track glyph at `size` pixels: two rails with three sleepers,
/// its strokes the track-icon asset's (two rails 10 apart, three sleepers,
/// 24 by 24). Build's Linked yard tile draws it at a tile glyph's size,
/// beside the agents' and the script's.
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

/// The track in the rail's line, its sleepers as thin as its rails: Lines'
/// icon.
pub(crate) fn track_glyph(color: Rgba) -> impl IntoElement {
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        glyph_line(path, o, s, 7., 1.5, 7., 22.5);
        glyph_line(path, o, s, 17., 1.5, 17., 22.5);
        for y in [5.5, 12., 18.5] {
            glyph_line(path, o, s, 4.5, y, 19.5, y);
        }
    })
}

/// Two speech bubbles, the nearer one whole and the other behind its
/// shoulder: Chat's icon.
pub(crate) fn chat_glyph(color: Rgba) -> impl IntoElement {
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        // The bubble that speaks, clockwise from its top left, with its
        // tail at its lower left.
        glyph_poly(path, o, s, &[(5.25, 3.), (13.25, 3.)]);
        glyph_arc(path, o, s, 2.5, 15.75, 5.5);
        path.line_to(gpui::point(o.x + px(15.75 * s), o.y + px(10.5 * s)));
        glyph_arc(path, o, s, 2.5, 13.25, 13.);
        for (x, y) in [(8.5, 13.), (5., 16.25), (5., 13.)] {
            path.line_to(gpui::point(o.x + px(x * s), o.y + px(y * s)));
        }
        glyph_arc(path, o, s, 2.5, 2.75, 10.5);
        path.line_to(gpui::point(o.x + px(2.75 * s), o.y + px(5.5 * s)));
        glyph_arc(path, o, s, 2.5, 5.25, 3.);
        // The answer behind it, open where the first covers it, with its
        // tail at its lower right.
        glyph_poly(path, o, s, &[(18.75, 8.)]);
        glyph_arc(path, o, s, 2.5, 21.25, 10.5);
        path.line_to(gpui::point(o.x + px(21.25 * s), o.y + px(15.5 * s)));
        glyph_arc(path, o, s, 2.5, 19., 18.);
        for (x, y) in [(19., 21.25), (15.5, 18.), (12.25, 18.)] {
            path.line_to(gpui::point(o.x + px(x * s), o.y + px(y * s)));
        }
        glyph_arc(path, o, s, 2.5, 9.75, 16.25);
    })
}

/// A semaphore arm, diagonal on its post: decisions' glyph, stop or go.
pub(crate) fn semaphore_glyph(color: Rgba) -> impl IntoElement {
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        glyph_line(path, o, s, 6., 21., 6., 4.);
        glyph_line(path, o, s, 6., 5., 17., 11.);
        // The pivot, a dot a little wider than the line.
        glyph_circle(path, o, s, 6., 4., 0.55);
    })
}

/// A magnifier: Search's icon.
pub(crate) fn search_glyph(color: Rgba) -> impl IntoElement {
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        glyph_circle(path, o, s, 10.5, 10.5, 6.5);
        glyph_line(path, o, s, 15.3, 15.3, 21., 21.);
    })
}

/// A written page with its corner folded: Pages' icon.
pub(crate) fn page_glyph(color: Rgba) -> impl IntoElement {
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        glyph_poly(
            path,
            o,
            s,
            &[(6., 2.5), (14.5, 2.5), (19., 7.), (19., 21.5), (6., 21.5)],
        );
        path.close();
        glyph_poly(path, o, s, &[(14.5, 2.5), (14.5, 7.), (19., 7.)]);
        glyph_line(path, o, s, 9., 12., 16., 12.);
        glyph_line(path, o, s, 9., 15.5, 16., 15.5);
        glyph_line(path, o, s, 9., 19., 13., 19.);
    })
}

/// The settings' gear: eight teeth round a hub.
pub(crate) fn gear_glyph(color: Rgba) -> impl IntoElement {
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        // A tooth's four corners, from the hub's centre, turned an eighth
        // of the way round for each of the eight.
        const TOOTH: [(f32, f32); 4] = [(7.1, -1.7), (9.51, -1.28), (9.51, 1.28), (7.1, 1.7)];
        let teeth: Vec<(f32, f32)> = (0..8)
            .flat_map(|n| {
                let (sin, cos) = (n as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                TOOTH.map(|(x, y)| (12. + x * cos - y * sin, 12. + x * sin + y * cos))
            })
            .collect();
        glyph_poly(path, o, s, &teeth);
        path.close();
        glyph_circle(path, o, s, 12., 12., 3.);
    })
}

/// A plus in the rail's line: the icon of the menu's Add a yard, at `size`
/// pixels.
pub(crate) fn add_glyph(size: f32, color: Rgba) -> impl IntoElement {
    line_glyph(size, color, |path, o, s| {
        glyph_line(path, o, s, 12., 5., 12., 19.);
        glyph_line(path, o, s, 5., 12., 19., 12.);
    })
}

/// Three sliders, each with its knob: the icon of the yard's Config, at
/// `size` pixels.
pub(crate) fn sliders_glyph(size: f32, color: Rgba) -> impl IntoElement {
    line_glyph(size, color, |path, o, s| {
        for (y, knob) in [(6.5, 9.), (12., 15.), (17.5, 7.)] {
            glyph_line(path, o, s, 3., y, knob - 2., y);
            glyph_line(path, o, s, knob + 2., y, 21., y);
            glyph_circle(path, o, s, knob, y, 2.);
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
        .text_xs()
        .text_color(palette.faint)
        .child("sends when the yard answers")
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
        .child(div().debug_selector(move || id).child(label))
}

/// "? all keys", which opens the cheatsheet of the open view's keys:
/// the hint where keys are listed in prose, and where `?` is the
/// line's text. It takes its size from where it stands. `id` names
/// the place, one per hint, and the test finds it by that name: two
/// hints can stand at once, as the switcher's does over a card's.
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
/// the words' bounds for a test, as `hint` names the hint's.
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
        .text_xs()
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
                .child(text_measured(words, keys))
        }))
        .children(prose.then(|| div().child("·")))
        .child(keys_hint(hint, cx))
}

/// A fold's chevron, which says that a head opens its rows: Lucide's
/// chevron-right folded and chevron-down open, drawn with two strokes
/// at the row mark's size, in the head's own colour. A character would
/// draw on one desktop and stand in for a missing glyph on the next.
pub(crate) fn fold_chevron(open: bool, color: Rgba) -> impl IntoElement {
    chevron(if open { Chevron::Down } else { Chevron::Right }, color)
}

/// A note's control names the next action, so its arrow points in the
/// direction the text will move.
pub(super) fn note_chevron(expanded: bool, color: Rgba) -> impl IntoElement {
    chevron(if expanded { Chevron::Up } else { Chevron::Down }, color)
}

enum Chevron {
    Right,
    Down,
    Up,
}

fn chevron(direction: Chevron, color: Rgba) -> impl IntoElement {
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
            let points = match direction {
                Chevron::Right => [at(6., 3.5), at(10.5, 8.), at(6., 12.5)],
                Chevron::Down => [at(3.5, 6.), at(8., 10.5), at(12.5, 6.)],
                Chevron::Up => [at(3.5, 10.), at(8., 5.5), at(12.5, 10.)],
            };
            path.move_to(points[0]);
            path.line_to(points[1]);
            path.line_to(points[2]);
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
    /// The note stands whole, and the name has all the room it leaves.
    pub note_whole: bool,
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
            note_whole: false,
            name_selector: None,
            note_selector: None,
        }
    }

    pub(crate) fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// A note of a few words beside a name that may be long, as a model's
    /// subscription: the name alone is cut where the row has no room.
    pub(crate) fn whole_note(mut self, note: impl Into<SharedString>) -> Self {
        self.note_whole = true;
        self.note(note)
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
/// Where the row has no room the note gives way first, but for one that
/// stands whole ([`Choice::whole_note`]), whose name has the room of a check
/// mark the row does not show as well.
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
        let name = div()
            .when_some(item.name_selector.clone(), |el, at| {
                el.debug_selector(move || at.to_string()).max_w(rems(16.))
            })
            .when(!item.note_whole, |el| el.flex_shrink_0())
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .child(match item.name_selector.as_deref() {
                Some(key) => text_measured(key, item.words.clone()),
                None => item.words.clone().into_any_element(),
            });
        let right = div()
            .when_some(item.note_selector.clone(), |el, at| {
                el.debug_selector(move || at.to_string())
            })
            .min_w_0()
            .truncate()
            .overflow_hidden()
            .text_sm()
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
                        .when(item.note_whole, |el| el.flex_shrink_0())
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(right)
                        .children((checked || !item.note_whole).then_some(check)),
                )
                .into_any_element(),
        )
    }
}

/// The kit's Select element over a [`Picker`]'s state, capped at the
/// 14-rem list height so a long list fits under its field inside the
/// window instead of covering its own field.
pub(crate) fn select(picker: &Picker) -> Select<ChoiceList> {
    Select::new(&picker.state).menu_max_h(rems(14.))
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
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        glyph_poly(path, o, s, &[(2., 8.), (12., 2.), (22., 8.)]);
        for (x, y, u, v) in [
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
            glyph_line(path, o, s, x, y, u, v);
        }
    })
}

/// A ribbed shipping container on a flat wagon.
pub(super) fn work_glyph(color: Rgba) -> impl IntoElement {
    line_glyph(RAIL_GLYPH, color, |path, o, s| {
        glyph_poly(path, o, s, &[(3., 15.), (3., 3.), (21., 3.), (21., 15.)]);
        for x in [7.5, 12., 16.5] {
            glyph_line(path, o, s, x, 6., x, 12.);
        }
        glyph_line(path, o, s, 1., 15., 23., 15.);
        for x in [6.5, 17.5] {
            glyph_circle(path, o, s, x, 18., 2.25);
        }
    })
}
