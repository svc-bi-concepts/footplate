//! Window tests of what enters with motion, and nothing that waits on it.

use super::*;
use crate::window::agents::{CONFIRM_TALL, Question, question_box};
use crate::window::motion::{FAST_MS, STANDARD_MS};
use crate::window::ui;

const MENU: &str = "agents group builders menu";
const EDIT: &str = "agents group builders menu edit";
const PANEL: &str = "agents group builders edit";

/// The Yard view's Agent groups in a window of the pictures' size, with its
/// motion as the system of a person who asked for none less.
fn on_groups<'a>(
    yard: &Yard,
    cx: &'a mut TestAppContext,
) -> (Entity<Footplate>, &'a mut VisualTestContext) {
    a_yard_of_jo(yard);
    yard.answer("Providers", &providers_answer(""));
    yard.answer(
        "ProviderStatus",
        &status_answer(json!([]), status_kinds(), json!([]), json!([])),
    );
    yard.answer("Groups", &groups_answer());
    yard.answer("Routes", &routes_answer());
    let (view, cx) = opened(yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    wait(cx, "the groups", |cx| {
        groups_of(&view, cx).is_some() && providers_of(&view, cx).is_some()
    });
    click_on(cx, "agents tile");
    click_on(cx, "agents entry groups");
    wait(cx, "the bands", |cx| drawn(cx, MENU));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    (view, cx)
}

/// Opens `builders`' Edit panel from its menu.
fn open_edit(cx: &mut VisualTestContext) {
    click_on(cx, MENU);
    click_on(cx, EDIT);
    assert!(drawn(cx, PANEL));
}

/// What the frames asked for so far draw once `ms` have gone; how many of
/// them there were.
fn frame_after(cx: &mut VisualTestContext, ms: u64) -> usize {
    cx.executor().advance_clock(Duration::from_millis(ms));
    let frames = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    frames
}

/// A popover is there for the keys in the frame it is first drawn in, while
/// it is still on its way: nothing a person does waits for the motion. Then
/// it stands in its place, and the window asks for no frame more.
#[gpui::test]
fn a_float_takes_a_key_on_its_first_frame_and_then_the_window_rests(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_groups(&yard, cx);
    open_edit(cx);
    let first = bounds_of(cx, PANEL);
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, PANEL), "Esc waited for the panel to stand");
    assert!(view.read_with(cx, |v, _| v.agents_editing.is_none()));

    // Opened again it enters again, from the same place.
    open_edit(cx);
    assert_eq!(bounds_of(cx, PANEL), first);
    assert!(frame_after(cx, FAST_MS + 1) > 0, "it did not move");
    let stands = bounds_of(cx, PANEL);
    assert_eq!(stands.size, first.size);
    assert!(
        first.top() - stands.top() == px(4.) && first.left() == stands.left(),
        "from {first:?} to {stands:?}"
    );
    // At rest there is nothing to draw.
    frame_after(cx, 16);
    assert_eq!(frame_after(cx, 16), 0, "the window draws on at rest");
    assert_eq!(bounds_of(cx, PANEL), stands);
}

/// Where the system asks for less motion a float stands in its place in the
/// frame it is first drawn in, and asks for no other.
#[gpui::test]
fn with_less_motion_a_float_stands_in_its_place_at_once(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_view, cx) = on_groups(&yard, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    open_edit(cx);
    let first = bounds_of(cx, PANEL);
    frame_after(cx, 16);
    assert_eq!(frame_after(cx, STANDARD_MS), 0);
    assert_eq!(bounds_of(cx, PANEL), first);
}

/// A drawer comes in from the window's edge, and the conversation beside it
/// has its last width from the first frame: nothing of it is laid out twice.
#[gpui::test]
fn a_drawer_slides_in_and_moves_nothing_beside_it(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (_view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.simulate_resize(gpui::size(px(1280.), px(860.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let line = bounds_of(cx, "composer");
    click_on(cx, "talk context yardmaster");
    let (first, beside) = (bounds_of(cx, "context drawer"), bounds_of(cx, "composer"));
    assert!(beside.size.width < line.size.width);
    assert!(frame_after(cx, STANDARD_MS + 1) > 0);
    let stands = bounds_of(cx, "context drawer");
    assert_eq!(first.left() - stands.left(), px(24.));
    assert_eq!(stands.right(), px(1280.));
    assert_eq!(bounds_of(cx, "composer"), beside);

    // Over the pane, where the window has no room beside it, it comes the
    // same way.
    click_on(cx, "talk context yardmaster");
    cx.simulate_resize(gpui::size(px(960.), px(640.)));
    click_on(cx, "talk context yardmaster");
    let first = bounds_of(cx, "context drawer");
    frame_after(cx, STANDARD_MS + 1);
    let stands = bounds_of(cx, "context drawer");
    assert_eq!(first.left() - stands.left(), px(24.));
    assert_eq!((stands.right(), stands.top()), (px(960.), first.top()));
}

/// The system is asked for its word on motion each time the window comes to
/// the front, since a person changes it in another window.
#[gpui::test]
fn the_word_on_motion_is_asked_again_as_the_window_comes_to_the_front(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    let less = Rc::new(Cell::new(false));
    view.update(cx, |v, _| {
        let less = less.clone();
        v.means.motion = Rc::new(move |cx| cx.set_reduce_motion(less.get()));
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert!(!cx.update(|_, cx| cx.reduce_motion()));
    less.set(true);
    cx.deactivate_window();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert!(cx.update(|_, cx| cx.reduce_motion()));
}

/// A panel in a window too low for it ends inside it, 16 from its edges at
/// the least: its lines scroll, and what saves and what cancels stay in
/// view.
#[gpui::test]
fn a_panel_too_high_for_the_window_scrolls_and_keeps_its_buttons(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (_view, cx) = on_groups(&yard, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    open_edit(cx);
    let whole = bounds_of(cx, PANEL).size.height;
    let high = f32::from(whole) - 40.;
    cx.simulate_resize(gpui::size(px(1280.), px(high)));
    wait(cx, "the panel within the window", |cx| {
        frame_after(cx, 16);
        bounds_now(cx, PANEL).size.height <= px(high - 32.)
    });
    let panel = bounds_of(cx, PANEL);
    for control in ["agents edit save", "agents edit cancel"] {
        let at = bounds_of(cx, control);
        assert!(
            at.top() > panel.top() && at.bottom() < panel.bottom(),
            "{control} at {at:?} in {panel:?}"
        );
    }
    assert!(panel.top() >= px(0.) && panel.bottom() <= px(high));
}

/// A question can hold more than one string: what stands under it is
/// between it and the buttons, in the width it was given.
struct Asked {
    footplate: Entity<Footplate>,
}

impl Render for Asked {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = crate::theme::Palette::now(window, cx);
        let asked = self.footplate.update(cx, |v, cx| {
            let hang = v.panel_spots.hang("nothing", CONFIRM_TALL);
            let ask = Question::new("asked".into(), "Stop the yard?".into(), hang)
                .wide(340.)
                .body(
                    div()
                        .debug_selector(|| "asked body".to_string())
                        .child("builders works on bead-a"),
                );
            let buttons = div().child(ui::button_bezel("asked close", "Close"));
            question_box(ask, buttons, palette, cx, |_, _| ())
        });
        div().size_full().flex().items_start().child(asked)
    }
}

#[gpui::test]
fn a_question_has_a_body_between_its_words_and_its_buttons(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    // The place of a control is known once one has been drawn.
    click_on(cx, "agents tile");
    let (_, cx) = cx.add_window_view(|_, _| Asked { footplate: view });
    cx.run_until_parked();
    let (asked, body, close) = (
        bounds_of(cx, "asked"),
        bounds_of(cx, "asked body"),
        bounds_of(cx, "asked close"),
    );
    assert_eq!(asked.size.width, px(340.));
    assert!(body.top() > asked.top() + px(16.), "{body:?} in {asked:?}");
    assert!(close.top() >= body.bottom() && close.bottom() < asked.bottom());
}

/// A panel's foot holds as many words as the yard sent: past what the
/// window has room for they scroll, all of them there, and what saves and
/// what cancels stay in view.
#[gpui::test]
fn a_long_refusal_scrolls_and_leaves_the_buttons_in_view(cx: &mut TestAppContext) {
    let yard = Yard::start();
    let (view, cx) = on_groups(&yard, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.simulate_resize(gpui::size(px(1280.), px(418.)));
    open_edit(cx);
    let words = "the harness said no and said why ".repeat(80);
    view.update(cx, |v, cx| {
        v.agents_editing.as_mut().unwrap().said = Some((words, true));
        cx.notify();
    });
    cx.run_until_parked();
    frame_after(cx, 16);
    let (panel, said) = (bounds_of(cx, PANEL), bounds_of(cx, "agents edit said"));
    assert!(said.size.height > panel.size.height, "the words fit");
    assert!(panel.top() >= px(0.) && panel.bottom() <= px(418.));
    for control in ["agents edit save", "agents edit cancel"] {
        let at = bounds_of(cx, control);
        assert!(at.bottom() < panel.bottom(), "{control} {at:?} {panel:?}");
    }
    // The settings keep a part of the panel, and the words begin in it.
    assert!(said.top() > bounds_of(cx, "agents edit model").bottom());
    assert!(said.top() < panel.bottom());
}

/// A screen comes down over the ground that darkens under it: the ground
/// covers the window from the first frame, and Esc shuts it in that frame.
#[gpui::test]
fn a_screen_drops_in_over_a_ground_that_stands(cx: &mut TestAppContext) {
    let yard = Yard::start();
    a_yard_of_jo(&yard);
    yard.answer(
        "SessionScreen",
        &json!({"result": {"screen": "yardmaster\n> "}}).to_string(),
    );
    let (view, cx) = opened(&yard, &["Shall I land it?"], cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let window = cx.update(|window, _| window.viewport_size());
    click_on(cx, "talk screen yardmaster");
    let first = bounds_of(cx, "screen card yardmaster");
    assert_eq!(bounds_of(cx, "screen overlay").size, window);
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "screen overlay"), "Esc waited for the card");

    click_on(cx, "talk screen yardmaster");
    wait(cx, "the screen", |cx| screen_of(&view, cx) == "2 lines");
    let before = bounds_of(cx, "screen card yardmaster");
    assert_eq!(before.left(), first.left());
    assert!(frame_after(cx, STANDARD_MS + 1) > 0);
    let stands = bounds_of(cx, "screen card yardmaster");
    assert_eq!(stands.top() - before.top(), px(8.));
    assert_eq!(bounds_of(cx, "screen overlay").size, window);
}
