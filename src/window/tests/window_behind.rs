//! Window tests of the window behind another.

use super::*;
use crate::theme::{Front, Palette};
use gpui_kit::component::theme::Theme as Kit;

/// What the window is drawn in: its palette, and the kit's filled button.
fn drawn_in(cx: &mut VisualTestContext) -> (Palette, gpui::Hsla) {
    cx.update(|window, cx| (Palette::now(window, cx), Kit::global(cx).primary))
}

/// A window that has not come to the front yet is drawn as it will be there.
/// One that goes behind another draws its filled button and its selection
/// grey, the kit's controls with it, and has its colours again as it comes
/// back.
#[gpui::test]
fn a_window_that_goes_behind_is_grey_until_it_comes_back(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let (front, primary) = drawn_in(cx);
    assert!(!view.read_with(cx, |v, _| v.front || v.been_front));
    assert!(cx.update(|_, cx| Front::of(cx)));
    assert_eq!(primary, front.button.into());

    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert_eq!(drawn_in(cx), (front, primary));

    cx.deactivate_window();
    cx.run_until_parked();
    let (behind, primary) = drawn_in(cx);
    assert_eq!(behind, front.behind());
    assert_ne!(behind.button, front.button);
    assert_eq!(primary, behind.button.into());
    // What tells the person something keeps its colour.
    assert_eq!(
        (behind.accent, behind.warn, behind.ok, behind.text_accent),
        (front.accent, front.warn, front.ok, front.text_accent)
    );

    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert_eq!(drawn_in(cx), (front, front.button.into()));
}
