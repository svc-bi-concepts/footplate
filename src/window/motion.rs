//! What enters the window with motion: a popover, a sheet, a drawer. Each
//! fades in over a few pixels of travel and is then the element it was
//! handed; nothing moves on leaving, and nothing a person does waits for any
//! of it. The rules are plain functions. Where the system asks for less
//! motion (`Means::motion` puts its word in `App::reduce_motion`) a float
//! stands where it belongs on its first frame. A menu, a Select's list and a
//! dialog are the kit's, and get none of this.
//!
//! What the window does as it comes to the front or goes behind another is
//! here too: both the word on motion and `theme::Front` are read then.

use super::Footplate;
use gpui::{
    Animation, AnimationElement, AnimationExt, App, Context, ElementId, Rgba, Window,
    ease_out_quint, prelude::*, px,
};
use std::time::Duration;

/// What is small and hangs from a control.
pub(crate) const FAST_MS: u64 = 120;
/// What takes a part of the window.
pub(crate) const STANDARD_MS: u64 = 180;

/// What enters: how it comes follows from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    /// A popover at the control it was opened from.
    Pop,
    /// A sheet, a toast, the screen: from above.
    Drop,
    /// A drawer, from the window's trailing edge.
    Slide,
}

/// Where a [`Kind::Pop`] stands from the control it hangs from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Side {
    Below,
    Above,
}

/// How a kind enters: for how long, over how many pixels, and whether it
/// fades in on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spec {
    pub ms: u64,
    pub travel: f32,
    pub fade: bool,
}

/// How `kind` enters; with `reduce`, not at all: it is there.
pub(crate) fn spec(kind: Kind, reduce: bool) -> Spec {
    let (ms, travel) = match kind {
        _ if reduce => (0, 0.),
        Kind::Pop => (FAST_MS, 4.),
        Kind::Drop => (STANDARD_MS, 8.),
        Kind::Slide => (STANDARD_MS, 24.),
    };
    Spec {
        ms,
        travel,
        fade: !reduce,
    }
}

/// How far right and how far down of its place a float of `kind` is drawn
/// while `left` of its travel is still to go: a popover closes in on its
/// control, from under it or from over it.
fn off(kind: Kind, side: Side, left: f32) -> (f32, f32) {
    match (kind, side) {
        (Kind::Pop, Side::Below) => (0., left),
        (Kind::Pop, Side::Above) | (Kind::Drop, _) => (0., -left),
        (Kind::Slide, _) => (left, 0.),
    }
}

/// The one run of `spec`, eased out. gpui divides by its length, so that of
/// no motion is the least there is and is never run through
/// (`App::reduce_motion` draws the end at once).
fn run(spec: Spec) -> Animation {
    Animation::new(Duration::from_millis(spec.ms.max(1))).with_easing(ease_out_quint())
}

/// `el` entering as `kind` does, from the frame it is first drawn under `id`
/// in: the id names what the float is of, so that the next one enters too.
/// The travel is a pair of margins that add up to nothing, so that what
/// stands beside it, and an absolute layer's own edges, keep their place;
/// at the end there is neither, and `el` is as it was handed.
pub(crate) fn enter<E: IntoElement + Styled + 'static>(
    el: E,
    id: impl Into<ElementId>,
    kind: Kind,
    side: Side,
    cx: &App,
) -> AnimationElement<E> {
    let spec = spec(kind, cx.reduce_motion());
    el.with_animation(id, run(spec), move |el, at| {
        if at >= 1. {
            return el;
        }
        let (right, down) = off(kind, side, spec.travel * (1. - at));
        let el = match right == 0. {
            true => el.mt(px(down)).mb(px(-down)),
            false => el.ml(px(right)).mr(px(-right)),
        };
        match spec.fade {
            true => el.opacity(at),
            false => el,
        }
    })
}

/// `layer`, the ground a [`Kind::Drop`] stands on, darkening to `ground` as
/// that comes: it does not travel, and what stands on it fades by itself.
pub(crate) fn darken<E: IntoElement + Styled + 'static>(
    layer: E,
    id: impl Into<ElementId>,
    ground: Rgba,
    cx: &App,
) -> AnimationElement<E> {
    let spec = spec(Kind::Drop, cx.reduce_motion());
    layer.with_animation(id, run(spec), move |layer, at| {
        layer.bg(Rgba {
            a: ground.a * at.clamp(0., 1.),
            ..ground
        })
    })
}

impl Footplate {
    /// Follows the window to the front and behind another one: the colours
    /// it is drawn in (`theme::Front`), and the system's word on motion,
    /// which is asked again then, since a person changes it in another
    /// window. gpui draws the window again on either.
    pub(crate) fn watch_front(window: &mut Window, cx: &mut Context<Self>) {
        cx.defer_in(window, |this, window, cx| this.front_moved(window, cx));
        cx.observe_window_activation(window, |this, window, cx| this.front_moved(window, cx))
            .detach();
    }

    fn front_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.means.motion.clone())(cx);
        let front = window.is_window_active();
        self.been_front |= front;
        let front = !crate::theme::behind(front, self.been_front);
        // The `behind` picture is of a window nothing ever put in front.
        #[cfg(all(debug_assertions, unix))]
        let front = front && !crate::shot::behind();
        if crate::theme::Front::of(cx) != front {
            cx.set_global(crate::theme::Front(front));
            window.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 3] = [Kind::Pop, Kind::Drop, Kind::Slide];

    /// Where the system asks for less motion there is none: no time, no
    /// travel and no fade, whatever enters.
    #[test]
    fn reduce_motion_is_no_motion() {
        for kind in KINDS {
            let none = Spec {
                ms: 0,
                travel: 0.,
                fade: false,
            };
            assert_eq!(spec(kind, true), none, "{kind:?}");
        }
    }

    /// What is small is quick, and nothing takes longer than a person would
    /// see as waiting.
    #[test]
    fn each_kind_enters_by_its_own_measure() {
        let told = |kind| {
            let spec = spec(kind, false);
            (spec.ms, spec.travel, spec.fade)
        };
        assert_eq!(told(Kind::Pop), (120, 4., true));
        assert_eq!(told(Kind::Drop), (180, 8., true));
        assert_eq!(told(Kind::Slide), (180, 24., true));
    }

    /// A popover comes at its control from the side it stands on, a sheet
    /// down and a drawer from the right, and each ends in its place.
    #[test]
    fn a_float_comes_from_where_it_belongs() {
        assert_eq!(off(Kind::Pop, Side::Below, 4.), (0., 4.));
        assert_eq!(off(Kind::Pop, Side::Above, 4.), (0., -4.));
        for side in [Side::Below, Side::Above] {
            assert_eq!(off(Kind::Drop, side, 8.), (0., -8.));
            assert_eq!(off(Kind::Slide, side, 24.), (24., 0.));
            for kind in KINDS {
                let (right, down) = off(kind, side, 0.);
                assert!(right == 0. && down == 0., "{kind:?} {side:?}");
            }
        }
    }
}
