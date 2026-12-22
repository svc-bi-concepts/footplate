//! The reading pane's primitives: its column, its day breaks and
//! rows, and the panel's heads, tracks and cards.

use gpui::{AnyElement, Div, div, prelude::*, px, rems};

use super::READING_WIDTH;
use super::metrics::RADIUS_CARD;
use super::ui::{MarkShape, empty_state, status_mark, track_glyph_at};
use crate::model;
use crate::theme::{LINE_META, Palette, TYPE_META};

/// A row of the reading column: full width, its content centred in
/// the reading width.
///
/// The width stands on two divs, not one: a div that is `w_full` with
/// a `max_w` keeps the height its text has at full width once the max
/// clamps it, so the row below starts inside the text above wherever
/// the text wraps. With the max on the inner div alone the row stands
/// as tall as its text wraps.
pub(crate) fn reading_column(row: AnyElement) -> Div {
    div()
        .w_full()
        .child(div().max_w(rems(READING_WIDTH / 16.)).mx_auto().child(row))
}

/// The day's name, small and quiet, in the middle of the reading column.
pub(crate) fn day_break(day: String, palette: Palette) -> AnyElement {
    reading_column(
        div()
            .debug_selector({
                let day = day.clone();
                move || format!("day {day}")
            })
            .pt_4()
            .pb_1()
            .flex()
            .justify_center()
            .text_size(rems(TYPE_META))
            .line_height(rems(TYPE_META * LINE_META))
            .text_color(palette.faint)
            .child(day)
            .into_any_element(),
    )
    // What the rows' gap carried under a row with no body.
    .mb_1()
    .into_any_element()
}

/// A conversation row in the reading column. Group heads stand farther
/// from the mail before them; bodies in one group stand close together.
pub(crate) fn reading_row(row: AnyElement, apart: bool) -> AnyElement {
    let row = reading_column(row);
    if apart {
        row.mt_2().into_any_element()
    } else {
        row.into_any_element()
    }
}

/// What the board's banner says waits on the person reading, on a yard
/// from before `Waiting`: `1 waiting for you`. One that
/// serves the call counts the open asks with the beads to move after
/// them instead.
pub(crate) fn waits_head(waiting: usize) -> String {
    format!("{waiting} waiting for you")
}

/// A stage name in the panel: GPUI can break an overlong hyphenated
/// name between its letters, so give it an invisible break after each
/// hyphen. The hyphenated words then stay whole when the cell wraps.
pub(crate) fn panel_stage_name(stage: &str, human: bool) -> String {
    let name = stage.replace('-', "-\u{200b}");
    match human {
        true => format!("{name} · people"),
        false => name,
    }
}

/// What the Lines pane says of a yard from before the Lines view, in
/// place of the arrivals or the flows it would draw: plain words in the
/// faint colour, never a notice.
pub(crate) fn lines_too_old(palette: Palette) -> Div {
    empty_state(
        "lines too old",
        track_glyph_at(40., palette.faint).into_any_element(),
        "Lines Needs a Newer yardr",
        model::LINES_TOO_OLD,
        None,
        palette,
    )
}

/// What went wrong with a read, in one sentence behind the fault's mark,
/// and under it what the yard said of it, as sent. `selector` names it.
pub(crate) fn fault_line(selector: String, words: &str, said: &str, palette: Palette) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .flex_none()
        .flex()
        .items_start()
        .gap_2()
        .text_size(rems(TYPE_META))
        .child(
            div()
                .h(crate::select::line_of(TYPE_META))
                .flex()
                .items_center()
                .child(status_mark(MarkShape::Triangle, palette.warn, palette)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_color(palette.warn)
                        .child(super::words::begun(words)),
                )
                .child(div().text_color(palette.faint).child(said.to_string())),
        )
}

/// A track's card: a surface of its own under its head and its
/// stations, on the raised ground in a hairline, as wide as the pane, so the tracks stand as
/// bands one under another. The card never shrinks: squeezed below its
/// content it would spill its chips over the next row, so the panel
/// scrolls instead.
pub(crate) fn panel_card(palette: Palette) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .flex_none()
        .px_4()
        .py_3()
        .rounded(px(RADIUS_CARD))
        .border_1()
        .border_color(palette.line)
        .bg(palette.raised)
}

/// The buffer stop that closes a terminal stage's track: a short
/// vertical bar where the yard serves the stage terminal, on the
/// panel's cells and in the line view's terminal column.
pub(crate) fn buffer_stop(selector: String, palette: Palette) -> Div {
    div()
        .debug_selector(move || selector.clone())
        .w(px(3.))
        .h(px(14.))
        .flex_none()
        .bg(palette.faint)
}

/// The colour of a stage column's rule: red for fault, and the quiet
/// border colour otherwise. What waits for the reader is the lamp's to say.
pub(crate) fn column_rule_color(lamp: &str, palette: Palette) -> gpui::Rgba {
    match lamp {
        "fault" => palette.warn,
        _ => palette.line,
    }
}

/// The rule under a stage column's head: the track, 1 pixel in the
/// border colour, red where a fault burns,
/// dashed where people handle the stage.
pub(crate) fn column_rule(lamp: &str, human: bool, palette: Palette) -> Div {
    let color = column_rule_color(lamp, palette);
    match human {
        false => div().h_px().flex_none().bg(color),
        true => {
            let mut dashes = div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .flex_none();
            for _ in 0..16 {
                dashes = dashes.child(div().h_px().w(px(6.)).flex_none().bg(color));
            }
            dashes
        }
    }
}
