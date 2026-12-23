//! The window's measures: its fixed sizes, and the small functions that
//! fit a pane or a drawer beside them. In pixels where the frame stands
//! fixed, in rems where the words in it set the size.

use gpui::{Div, Pixels, div, prelude::*, px, rems};

use super::providers;
use crate::titlebar;

/// How high an image of a mail stands in the conversation, whatever its own
/// size: the room is there before the image is, so nothing moves under the
/// reader when it comes.
pub(crate) const IMAGE_HEIGHT: f32 = 240.;

/// The margin an image open over the window leaves out, each side, in
/// rems: what its fit is short of the window by.
pub(crate) const IMAGE_MARGIN: f32 = 2.;

/// The side of an attachment of the draft, above the line, in rems: its
/// name stands in it where it is no image, so it goes with the text size.
pub(crate) const ATTACHMENT: f32 = 3.5;

/// A question line's minimum width in pixels: enough for the asker's
/// source label at the root text size; its words move below the label if
/// both do not fit.
pub(crate) const ASK_QUESTION_MIN: f32 = 200.;

/// The list's width in pixels at the usual text size: 288, narrower than
/// direction 1's 352 (mckean's pick, footplate-ybr5: the rows hold one
/// name and one line under it, which 288 holds), which at the window's
/// usual 960 wide leaves the pane 608 (960 − 64 rail − 288). Drawn through
/// rems as the other text-bearing widths are, and capped in
/// [`Footplate::column`] so the pane keeps its 290: at the floor the list
/// narrows to 270 for that, and stands at its full 288 from 642 wide up.
/// [`drawer_fits`] counts with the same rule.
pub(crate) const LIST: f32 = 288.;

/// The list's cap, in pixels, which keeps the reading pane at 290 pixels
/// at the usual text size and grows with the text.
pub(crate) fn list_cap(window: Pixels, rem: f32) -> f32 {
    (f32::from(window) - RAIL - 290. * rem / 16.).max(160.)
}

/// The Agents view's list column in pixels at the usual text size: the
/// design's (yardr-design-8c80, direction 2) 220, which holds its three
/// entries and the stages under Routing and leaves the pane the room its
/// bands' one line wants; every other list, Decide's too, is [`LIST`].
/// Capped as the list is ([`list_cap`]).
pub(crate) const AGENTS_LIST: f32 = 220.;

/// The reading pane's width: what the rail leaves it, less the list at its
/// capped width where the list stands (`list`, [`list_shown`]).
pub(crate) fn pane_width(window: Pixels, rem: f32, list: bool) -> f32 {
    match list {
        true => pane_width_at(LIST, window, rem),
        false => f32::from(window) - RAIL,
    }
}

/// Whether the list column stands beside the pane: always, unless the person
/// hid it (`hidden`, the setting). It is shown all the same in the settings,
/// the Yard view and the Pages (`place`), whose columns are how one goes about
/// them, and where nothing is open (`nothing_open`), since the pane alone
/// would show nothing and offer nothing. The away screen and the first run
/// have no list column and do not ask.
pub(crate) fn list_shown(hidden: bool, place: bool, nothing_open: bool) -> bool {
    !hidden || place || nothing_open
}

/// The pane's width beside a list column `list` pixels wide at the usual
/// text size ([`LIST`], or [`AGENTS_LIST`] for the Agents view), capped as
/// the list is.
pub(crate) fn pane_width_at(list: f32, window: Pixels, rem: f32) -> f32 {
    let list = (list * rem / 16.).min(list_cap(window, rem));
    f32::from(window) - RAIL - list
}

/// Whether the head of Yard Notices, in a pane `pane` pixels wide, has room
/// for how many are unread between its title and "Mark All Read": less would
/// leave a cut word.
pub(crate) fn notices_head_counts(pane: f32, rem: f32) -> bool {
    pane >= 21. * rem
}

/// The least pane the Providers entry's rows stand on one line in, in
/// rems: the pane's sides (24 pixels each), a row's own, its cells (mark,
/// name, windows and harness) and the right end. In a narrower pane each
/// row stacks. At 1280 the pane is 996, and holds them.
pub(crate) const LEDGER_LEAST: f32 =
    3. + providers::ROW_EDGES + providers::BAND_CELLS + providers::END_LEAST;

/// Whether a pane `pane` pixels wide, at a rem of `rem` pixels, holds the
/// providers' rows on one line ([`LEDGER_LEAST`]).
pub(crate) fn ledger_fits(pane: f32, rem: f32) -> bool {
    pane >= LEDGER_LEAST * rem
}

/// A list row's lamp, in pixels: the dot before a row's title that says
/// whose turn it is, as the crew's rows have it, and the gap after it,
/// which the lines under the title are indented by so they stand under
/// its first letter.
pub(crate) const ROW_LAMP: f32 = 8.;
pub(crate) const ROW_LAMP_GAP: f32 = 8.;

/// The room between a list column's edge and its rows' ground, in pixels.
pub(crate) const LIST_INSET: f32 = 8.;

/// Left indent of a sub-row nested under a `row_shell` entry in a list
/// column, in pixels: Routing's stages under "Routing" and Decide's depots
/// under "Waiting".
pub(crate) const SUB_ROW_INDENT: f32 = 28.;

/// Vertical offset of a [`ROW_LAMP`] beside a top-aligned [`TYPE_LABEL`]
/// line, in pixels, so the dot sits centred against the first line of text.
pub(crate) const LAMP_LINE_OFFSET: f32 = 5.;

/// A dealt with row's outcome mark in pixels: Lucide's glyph, at a size
/// that sits in the lamp's room with a gap before the title.
pub(crate) const ROW_MARK: f32 = 12.;

/// An outcome's mark beside a line of body text, in pixels: an answered
/// card's in a conversation, and the done toast's.
pub(crate) const LINE_MARK: f32 = 16.;

pub(crate) const RADIUS_CONTROL: f32 = 6.;
pub(crate) const RADIUS_CARD: f32 = 10.;

/// The radius of what is larger than a card and stands by itself: a sheet, a
/// dialog, the person's own message, the composer. A corner inside another
/// is rounder by no more than the gap between them: its radius is the outer
/// one less that gap.
pub(crate) const RADIUS_FLOAT: f32 = 12.;

/// The rail's width in pixels, fixed: room for a label under each
/// icon, as the review has it.
pub(crate) const RAIL: f32 = 64.;

/// The window's narrowest width in pixels, which main.rs sets as its
/// minimum: the 560 the list (capped at 48 hundredths of the window
/// there) and the pane beside it have between them, and the rail beside
/// those, so that no pane gives up room for the rail. The tests of the
/// narrowest window read this number too.
pub(crate) const WINDOW_MIN: f32 = 560. + RAIL;

/// The window's shortest height in pixels, which main.rs sets as its
/// minimum beside [`WINDOW_MIN`]: the top line and seven of the rail's tiles
/// ([`RAIL_TILE_H`]) with the rail's own ends, so that no tile is out of
/// reach in a window with no Lines view. More tiles than that scroll.
pub(crate) const WINDOW_MIN_H: f32 = 418.;
const _: () = assert!(PANE_HEAD + 7. * RAIL_TILE_H + RAIL_PAD_TOP + RAIL_PAD_FOOT <= WINDOW_MIN_H);

/// The size a first launch opens the window at, in pixels, where the
/// display has the room for it (place.rs). A display with less gives the
/// window what it shows, less [`OPEN_MARGIN`] at each edge, and never less
/// than the floor above. Nothing else reads these two numbers.
pub(crate) const OPEN_W: f32 = 1280.;
pub(crate) const OPEN_H: f32 = 800.;

/// What a first launch leaves free between the window and each edge of
/// what a display shows, in pixels, where the window would else reach it:
/// the window still reads as one, with the desktop around it.
pub(crate) const OPEN_MARGIN: f32 = 24.;

/// A rail tile's least height in pixels, a glyph with its label under it, as
/// wide as the rail; a larger text makes it taller. Its fill stands in from
/// it by [`RAIL_FILL_X`] at each side and [`RAIL_FILL_Y`] above and below, so
/// that two filled tiles, the open one and the one under the pointer, do not
/// touch.
pub(crate) const RAIL_TILE_H: f32 = 52.;
pub(crate) const RAIL_FILL_X: f32 = 6.;
pub(crate) const RAIL_FILL_Y: f32 = 2.;

/// The room over the rail's first tile, under the top line, and under its
/// last, in pixels.
pub(crate) const RAIL_PAD_TOP: f32 = 4.;
pub(crate) const RAIL_PAD_FOOT: f32 = 6.;

/// Over and under the providers' dials in their fill at the rail's foot, and
/// between one and the next, in pixels: a dial with the count of the rest
/// under it is as high as a tile ([`RAIL_TILE_H`]).
pub(crate) const RAIL_DIALS_PAD: f32 = 4.;
pub(crate) const RAIL_DIALS_GAP: f32 = 5.;

/// A rail tile's glyph, in pixels.
pub(crate) const RAIL_GLYPH: f32 = 20.;

/// A rail label's size and the line it stands on, in pixels at the usual text
/// size, and the size it grows to at the most ([`rail_label`]).
pub(crate) const RAIL_LABEL: f32 = 11.;
pub(crate) const RAIL_LABEL_LINE: f32 = 14.;
pub(crate) const RAIL_LABEL_MAX: f32 = 13.;

/// A rail label's size at `rem`: it goes with the text as long as the rail,
/// which stays as wide as it is, holds the longest of its words.
pub(crate) fn rail_label(rem: f32) -> f32 {
    (RAIL_LABEL / 16. * rem).min(RAIL_LABEL_MAX)
}

/// The dot a rail tile carries at its glyph's top right where something in it
/// waits, in pixels.
pub(crate) const RAIL_DOT: f32 = 6.;

/// How far in from the list column's leading edge the first item of its head
/// stands, in pixels, on every system: the yard's mark, over the words of the
/// rows under it. On a Mac it is what clears the traffic lights, which run 5
/// pixels past the rail ([`titlebar::CLEAR`]). In pixels as the lights are,
/// whatever the text.
pub(crate) const HEAD_INSET: f32 = titlebar::CLEAR - RAIL;
/// What a row of a list keeps inside its fill, so that its words start where
/// the heads over it do, at every text size.
pub(crate) const ROW_SIDE: f32 = HEAD_INSET - LIST_INSET;

/// The room at the trailing side of the list column's head and of the row
/// under it, in pixels.
pub(crate) const HEAD_TRAIL: f32 = 12.;

/// A track's station at its narrowest, in pixels at the usual text
/// size, drawn through [`grown`]: the board's 82, room for the node
/// with the track through it and one bead chip. Stations share the
/// card's width past that, and the track scrolls sideways past the
/// pane's edge.
pub(crate) const TRACK_STATION: f32 = 82.;

/// A stage's mark on the Overview's track, in pixels: the board's 14, with
/// the track's line through its middle.
pub(crate) const TRACK_MARK: f32 = 14.;

/// A quiet flow's name in its one line, in pixels at the usual text
/// size, drawn through [`grown`]: the board's 150, past which the name
/// ends in an ellipsis and the path takes the rest of the row.
pub(crate) const QUIET_NAME: f32 = 150.;

/// A flow list row's short id in pixels at the usual text size, drawn
/// through [`grown`]: the board's 44, a four-letter headcode in mono
/// with room past it, so the titles start at one place.
pub(crate) const FLOW_ID: f32 = 44.;

/// Whether a track head has room for its source or type chip beside its flow
/// name: the chip yields when the room it leaves the name is narrower than
/// both the name itself and four readable chars with an ellipsis, since the
/// name identifies where the chip classifies. A short name that fits whole
/// keeps its chip.
pub(crate) fn panel_head_chip_fits(
    pane: f32,
    rem: f32,
    name_len: usize,
    chip_len: usize,
    status_len: usize,
    backlog_len: usize,
) -> bool {
    if chip_len == 0 {
        return false;
    }
    let scale = rem / 16.;
    // The panel's padding either side, the card's padding and border, and
    // the row's three gaps with the chip standing.
    let fixed = 2. * rem + 1.5 * rem + 2. + 3. * 0.5 * rem;
    // The chip's border and padding with its words, which stand in mono
    // where the window has one: Menlo and DejaVu Sans Mono advance a hair
    // past 7 pixels a char at the code size, and 7.5 covers them.
    let chip = 2. + 0.5 * rem + chip_len as f32 * 7.5 * scale;
    let meta = (status_len + backlog_len) as f32 * 7. * scale;
    let room = (pane - fixed - chip - meta).max(0.);
    let name_advance = 8.5 * scale;
    // Four readable chars plus an ellipsis (5 advances), or the whole name
    // when it is shorter than that.
    let floor = (5. * name_advance).min(name_len as f32 * name_advance);
    room >= floor
}

/// Whether the flow strip's stations run past the pane's edge: their knots
/// and ties with their labels' chars, against the strip's inner width. The
/// labels' advance runs under typical text, with a margin past the edge, so
/// the overflow mark stands only where the track plainly runs on: a strip
/// past the edge by a few pixels shows no mark, and a fitting one never
/// grows one.
pub(crate) fn flow_strip_overflows(pane: f32, rem: f32, labels: &[usize]) -> bool {
    if labels.is_empty() {
        return false;
    }
    let scale = rem / 16.;
    let stations: f32 = labels
        .iter()
        .map(|chars| 10. + 0.375 * rem + *chars as f32 * 6. * scale)
        .sum();
    let ties = (labels.len() - 1) as f32 * (20. + 0.75 * rem);
    stations + ties > pane - 2. * rem + 16. * scale
}

/// Whether the segments of a head's second row, by their labels' characters,
/// run past a pane `pane` pixels wide: the words of each at a typical
/// advance, the kit's room at its sides and the bar's own. As
/// [`flow_strip_overflows`], so that the mark stands only where they plainly
/// run on.
pub(crate) fn segments_overflow(pane: f32, rem: f32, labels: &[usize]) -> bool {
    /// A character of a label at the usual text size, and what a segment
    /// has at its two sides.
    const ADVANCE: f32 = 6.4;
    const SIDES: f32 = 22.;
    let words: f32 = (labels.iter())
        .map(|chars| *chars as f32 * ADVANCE * rem / 16. + SIDES)
        .sum();
    words > pane - 2. * PANE_SIDE
}

/// Whether the `stages` of one of the Overview's tracks run past its card in
/// a pane `pane` pixels wide: each keeps [`TRACK_STATION`], and past that the
/// track scrolls.
pub(crate) fn track_overflows(pane: f32, rem: f32, stages: usize) -> bool {
    // The pane's sides, the card's padding and its border.
    let inner = pane - 2. * PANE_SIDE - 2. * rem - 2.;
    stages as f32 * TRACK_STATION * rem / 16. > inner
}

/// Whether a track's head says its backlog beside who the flow waits for:
/// only where the flow's name keeps its room then, by the sum its chip goes
/// by. The flow's own page and its row say the backlog too.
pub(crate) fn panel_head_backlog_fits(
    pane: f32,
    rem: f32,
    name_len: usize,
    status_len: usize,
    backlog_len: usize,
) -> bool {
    panel_head_chip_fits(pane, rem, name_len, backlog_len, status_len, 0)
}

/// Build's measures are the kit's drawing of the line (`Build.jsx` and
/// `window.css` of yardr-design), in pixels: a stage's disc, a fold stop,
/// the step between two of them and the strokes are drawn at the size they
/// are drawn, and the words under them are cut to the step instead.
///
/// A stage's disc: 44 across.
pub(crate) const BUILD_DISC: f32 = 44.;

/// A fold stop's width: 56 across and as high as a disc.
pub(crate) const BUILD_FOLD: f32 = 56.;

/// The "+" between two stops and after the last: 28 across, with a halo of
/// the pane's own ground 6 round it, which cuts the track under it.
pub(crate) const BUILD_PLUS: f32 = 28.;
pub(crate) const BUILD_PLUS_HALO: f32 = 6.;

/// The widest step between two stops' centres, which a short line leaves
/// at: 148.4, the step of five stages at the drawing's pane.
pub(crate) const BUILD_STEP_MOST: f32 = 148.4;

/// The drawing's least step, which its twelve-stage line is set at: below
/// it the names under the discs would meet. A line that does not fit at it
/// folds.
pub(crate) const BUILD_STEP_LEAST: f32 = 96.;

/// The step at the floor, where the pane is the window's narrowest and the
/// line is one row of fixed steps that scrolls.
pub(crate) const BUILD_STEP_FLOOR: f32 = 100.;

/// What each level a curve under the track is stacked at takes in height:
/// its corner, the words under it and a gap.
pub(crate) const BUILD_LEVEL: f32 = 40.;

/// The yardmaster's column beside a flow in Build, in pixels at the usual
/// text size, drawn through [`grown`]: the drawing's 300, the list's place
/// while Build is open.
pub(crate) const BUILD_COLUMN: f32 = 300.;

/// A flow's pane in Build at its narrowest, in pixels at the usual text
/// size: what the window's minimum leaves it, 560, with neither the list
/// nor the column beside it. The drawing's floor is this pane.
pub(crate) const BUILD_PANE: f32 = WINDOW_MIN - RAIL;

/// How wide the yardmaster's column stands in Build, in pixels, at a rem of
/// `rem` pixels: [`grown`]'s width.
pub(crate) fn build_column(rem: f32) -> f32 {
    BUILD_COLUMN.max(BUILD_COLUMN / 16. * rem)
}

/// Whether the window `window` pixels wide holds the yardmaster's column
/// beside a flow in Build: the pane keeps more than its floor. Where it does
/// not the column is not drawn, and nothing takes the list's place, since
/// the line needs the width: at the window's 624 the pane has all 560, and
/// the rail's Crew opens the same conversation. `rem` is the window's rem in
/// pixels.
pub(crate) fn build_column_fits(window: Pixels, rem: f32) -> bool {
    f32::from(window) - RAIL - build_column(rem) > BUILD_PANE * rem / 16.
}

/// The width of a flow's pane in Build in a window `window` pixels wide:
/// what the rail leaves, less the column where one stands. The list is not
/// beside it while Build is open.
pub(crate) fn build_pane(window: Pixels, rem: f32, column: bool) -> f32 {
    let column = if column { build_column(rem) } else { 0. };
    f32::from(window) - RAIL - column
}

/// Whether the pane is at its floor, which the window's minimum width
/// leaves it at, 560 at the usual text size ([`BUILD_PANE`]): Build draws
/// one row at a fixed step and leaves the other flows out. The column
/// beside the pane is drawn only where it keeps the pane past this
/// ([`build_column_fits`]).
pub(crate) fn build_floor(pane: f32, rem: f32) -> bool {
    pane <= BUILD_PANE * rem / 16.
}

/// Where the first stop's centre stands from the pane's left, and how far
/// the track runs past the last: the drawing's 84 and 32, and at the floor
/// its 56 and a smaller one, since the floor's track scrolls.
fn build_margins(pane: f32, rem: f32) -> (f32, f32) {
    match build_floor(pane, rem) {
        true => (56., 16.),
        false => (84., 32.),
    }
}

/// How the track stands in a pane: where the first stop's centre is, the
/// step between centres, and how wide the whole is, which is the pane's
/// where the stops fit and wider where the track scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BuildTrack {
    pub(crate) left: f32,
    pub(crate) step: f32,
    pub(crate) width: f32,
}

/// How far past the last stop's words a track that scrolls runs: a hairline
/// of room, where the margin the pane is asked for to fit them is more.
const BUILD_TAIL: f32 = 8.;

/// The track of `stops` stops in a pane of `pane` pixels: the step is the
/// pane less its margins over the stops less a half, since the line runs on
/// half a step past the last stop, held between the least step and the most
/// and fixed at the floor's. The track is as wide as the pane, or wider
/// where the last stop's words would be cut by it: a line that stands in the
/// pane with less than its margin to spare does not scroll.
pub(crate) fn build_track(pane: f32, rem: f32, stops: usize) -> BuildTrack {
    let (left, edge) = build_margins(pane, rem);
    let count = stops.max(1) as f32 - 0.5;
    let step = match build_floor(pane, rem) {
        true => BUILD_STEP_FLOOR,
        false => ((pane - left - edge) / count).clamp(BUILD_STEP_LEAST, BUILD_STEP_MOST),
    };
    BuildTrack {
        left,
        step,
        width: pane.max(left + count * step + BUILD_TAIL),
    }
}

/// How many stops the pane holds at the least step: a line with more
/// stages than this folds its runs, and a line with no more stands whole.
pub(crate) fn build_room(pane: f32, rem: f32) -> usize {
    let (left, edge) = build_margins(pane, rem);
    let least = match build_floor(pane, rem) {
        true => BUILD_STEP_FLOOR,
        false => BUILD_STEP_LEAST,
    };
    (((pane - left - edge) / least + 0.5).floor().max(1.)) as usize
}

/// The levels the curves under the track stand at, so that none runs over
/// another. `rooms` is each curve's room from left to right, its span or
/// its words, whichever is wider; the shortest is placed first, each at the
/// lowest level where it meets no curve already there. Level 0 is the
/// nearest the track.
pub(crate) fn build_levels(rooms: &[(f32, f32)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rooms.len()).collect();
    order.sort_by(|a, b| {
        let width = |at: &usize| rooms[*at].1 - rooms[*at].0;
        width(a).total_cmp(&width(b)).then(a.cmp(b))
    });
    let mut levels = vec![0; rooms.len()];
    let mut placed: Vec<(usize, (f32, f32))> = Vec::new();
    for at in order {
        let (left, right) = rooms[at];
        let mut level = 0;
        while placed
            .iter()
            .any(|(at, (a, b))| *at == level && left < *b && *a < right)
        {
            level += 1;
        }
        placed.push((level, (left, right)));
        levels[at] = level;
    }
    levels
}

/// The stage's panel and the sheet its stage file is edited in are the
/// kit's drawing too (`StageEditor.jsx` and `window.css`), in pixels. Both
/// stand in from the pane's sides by 40 where the pane has the room, and by
/// the pane's own 16 where it does not.
pub(crate) const BUILD_MARGIN: f32 = 40.;

/// The sheet's width at the most, and its height: the drawing's 756 by 584,
/// which a pane that is smaller than them gives up.
pub(crate) const BUILD_SHEET_WIDE: f32 = 756.;
pub(crate) const BUILD_SHEET_HIGH: f32 = 584.;

/// A type tile of the panel: 96 by 64, three in a row 8 apart, as narrow as
/// 64 where the pane is the floor's and has not the room for 96.
pub(crate) const BUILD_TILE_WIDE: f32 = 96.;
pub(crate) const BUILD_TILE_LEAST: f32 = 64.;
pub(crate) const BUILD_TILE_HIGH: f32 = 64.;

/// How many lines of a text the panel reads in place before it folds the
/// rest behind Show All. The drawer folds at 30.
pub(crate) const BUILD_FOLD_LINES: usize = 8;

/// The notch under which the panel points at its stage: 16 across at its
/// base and 8 high.
pub(crate) const BUILD_NOTCH_WIDE: f32 = 16.;
pub(crate) const BUILD_NOTCH_HIGH: f32 = 8.;

/// The least a text of the panel is across, what stands between two of
/// them, and how wide a person's members stand: two texts side by side, or
/// the members and a text, where the panel has the room for both, else one
/// under the other.
pub(crate) const BUILD_COLUMN_LEAST: f32 = 240.;
pub(crate) const BUILD_COLUMN_GAP: f32 = 24.;
pub(crate) const BUILD_MEMBERS_WIDE: f32 = 200.;

/// The panel's head at the usual text size: the stage's name 160 across, the
/// three tiles in a row of 304 and who works the stage, which has 120 at the
/// least. The name and the tiles grow with the text ([`build_grow`]).
pub(crate) const BUILD_NAME_WIDE: f32 = 160.;
pub(crate) const BUILD_WHO_LEAST: f32 = 120.;

/// How much wider the name and the tiles of the panel's head stand at a rem
/// of `rem` pixels than at the usual text size, and never narrower:
/// [`grown`]'s rule, for widths that the head adds up.
pub(crate) fn build_grow(rem: f32) -> f32 {
    (rem / 16.).max(1.)
}

/// Whether a stage's name of `chars` characters may be cut in the panel's
/// Name column, by a typical advance of a title's letter: the whole of it is
/// under the pointer then.
pub(crate) fn build_name_cut(chars: usize) -> bool {
    const ADVANCE: f32 = 8.5;
    chars as f32 * ADVANCE > BUILD_NAME_WIDE
}

/// How wide the three tiles stand in a row, 8 apart, at a rem of `rem`
/// pixels.
pub(crate) fn build_tiles_wide(rem: f32) -> f32 {
    3. * BUILD_TILE_WIDE * build_grow(rem) + 2. * 8.
}

/// How far in from the pane's sides the panel and the sheet stand: 40 where
/// the pane is 600 wide or more, else the pane's 16.
pub(crate) fn build_margin(pane: f32) -> f32 {
    match pane >= 600. {
        true => BUILD_MARGIN,
        false => 16.,
    }
}

/// How wide the sheet is: the pane less its margins, at most the drawing's
/// 756.
pub(crate) fn build_sheet_wide(pane: f32) -> f32 {
    (pane - 2. * build_margin(pane)).clamp(0., BUILD_SHEET_WIDE)
}

/// What the panel's texts stand in from its edge, at every text size: the
/// widths below are counted from it.
pub(crate) const BUILD_PANEL_PAD: f32 = 16.;

/// How wide the panel's texts stand across: the pane less the panel's
/// margins, its edge and its padding, or less its padding alone for the page
/// of the floor.
pub(crate) fn build_panel_inner(pane: f32, page: bool) -> f32 {
    match page {
        true => pane - 2. * BUILD_PANEL_PAD,
        false => pane - 2. * build_margin(pane) - 2. * BUILD_PANEL_PAD - 2.,
    }
}

/// How the panel's two columns stand in `inner` across: side by side, as
/// wide as each is, where each has its least and the gap stands between
/// them, else none, and each stands under the other across the whole.
/// `first` is the first column's own width where it has one (a person's
/// members). Each width is given to the column and not left to a row's
/// flexing, which gpui does not hand on to the text laid out inside it: the
/// text wraps for a width of its own, wider than the column it stands in.
pub(crate) fn build_widths(inner: f32, first: Option<f32>) -> Option<(f32, f32)> {
    let least = first.unwrap_or(BUILD_COLUMN_LEAST);
    if inner < least + BUILD_COLUMN_GAP + BUILD_COLUMN_LEAST {
        return None;
    }
    let first = first.unwrap_or((inner - BUILD_COLUMN_GAP) / 2.);
    Some((first, inner - BUILD_COLUMN_GAP - first))
}

/// How the panel's head is set in `inner` across, at a rem of `rem` pixels:
/// the name, the tiles and who works the stage in one row where the last has
/// its least beside the other two; the name and the tiles in a row and who
/// works it under them where they fit; and each under the last where they do
/// not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BuildHead {
    Row,
    Pair,
    Stack,
}

pub(crate) fn build_head(inner: f32, rem: f32) -> BuildHead {
    let pair = BUILD_NAME_WIDE * build_grow(rem) + BUILD_COLUMN_GAP + build_tiles_wide(rem);
    match inner {
        inner if inner >= pair + BUILD_COLUMN_GAP + BUILD_WHO_LEAST => BuildHead::Row,
        inner if inner >= pair => BuildHead::Pair,
        _ => BuildHead::Stack,
    }
}

/// Where the panel's notch stands from the panel's left edge: under the
/// stage's disc, which stands `disc` from the pane's left on a track that is
/// scrolled `scrolled` (zero or less), and held clear of the panel's
/// corners so that the notch never sits on one.
pub(crate) fn build_notch(disc: f32, scrolled: f32, pane: f32) -> f32 {
    let margin = build_margin(pane);
    let clear = BUILD_NOTCH_WIDE / 2. + 12.;
    (disc + scrolled - margin).clamp(clear, (pane - 2. * margin - clear).max(clear))
}

/// A line view's stage column in pixels at the usual text size, and no
/// narrower: the panel's track straightened, one column per stage in
/// travel order. Drawn through [`grown`], so it stands 176 wide at the
/// usual size and grows with the text above it.
pub(crate) const LINE_COLUMN: f32 = 176.;

/// A line view's column head in rems: its name with three lines of group
/// words under it, bottom-aligned, so a column whose group wraps onto a
/// second or third line puts its rule level with a shorter group. The
/// row's rules make one straight track, as the panel's heads have it.
/// A name line with three group lines on the window's line
/// (`select::LEADING`), 1.23 with 3 × 1.05, rounded up past what a line
/// gains where it is snapped to the screen's pixel. A group that wants a
/// fourth line makes its own column taller, as a panel head does.
pub(crate) const LINE_HEAD: f32 = 4.5;

/// The room Lines' choice of List, Board and Build takes in a flow's head,
/// in pixels at the usual text size, and the head's two gaps beside it.
const FLOW_VIEWS: f32 = 176.;

/// The room the ⋯ of a line takes beside its head, in pixels at the usual text
/// size, with the gap before it.
pub(crate) const LINE_DOTS: f32 = 36.;

/// Whether one row of a flow's head holds its crumbs, which ask for `crumbs`
/// pixels, and the choice of views, in a pane `pane` pixels wide. Where it
/// does not the flow's own crumb has a second row.
pub(crate) fn flow_head_fits(pane: f32, rem: f32, crumbs: f32) -> bool {
    crumbs + FLOW_VIEWS * rem / 16. + 0.75 * rem <= pane - 2. * PANE_SIDE
}

/// What `chars` characters at the label's size take at the most, in pixels.
pub(crate) fn words_wide(chars: usize, rem: f32) -> f32 {
    chars as f32 * WORD_ADVANCE * rem / 16.
}

/// The advance of a character of the label's size as DejaVu Sans, the widest
/// face the window meets, draws words.
const WORD_ADVANCE: f32 = 7.6;

/// The arrivals board's columns beside the bead's, in pixels: each as wide as
/// its longest words, so that no word in them is cut, and the bead's takes
/// what they leave.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BoardColumns {
    pub expected: f32,
    pub stage: f32,
    pub line: f32,
    pub status: f32,
}

/// The least a bead's title keeps on the board beside the other columns, in
/// pixels at the usual text size.
const BOARD_TITLE_LEAST: f32 = 180.;
/// What a status takes on one line at the most: a longer one wraps.
const BOARD_STATUS_MOST: f32 = 240.;

/// The board's columns in a pane `pane` pixels wide, for rows whose longest
/// cells are `longest` characters (expected, stage, line and status), with
/// `more` pixels for what stands after the status. None where they would
/// leave the title too little: there a row is two lines, the title over the
/// others, and nothing scrolls sideways.
pub(crate) fn board_columns(
    pane: f32,
    rem: f32,
    longest: [usize; 4],
    more: f32,
) -> Option<BoardColumns> {
    let [expected, stage, line, status] = longest.map(|chars| words_wide(chars, rem));
    let columns = BoardColumns {
        expected,
        stage,
        line,
        status: status.min(BOARD_STATUS_MOST * rem / 16.),
    };
    // Inside the group: its two sides, its hairlines and the four gaps.
    let fixed = 2. * 16. + 2. + 4. * 0.75 * rem + more;
    let table = (pane - 2. * PANE_SIDE).min(TABLE_MAX * rem / 16.) - fixed;
    let taken = columns.expected + columns.stage + columns.line + columns.status;
    (table - taken >= BOARD_TITLE_LEAST * rem / 16.).then_some(columns)
}

/// A column `usual` pixels wide at the usual text size: that wide at
/// smaller sizes too, and growing with the text above it, since the
/// words in it stand in rems. A column in pixels alone cut its words at
/// the larger text sizes; in rems alone it would narrow past what the
/// design draws. `usual` over the usual 16-pixel rem is its width.
pub(crate) fn grown(usual: f32) -> Div {
    div().w(rems(usual / 16.)).min_w(px(usual))
}

/// The bead drawer's width in pixels at the usual text size, drawn
/// through [`grown`]: fixed, and growing with the text above it, as a
/// line view's columns do.
pub(crate) const DRAWER_WIDTH: f32 = 320.;

/// A context drawer's width in pixels at the usual text size, drawn
/// through [`grown`]: the board's 440, room for a stage file's lines
/// and a prompt's beside the pane.
pub(crate) const CONTEXT_WIDTH: f32 = 440.;

/// The least a pane keeps beside a context drawer, in pixels at the usual
/// text size: under it what the drawer explains can no longer be read.
pub(crate) const CONTEXT_PANE_LEAST: f32 = 480.;

/// Where a context drawer stands in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContextRoom {
    /// Beside the list and the pane, which keep their room.
    Beside,
    /// Beside the pane, in the room the list column gives way for.
    OverList,
    /// Alone beside the rail, as a page: the list and the pane both give
    /// way.
    Page,
}

/// Where the window `window` pixels wide has the room for a context drawer
/// at `rem` pixels to the rem: a pane beside it never keeps less than
/// [`CONTEXT_PANE_LEAST`], grown with the text, and nothing is ever drawn
/// over it. At the usual text it stands beside the list from 1272 and
/// beside the pane alone from 984.
pub(crate) fn context_room(window: Pixels, rem: f32) -> ContextRoom {
    let drawer = CONTEXT_WIDTH.max(CONTEXT_WIDTH / 16. * rem);
    let list = (LIST * rem / 16.).min(list_cap(window, rem).max(0.));
    let least = CONTEXT_PANE_LEAST * rem / 16.;
    let pane = f32::from(window) - RAIL - drawer;
    if pane - list >= least {
        ContextRoom::Beside
    } else if pane >= least {
        ContextRoom::OverList
    } else {
        ContextRoom::Page
    }
}

/// Whether the window `window` pixels wide holds the bead drawer beside
/// the reading pane: the pane keeps at least the drawer's own width. The
/// rail is [`RAIL`] pixels, the list [`LIST`] at the usual text size and
/// capped as [`Footplate::column`] caps it (the pane keeps its 290,
/// grown), and the drawer its grown width; `rem` is the window's rem in
/// pixels.
pub(crate) fn drawer_fits(window: Pixels, rem: f32) -> bool {
    let drawer = DRAWER_WIDTH.max(DRAWER_WIDTH / 16. * rem);
    let list = (LIST * rem / 16.).min((f32::from(window) - RAIL - 290. * rem / 16.).max(0.));
    f32::from(window) - RAIL - list - drawer >= drawer
}

/// How many backlog titles a line view's backlog column lists before
/// "+N more".
pub(crate) const BACKLOG_TITLES: usize = 6;

/// The reading width, in pixels at the usual text size and drawn in rems, so
/// that a line holds as many words at every size: what is read stands full
/// width up to 720, centred in the pane. It is the mail's, the notice's and
/// the composer's, and an ask's card's with its pinned foot.
pub(crate) const READING_WIDTH: f32 = 720.;

/// What a pane is set by, one measure for every pane, whatever it shows: the
/// least height of its head and the room at both sides of its head and its
/// body, in pixels.
pub(crate) const PANE_HEAD: f32 = titlebar::HEIGHT;
pub(crate) const PANE_SIDE: f32 = 24.;

/// The widths of what is not read but filled in or looked up, in pixels at
/// the usual text size, for a view to draw in rems. A form and a table stand
/// at the pane's leading edge after [`PANE_SIDE`]; a table is at most
/// `TABLE_MAX`, past which the eye loses the row between two cells.
/// `ALONE_WIDTH` is what stands alone in the middle of a window or a pane:
/// the first run, the away screen, an empty state.
pub(crate) const FORM_WIDTH: f32 = 560.;
pub(crate) const TABLE_MAX: f32 = 1040.;
pub(crate) const ALONE_WIDTH: f32 = 440.;

/// The least heights of a row, in pixels; a larger text makes it taller. One
/// line of words, two, a setting with its control, and the quiet line under
/// a column's head that says how the yard is.
pub(crate) const ROW_ONE: f32 = 32.;
pub(crate) const ROW_TWO: f32 = 48.;
pub(crate) const SETTING_ROW: f32 = 44.;
pub(crate) const STATUS_ROW: f32 = 28.;

/// The room between two groups of rows, in pixels.
pub(crate) const GROUP_GAP: f32 = 20.;

/// A control's height, in pixels at the usual text size, for a view to draw
/// in rems: one that stands in a pane's head or a form, and one inside a row.
pub(crate) const CONTROL_H: f32 = 28.;
pub(crate) const CONTROL_ROW_H: f32 = 24.;

/// How far above and below its view the conversation's list measures the
/// rows it does not draw, in pixels: once measured, a row's height is kept,
/// so a view that moves a page finds the rows it moves over measured, and
/// what the page keys and the place a view is put back to count in heights
/// is exact over that distance. More than a half of the tallest view the
/// window has (`reach_top` reasons from it) and a page of it.
pub(crate) const MAIL_OVERDRAW: f32 = 1500.;

/// How many rows above the view still count as near the top of the
/// conversation, where its older mail is asked for: the view is within
/// half its height of the top and no more rows than these stand above it
/// (rows that are not measured count no height, and the rows above a view
/// that stands far down are not all measured).
pub(crate) const MAIL_NEAR_TOP: usize = 12;

/// The row of a letter's actions under it, in pixels, where the column has no
/// room for them beside its words ([`letter_trail_fits`]): its room is kept
/// whether they show or not, so that nothing moves as the pointer comes and
/// goes.
pub(crate) const LETTER_ACTIONS: f32 = 26.;

/// The trailing gutter of another's letter, in rems: Copy, the two thumbs and
/// the time stand in it under the pointer, over no word of the letter.
pub(crate) const LETTER_TRAIL: f32 = 8.;

/// The least the words keep beside that gutter, in rems.
const LETTER_WORDS: f32 = 30.;

/// Whether a column `column` pixels wide, at a rem of `rem` pixels, holds a
/// letter's acts beside its words. Where it does not they stand in a row
/// under them.
pub(crate) fn letter_trail_fits(column: f32, rem: f32) -> bool {
    column >= (LETTER_WORDS + LETTER_TRAIL) * rem
}

/// The least at the leading side of the person's own bubble for its time and
/// Copy, in rems.
const LETTER_BESIDE: f32 = 6.;

/// Whether a column `column` pixels wide, at a rem of `rem` pixels, holds
/// what is done with the person's own letter beside its bubble, which takes
/// `share` of the column at the most.
pub(crate) fn letter_beside_fits(column: f32, share: f32, rem: f32) -> bool {
    column * (1. - share) >= LETTER_BESIDE * rem
}

/// The width of the column a conversation is read in, in pixels: the
/// reading width, or what a pane `pane` pixels wide has between its sides.
pub(crate) fn letters_column(pane: f32, rem: f32) -> f32 {
    (pane - 2. * PANE_SIDE)
        .min(READING_WIDTH / 16. * rem)
        .max(0.)
}

/// How wide a picture stands in a letter at the most, in pixels at the usual
/// text size.
pub(crate) const IMAGE_WIDTH: f32 = 480.;

/// The size a picture of `pixels` is drawn at in a frame of `frame` points,
/// on a screen of `scale` pixels to the point: its own, since a picture is
/// never enlarged, or what the frame holds of it with its shape kept.
pub(crate) fn picture_size(pixels: (f32, f32), scale: f32, frame: (f32, f32)) -> (f32, f32) {
    let (w, h) = (pixels.0 / scale, pixels.1 / scale);
    if w <= 0. || h <= 0. {
        return (0., 0.);
    }
    let fit = (frame.0 / w).min(frame.1 / h).clamp(0., 1.);
    (w * fit, h * fit)
}

/// A thread picture's frame, in pixels: the board's 156 by 96, with the
/// control's radius and the strong border, the image scaled inside it.
pub(crate) const THREAD_PIC_W: f32 = 156.;

pub(crate) const THREAD_PIC_H: f32 = 96.;

/// An ask's file side by side with others (a context picture or text, an
/// option's tile), in pixels: each takes its share of the card's width and
/// no less than `ASK_TILE_MIN`, so that a pane too narrow for two stands
/// them one to a row. A picture stands in a frame `ASK_PIC_H` high, the
/// image scaled inside it, and a text in a box no higher than
/// `ASK_TEXT_H`, which scrolls past it.
pub(crate) const ASK_TILE_MIN: f32 = 200.;
pub(crate) const ASK_PIC_H: f32 = 160.;
pub(crate) const ASK_TEXT_H: f32 = 240.;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select;

    #[test]
    fn flow_pane_width_tracks_the_list_cap() {
        assert_eq!(list_cap(px(624.), 16.), 270.);
        assert_eq!(pane_width(px(624.), 16., true), 290.);
        assert_eq!(pane_width(px(960.), 16., true), 608.);
    }

    /// A letter's acts take the gutter while its words keep thirty rems: to
    /// the pixel, at every text size, and in the reading column always.
    #[test]
    fn a_letter_s_gutter_is_given_only_beside_its_words() {
        for rem in [16., 18., 20.] {
            assert!(letter_trail_fits(38. * rem, rem));
            assert!(!letter_trail_fits(38. * rem - 1., rem));
            assert!(letter_trail_fits(letters_column(2000., rem), rem));
        }
        // Beside one's own bubble there is room far sooner, but not in a
        // column of the width of a list's.
        assert!(letter_beside_fits(384., 0.75, 16.));
        assert!(!letter_beside_fits(383., 0.75, 16.));
        assert!(!letter_beside_fits(BUILD_COLUMN, 0.75, 16.));
        assert_eq!(letters_column(2000., 16.), READING_WIDTH);
        assert_eq!(letters_column(500., 16.), 500. - 2. * PANE_SIDE);
        assert_eq!(letters_column(10., 16.), 0.);
    }

    /// A picture is as large as its pixels are on the screen, and no larger;
    /// one the frame does not hold is cut down to it in its own shape.
    #[test]
    fn a_picture_is_never_enlarged() {
        let frame = (480., 320.);
        assert_eq!(picture_size((100., 60.), 1., frame), (100., 60.));
        assert_eq!(picture_size((100., 60.), 2., frame), (50., 30.));
        assert_eq!(picture_size((960., 320.), 1., frame), (480., 160.));
        assert_eq!(picture_size((640., 1280.), 2., frame), (160., 320.));
        assert_eq!(picture_size((0., 60.), 1., frame), (0., 0.));
    }

    /// A Board column's head holds its name over three lines of group words
    /// at every text size, each line snapped to the pixel of a screen that
    /// has one or two of them to the point, and is less than half a line
    /// taller: more would stand as loose room over every name.
    #[test]
    fn a_board_column_s_head_holds_its_name_and_three_lines_of_group_words() {
        use crate::settings::{Settings, TEXT_MAX, TEXT_MIN};
        for text in TEXT_MIN..=TEXT_MAX {
            let rem = f32::from(
                Settings {
                    text,
                    ..Settings::default()
                }
                .rem(),
            );
            for scale in [1., 2.] {
                let line = |size: f32| (select::line_of(size).0 * rem * scale).round() / scale;
                let (name, group) = (line(0.875), line(0.75));
                let spare = LINE_HEAD * rem - (name + 3. * group);
                assert!(
                    (0. ..group / 2.).contains(&spare),
                    "at {text} px on a screen of {scale} the head has {spare} to spare"
                );
            }
        }
    }

    /// The providers' bands stand on one line in the pane a window of 1280
    /// leaves beside the Agents view's list, and a pane at the window's
    /// floor, or the usual window's, or 1200's, lets them wrap; a larger
    /// text needs a wider pane. The Agents list is narrower than the modes':
    /// its pane is wider by the difference.
    #[test]
    fn the_providers_bands_stand_on_a_line_from_a_wide_pane_and_wrap_below_it() {
        let agents = |window: f32, rem: f32| pane_width_at(AGENTS_LIST, px(window), rem);
        assert!(ledger_fits(agents(1280., 16.), 16.));
        assert!(!ledger_fits(agents(1200., 16.), 16.));
        assert!(!ledger_fits(agents(WINDOW_MIN, 16.), 16.));
        assert!(!ledger_fits(agents(960., 16.), 16.));
        assert!(!ledger_fits(agents(1280., 20.), 20.));
        assert_eq!(
            agents(1200., 16.) - pane_width(px(1200.), 16., true),
            LIST - AGENTS_LIST
        );
    }

    /// The measures every view is set by hold what stands in them: a row its
    /// lines and its control, a head a head's control, and each width the
    /// pane it is meant for, with the pane's sides beside it. All of them are
    /// on the grid of four.
    #[test]
    fn the_shared_measures_hold_what_stands_in_them() {
        use crate::theme::{LINE_META, TYPE_BODY, TYPE_LABEL, TYPE_META};
        for measure in [
            READING_WIDTH,
            FORM_WIDTH,
            TABLE_MAX,
            ALONE_WIDTH,
            PANE_HEAD,
            PANE_SIDE,
            ROW_ONE,
            ROW_TWO,
            SETTING_ROW,
            STATUS_ROW,
            GROUP_GAP,
            CONTROL_H,
            CONTROL_ROW_H,
        ] {
            assert_eq!(measure % 4., 0., "{measure}");
        }
        // A row of one line and one of two, with 4 over and under; the line
        // under a head; a control in a row, in a setting and in a head.
        let label = select::line_of(TYPE_LABEL).0 * 16.;
        let meta = TYPE_META * LINE_META * 16.;
        assert!(ROW_ONE >= label + 8. && ROW_TWO >= label + meta + 8.);
        assert!(STATUS_ROW >= select::line_of(TYPE_BODY).0 * 16. + 8.);
        const { assert!(ROW_ONE >= CONTROL_ROW_H + 8.) }
        const { assert!(SETTING_ROW >= CONTROL_H + 16. && PANE_HEAD >= CONTROL_H + 16.) }
        // The window a first launch opens has the pane for a column that is
        // read, the one it had before for a form, and the narrowest for what
        // stands alone; a table has the whole of the Agents view's pane.
        let room = |pane: f32| pane - 2. * PANE_SIDE;
        assert!(room(pane_width(px(OPEN_W), 16., true)) >= READING_WIDTH);
        assert!(room(pane_width(px(960.), 16., true)) >= FORM_WIDTH);
        assert!(room(WINDOW_MIN - RAIL) >= ALONE_WIDTH);
        assert!(room(pane_width_at(AGENTS_LIST, px(OPEN_W), 16.)) <= TABLE_MAX);
        // The radii nest: a control 4 in from a card's edge has its own.
        assert_eq!(RADIUS_CARD - 4., RADIUS_CONTROL);
        const { assert!(RADIUS_FLOAT > RADIUS_CARD) }
        // The top line is one line: the strip that moves the window, the
        // column's head and the pane's.
        assert_eq!(PANE_HEAD, titlebar::HEIGHT);
    }

    #[test]
    fn a_rail_label_goes_with_the_text_and_never_leaves_the_rail() {
        assert_eq!(rail_label(16.), RAIL_LABEL);
        assert!(rail_label(14.) < RAIL_LABEL);
        assert!(rail_label(18.) > RAIL_LABEL);
        assert_eq!(rail_label(16. / 14. * 20.), RAIL_LABEL_MAX);
    }

    #[test]
    fn the_list_comes_back_when_it_is_needed() {
        // Shown unless it was hidden, whatever else stands.
        for (place, nothing_open) in [(false, false), (false, true), (true, false), (true, true)] {
            assert!(list_shown(false, place, nothing_open));
        }
        // Hidden, it leaves the pane its room, but where the column is how
        // one goes about the place, or the pane has nothing to show.
        assert!(!list_shown(true, false, false));
        assert!(list_shown(true, true, false));
        assert!(list_shown(true, false, true));
        assert!(list_shown(true, true, true));
        // The pane has what the column leaves, or all but the rail.
        assert_eq!(pane_width(px(1280.), 16., true), 1280. - RAIL - LIST);
        assert_eq!(pane_width(px(1280.), 16., false), 1280. - RAIL);
        // Its head's first item clears the traffic lights and stands over
        // the rows' words, the row's inset and its padding.
        assert_eq!(HEAD_INSET, 20.);
    }

    #[test]
    fn a_flow_s_crumbs_and_views_share_one_row_where_they_fit() {
        // Crumbs of a depot and a flow of this yard.
        let crumbs = words_wide(16, 16.) + 24.;
        let pane = |window: f32| pane_width(px(window), 16., true);
        assert!(flow_head_fits(pane(1280.), 16., crumbs));
        assert!(flow_head_fits(pane(960.), 16., crumbs));
        // A long flow's name has a row of its own, sooner at a larger text.
        let long = words_wide(50, 16.) + 24.;
        assert!(flow_head_fits(pane(1280.), 16., long));
        assert!(!flow_head_fits(pane(960.), 16., long));
        let pane = pane_width(px(960.), 20., true);
        assert!(!flow_head_fits(pane, 20., long * 1.25));
    }

    #[test]
    fn the_board_s_columns_are_their_words_and_leave_the_title_its_room() {
        let longest = [9, 15, 12, 12];
        let wide = board_columns(pane_width(px(1280.), 16., true), 16., longest, 0.).unwrap();
        assert_eq!(wide.stage, words_wide(15, 16.));
        assert_eq!(wide.status, words_wide(12, 16.));
        // A long status wraps: the title keeps its room beside it.
        let long = board_columns(1200., 16., [9, 15, 12, 90], 0.).unwrap();
        assert_eq!(long.status, BOARD_STATUS_MOST);
        // Where the title would have less than its least, a row is two lines.
        for window in [960., 624.] {
            let pane = pane_width(px(window), 16., true);
            assert_eq!(board_columns(pane, 16., longest, 0.), None);
        }
    }

    #[test]
    fn a_drawer_leaves_the_pane_its_room() {
        use ContextRoom::{Beside, OverList, Page};
        // Each edge at the usual text, and both of the window's own sizes.
        for (wide, room) in [
            (1440., Beside),
            (1272., Beside),
            (1271., OverList),
            (984., OverList),
            (983., Page),
            (960., Page),
            (WINDOW_MIN, Page),
        ] {
            assert_eq!(context_room(px(wide), 16.), room, "{wide}");
        }
        // Larger text asks for more room, and smaller gives the drawer none
        // of its own back.
        assert_eq!(context_room(px(1440.), 20.), OverList);
        assert_eq!(context_room(px(1272.), 24.), Page);
        assert_eq!(context_room(px(984.), 14.), OverList);
        // Whatever the window and the text, a pane that stands keeps its
        // least beside the drawer.
        for rem in [12., 14., 16., 18., 20., 23.] {
            for wide in (600..2000).step_by(7) {
                let wide = wide as f32;
                let drawer = CONTEXT_WIDTH.max(CONTEXT_WIDTH / 16. * rem);
                let list = match context_room(px(wide), rem) {
                    Beside => true,
                    OverList => false,
                    Page => continue,
                };
                let left = pane_width(px(wide), rem, list) - drawer;
                assert!(
                    left >= CONTEXT_PANE_LEAST * rem / 16. - 0.01,
                    "{wide} at {rem}: {left}"
                );
            }
        }
    }

    #[test]
    fn narrow_panes_yield_chips_drop_sliver_lines_and_mark_strips() {
        // Arrivals at 624: the head's chip leaves too little room for a
        // flow name, so it yields; at 960 it stands; a short name that
        // fits whole keeps its chip even in tighter space.
        assert!(!panel_head_chip_fits(
            pane_width(px(624.), 16., true),
            16.,
            "default".len(),
            "store".len(),
            "2 wait on you".len(),
            "· 2 backlog".chars().count(),
        ));
        assert!(panel_head_chip_fits(
            pane_width(px(960.), 16., true),
            16.,
            "default".len(),
            "store".len(),
            "2 wait on you".len(),
            "· 2 backlog".chars().count(),
        ));
        assert!(!panel_head_chip_fits(
            pane_width(px(960.), 16., true),
            16.,
            "default".len(),
            0,
            "2 wait on you".len(),
            "· 2 backlog".chars().count(),
        ));
        assert!(panel_head_chip_fits(
            pane_width(px(624.), 16., true),
            16.,
            "ops".len(),
            "store".len(),
            "idle".len(),
            "· 0 backlog".chars().count(),
        ));
        // The flow list: the nine-stage track runs past the narrow pane
        // and the one-stage one stands whole; at 960 the five-stage track
        // fits, and at 624 it runs past.
        let release = [8, 4, 6, 6, 7, 9, 4, 4, 6];
        assert!(flow_strip_overflows(
            pane_width(px(624.), 16., true),
            16.,
            &release
        ));
        assert!(!flow_strip_overflows(
            pane_width(px(624.), 16., true),
            16.,
            &[7]
        ));
        let default = [7, 6, 10, 19, 8];
        assert!(!flow_strip_overflows(
            pane_width(px(960.), 16., true),
            16.,
            &default
        ));
        assert!(flow_strip_overflows(
            pane_width(px(624.), 16., true),
            16.,
            &default
        ));
        assert!(!flow_strip_overflows(
            pane_width(px(624.), 16., true),
            16.,
            &[]
        ));
    }

    /// Build's line fits its stops to the pane as the drawing does: five
    /// stages stand at its widest step in the wide pane, twelve do not fit
    /// at the least one, and the floor is one row at a fixed step that
    /// scrolls and holds two stops.
    #[test]
    fn build_fits_its_stops_to_the_pane() {
        // 1200 wide, the yardmaster's column beside: the pane is the
        // drawing's 836. Five stages stand at the widest step; eight are the
        // most that fit at the least.
        let wide = build_pane(px(1200.), 16., true);
        assert_eq!(wide, 836.);
        assert!(!build_floor(wide, 16.));
        let five = build_track(wide, 16., 5);
        assert_eq!(
            (five.left, five.step, five.width),
            (84., BUILD_STEP_MOST, wide)
        );
        assert_eq!(build_room(wide, 16.), 8);
        let seven = build_track(wide, 16., 7);
        assert!((seven.step - (836. - 116.) / 6.5).abs() < 1e-4 && seven.step > BUILD_STEP_LEAST);
        // At the usual window's 960 the column leaves the pane 596: the
        // five-stage line has its five stops' room at the least step, and
        // stands inside the pane: it does not scroll.
        let usual = build_pane(px(960.), 16., true);
        assert_eq!(usual, 596.);
        assert!(!build_floor(usual, 16.));
        assert_eq!(build_room(usual, 16.), 5);
        assert_eq!(build_track(usual, 16., 5).width, usual);
        // Twelve stops do not fit: the step stops at the least and the
        // track runs on past the pane.
        let twelve = build_track(wide, 16., 12);
        assert_eq!(twelve.step, BUILD_STEP_LEAST);
        assert!(twelve.width > wide);
        // The column stands where the pane keeps more than its floor: not
        // at the window's 624, nor up to 924, and from 925 on. A larger
        // text widens the column and the floor with it.
        assert!(!build_column_fits(px(WINDOW_MIN), 16.) && !build_column_fits(px(924.), 16.));
        assert!(build_column_fits(px(925.), 16.) && build_column_fits(px(960.), 16.));
        assert_eq!((build_column(16.), build_column(20.)), (300., 375.));
        assert!(!build_column_fits(px(1139.), 20.) && build_column_fits(px(1140.), 20.));
        // Where it does not, nothing stands beside the pane, which has all
        // the rail leaves: at the window's minimum that is the floor, 560.
        let floor = build_pane(px(WINDOW_MIN), 16., false);
        assert_eq!(floor, 560.);
        assert!(build_floor(floor, 16.));
        assert!(!build_floor(build_pane(px(700.), 16., false), 16.));
        assert!(build_floor(700., 20.) && !build_floor(701., 20.));
        // At the floor: a fixed step, the five stops of the drawing's floor
        // shot, a line of five that stands inside the pane and one of six
        // that scrolls.
        assert_eq!(build_room(floor, 16.), 5);
        let track = build_track(floor, 16., 5);
        assert_eq!((track.left, track.step), (56., BUILD_STEP_FLOOR));
        assert_eq!(track.width, floor);
        assert!(build_track(floor, 16., 6).width > floor);
        assert_eq!(build_track(floor, 16., 1).width, floor);
    }

    /// The panel and the sheet stand in from the pane's sides as the
    /// drawing has them, and give up what the pane cannot spare: 40 each
    /// side in a wide pane and 16 in one under 600, the sheet at its
    /// drawing's 756 at the most, and the notch under the disc, held clear
    /// of the corners wherever the track is scrolled to.
    #[test]
    fn build_panel_and_sheet_stand_in_from_the_pane() {
        assert_eq!(build_margin(836.), 40.);
        assert_eq!(build_margin(600.), 40.);
        assert_eq!(build_margin(599.), 16.);
        assert_eq!(build_margin(290.), 16.);
        // The drawing's pane is 836: its sheet is the 756 it names. A pane
        // of 784, the usual 1200's, leaves 704, and a wider one stops at 756.
        assert_eq!(build_sheet_wide(836.), 756.);
        assert_eq!(build_sheet_wide(784.), 704.);
        assert_eq!(build_sheet_wide(1236.), 756.);
        assert_eq!(build_sheet_wide(400.), 368.);
        assert_eq!(build_sheet_wide(10.), 0.);
        // The notch is the disc's centre less the margin, and moves with the
        // track where a run opened on it is scrolled.
        assert_eq!(build_notch(400., 0., 836.), 360.);
        assert_eq!(build_notch(400., -100., 836.), 260.);
        // The first stop of a line at the drawing's pane is 44 in, and a
        // disc under the margin or past the panel's end is held clear of
        // both ends of the panel.
        assert_eq!(build_notch(84., 0., 836.), 44.);
        assert_eq!(build_notch(40., 0., 836.), 20.);
        assert_eq!(build_notch(836., 0., 836.), 756. - 20.);
        assert_eq!(build_notch(100., -400., 836.), 20.);
    }

    /// The panel's two texts stand side by side where each has its 240 and
    /// the 24 between them, and one under the other where it has not: at the
    /// usual 1200 window's pane, at the narrowest pane that keeps its 16
    /// margins, and not on the floor's page. A person's members, 200 across,
    /// leave the stage file the same 240.
    #[test]
    fn build_panel_sets_its_columns_side_by_side_where_they_fit() {
        assert_eq!(build_panel_inner(784., false), 670.);
        assert_eq!(build_panel_inner(290., true), 258.);
        assert_eq!(build_panel_inner(584., false), 518.);
        // The usual 1200 window's panel holds two columns of 323, and the
        // narrowest pane that keeps its 16 margins two of 247.
        assert_eq!(build_widths(670., None), Some((323., 323.)));
        assert_eq!(build_widths(518., None), Some((247., 247.)));
        assert_eq!(build_widths(258., None), None);
        assert!(build_widths(503., None).is_none());
        assert_eq!(build_widths(504., None), Some((240., 240.)));
        // A person's members keep their 200, and the stage file has the rest.
        assert_eq!(
            build_widths(670., Some(BUILD_MEMBERS_WIDE)),
            Some((200., 446.))
        );
        assert!(build_widths(463., Some(BUILD_MEMBERS_WIDE)).is_none());
        assert_eq!(
            build_widths(464., Some(BUILD_MEMBERS_WIDE)),
            Some((200., 240.))
        );
        // The head: one row where who works the stage has its 120 beside the
        // name and the tiles (632), the pair of them above who works it
        // where they fit (488), else each on its own.
        assert_eq!(build_head(670., 16.), BuildHead::Row);
        assert_eq!(build_head(632., 16.), BuildHead::Row);
        assert_eq!(build_head(631., 16.), BuildHead::Pair);
        assert_eq!(build_head(488., 16.), BuildHead::Pair);
        assert_eq!(build_head(487., 16.), BuildHead::Stack);
        assert_eq!(build_head(258., 16.), BuildHead::Stack);
        // A larger text has the name and the tiles wider, 200 and 376 of
        // 744 and 600, and a smaller one no narrower.
        assert_eq!(build_head(744., 20.), BuildHead::Row);
        assert_eq!(build_head(743., 20.), BuildHead::Pair);
        assert_eq!(build_head(600., 20.), BuildHead::Pair);
        assert_eq!(build_head(599., 20.), BuildHead::Stack);
        assert_eq!(build_head(632., 13.), BuildHead::Row);
        assert_eq!(build_head(487., 13.), BuildHead::Stack);
        assert!(!build_name_cut("approved".len()));
        assert!(build_name_cut("production-approval".len()));
    }

    /// The curves under the track stack in levels so that none runs over
    /// another: nested ones stand above the longer, ones side by side share
    /// a level, and ones that cross take a level each.
    #[test]
    fn build_stacks_its_curves_in_levels() {
        assert_eq!(build_levels(&[]), Vec::<usize>::new());
        // Nested: the short one is at the track, the long one under it.
        assert_eq!(build_levels(&[(0., 400.), (100., 200.)]), vec![1, 0]);
        // Side by side, and meeting at an end, share level 0.
        assert_eq!(
            build_levels(&[(0., 100.), (100., 200.), (300., 400.)]),
            vec![0, 0, 0]
        );
        // Crossing: each takes its own level, the shorter first.
        assert_eq!(build_levels(&[(0., 200.), (100., 250.)]), vec![1, 0]);
        // Three nested stand three deep, in any order given.
        assert_eq!(
            build_levels(&[(0., 500.), (100., 300.), (150., 200.)]),
            vec![2, 1, 0]
        );
        assert_eq!(
            build_levels(&[(150., 200.), (0., 500.), (100., 300.)]),
            vec![0, 2, 1]
        );
    }
}
