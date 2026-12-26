//! The window's measures: its fixed sizes, and the small functions that
//! fit a pane or a drawer beside them. In pixels where the frame stands
//! fixed, in rems where the words in it set the size.

use gpui::{Div, Pixels, div, prelude::*, px, rems};

use super::providers;
use crate::titlebar;

/// How high an image of a note or an ask stands, whatever its own size: the
/// room is there before the image is, so nothing moves under the reader when
/// it comes.
pub(crate) const IMAGE_HEIGHT: f32 = 240.;

/// The side of the square tile each picture of a mail stands in, whatever its
/// own shape, and so before the picture is there: three to a row at the
/// window's usual width.
pub(crate) const PICTURE_TILE: f32 = 144.;

/// The room between a tile's edge and its picture, each side, so that the
/// tile's rounded corners cut nothing of a picture that fills it.
pub(crate) const PICTURE_TILE_PAD: f32 = 6.;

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
pub(crate) const RADIUS_CARD: f32 = 8.;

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
/// minimum beside [`WINDOW_MIN`]: the top line and eight of the rail's tiles
/// ([`RAIL_TILE_LOW`]) with the rail's own ends, so that no tile is out of
/// reach in a window with no Lines view. More tiles than that scroll.
pub(crate) const WINDOW_MIN_H: f32 = 418.;
const _: () =
    assert!(PANE_HEAD + 8. * RAIL_TILE_LOW + RAIL_PAD_TOP + RAIL_PAD_FOOT <= WINDOW_MIN_H);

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
/// What a rail tile is high in a window too low for them all at
/// [`RAIL_TILE_H`], in pixels.
pub(crate) const RAIL_TILE_LOW: f32 = 44.;

/// The least height of each of the rail's `tiles` in a window `high` pixels
/// high, the providers' rings counted as one more.
pub(crate) fn rail_tile_h(high: f32, tiles: usize) -> f32 {
    let room = high - PANE_HEAD - RAIL_PAD_TOP - RAIL_PAD_FOOT;
    match (tiles + 1) as f32 * RAIL_TILE_H <= room {
        true => RAIL_TILE_H,
        false => RAIL_TILE_LOW,
    }
}

/// Whether the rail has room for the search's tile over its other `tiles` in
/// a window `high` pixels high, each at its lowest.
pub(crate) fn rail_has_search(high: f32, tiles: usize) -> bool {
    let room = high - PANE_HEAD - RAIL_PAD_TOP - RAIL_PAD_FOOT;
    (tiles + 2) as f32 * RAIL_TILE_LOW <= room
}

pub(crate) const RAIL_FILL_X: f32 = 6.;
pub(crate) const RAIL_FILL_Y: f32 = 2.;

/// The room over the rail's first tile, under the top line, and under its
/// last, in pixels.
pub(crate) const RAIL_PAD_TOP: f32 = 4.;
pub(crate) const RAIL_PAD_FOOT: f32 = 6.;

/// The providers' rings at the rail's foot, one inside another: how wide the
/// outermost is, how wide each is drawn and what is free between two, in pixels
/// as a tile's glyph is. They fit in the fill of the lowest tile, so that a
/// window at its floor has all of them.
pub(crate) const RAIL_RINGS: f32 = 40.;
pub(crate) const RAIL_RING: f32 = 4.5;
pub(crate) const RAIL_RINGS_GAP: f32 = 1.25;
const _: () = assert!(RAIL_RINGS + 2. * RAIL_FILL_Y <= RAIL_TILE_LOW);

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

/// A quiet flow's name in its one line, in pixels at the usual text
/// size, drawn through [`grown`]: the board's 150, past which the name
/// ends in an ellipsis and the path takes the rest of the row.
pub(crate) const QUIET_NAME: f32 = 150.;

/// A flow list row's short id in pixels at the usual text size, drawn
/// through [`grown`]: the board's 44, a four-letter headcode in mono
/// with room past it, so the titles start at one place.
pub(crate) const FLOW_ID: f32 = 44.;

/// The share of such a row that what is said of the bead takes at the most,
/// at its right, where the row is narrow.
const FLOW_META: f32 = 0.45;

/// What such a row keeps for its mark, its id and its title, in rems, before
/// what is said of the bead takes more than its share: a wait's whole reason
/// stands in the row of a window as it opens.
const FLOW_TITLE: f32 = 25.;

/// The most that what is said of a bead takes in its row of a flow's list, in
/// pixels, in a pane `pane` pixels wide: the row stands a rem in from each of
/// its edges.
pub(crate) fn flow_meta(pane: f32, rem: f32) -> f32 {
    let row = pane - 2. * rem;
    (row * FLOW_META).max(row - FLOW_TITLE * rem)
}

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

/// The editor's vertical track, with a small insertion button in each gap.
pub(crate) const BUILD_DISC: f32 = 36.;
pub(crate) const BUILD_STAGE_GAP: f32 = 48.;
pub(crate) const BUILD_PLUS: f32 = 22.;
pub(crate) const BUILD_PLUS_HALO: f32 = 3.;

/// A flow's pane in Build at its narrowest, in pixels at the usual text
/// size: what the window's minimum leaves it, 560, with neither the list
/// nor the column beside it. The drawing's floor is this pane.
pub(crate) const BUILD_PANE: f32 = WINDOW_MIN - RAIL;

/// The yardmaster's column at its narrowest, in pixels at the usual text
/// size: beside Build it grows from here ([`build_column`]), and beside a
/// group's prompt it stands at this, drawn through [`grown`].
pub(crate) const BUILD_COLUMN: f32 = 300.;

/// How wide the yardmaster's column stands beside Build in a window
/// `window` pixels wide, at a rem of `rem` pixels: a share of the window,
/// so that the conversation grows on a wide screen, between 300 and 400 at
/// the usual text size.
pub(crate) fn build_column(window: Pixels, rem: f32) -> f32 {
    let scale = (rem / 16.).max(1.);
    (f32::from(window) * 0.22)
        .round()
        .clamp(BUILD_COLUMN * scale, 400. * scale)
}

/// Whether the window `window` pixels wide holds the yardmaster's column
/// beside a flow in Build: the pane keeps more than its floor. Where it does
/// not the column is not drawn, and nothing takes the list's place, since
/// the line needs the width: at the window's 624 the pane has all 560, and
/// the rail's Crew opens the same conversation. `rem` is the window's rem in
/// pixels.
pub(crate) fn build_column_fits(window: Pixels, rem: f32) -> bool {
    f32::from(window) - RAIL - build_column(window, rem) > BUILD_PANE * rem / 16.
}

/// The width of a flow's pane in Build in a window `window` pixels wide:
/// what the rail leaves, less the column where one stands. The list is not
/// beside it while Build is open.
pub(crate) fn build_pane(window: Pixels, rem: f32, column: bool) -> f32 {
    let column = if column {
        build_column(window, rem)
    } else {
        0.
    };
    f32::from(window) - RAIL - column
}

/// At the minimum editor width a sheet fills the available pane.
pub(crate) fn build_floor(pane: f32, rem: f32) -> bool {
    pane <= BUILD_PANE * rem / 16.
}

/// Reserve room for a stage name and the selected stage's details.
/// With less room, the stage opens as a page with a back button.
pub(crate) fn build_rail(pane: f32, rem: f32) -> Option<f32> {
    let scale = (rem / 16.).max(1.);
    (pane >= 760. * scale).then(|| (pane / 3.).clamp(260. * scale, 360. * scale))
}

/// Side margins for the stage file and prompt sheets on wide screens.
pub(crate) const BUILD_MARGIN: f32 = 40.;

/// The sheet's width at the most, and its height: the drawing's 756 by 584,
/// which a pane that is smaller than them gives up.
pub(crate) const BUILD_SHEET_WIDE: f32 = 756.;
pub(crate) const BUILD_SHEET_HIGH: f32 = 584.;

/// How many lines of a text the panel reads in place before it folds the
/// rest behind Show the Whole File. The drawer folds at 30.
pub(crate) const BUILD_FOLD_LINES: usize = 8;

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

/// What stands in a flow's head past that: Edit Line beside the two views,
/// and in Build, which has no views, Ask Yardmaster and Exit Edit Mode, or
/// Hide Chat in the first one's place.
pub(crate) const FLOW_EDIT: f32 = 24.;
pub(crate) const BUILD_ACTS: f32 = 100.;
pub(crate) const BUILD_ACTS_CHAT: f32 = 64.;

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
/// width up to 880, centred in the pane. It is the mail's, the notice's and
/// the composer's, and an ask's card's with its pinned foot.
pub(crate) const READING_WIDTH: f32 = 880.;

/// The widest a page of columns stands, in logical pixels, inside its
/// gutters: Work's, and a bead's in full view.
pub(crate) const WIDE_WIDTH: f32 = 1280.;
/// The least room on each side of centred content, in rems.
pub(crate) const PAGE_GUTTER: f32 = 1.;

/// Use the same limits when sizing columns and measuring the text inside them.
/// The pane excludes the rail and any docked sidebars.
pub(crate) fn content_width(pane: f32, rem: f32, limit: f32) -> f32 {
    (pane - 2. * PAGE_GUTTER * rem).clamp(0., limit)
}

/// What a pane is set by, one measure for every pane, whatever it shows: the
/// least height of its head and the room at both sides of its head and its
/// body, in pixels.
pub(crate) const PANE_HEAD: f32 = titlebar::HEIGHT;
pub(crate) const PANE_SIDE: f32 = 24.;
/// The same for Lines and Work, whose cards and tracks need the width.
pub(crate) const LINES_SIDE: f32 = 16.;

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

/// The trailing gutter of another's letter, in rems: Copy, Reply, the two
/// thumbs and the time stand in it under the pointer, over no word of the letter.
pub(crate) const LETTER_TRAIL: f32 = 10.;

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

    #[test]
    fn content_width_reserves_gutters_before_capping_the_page() {
        assert_eq!(content_width(2496., 16., WIDE_WIDTH), 1280.);
        assert_eq!(content_width(1200., 16., READING_WIDTH), READING_WIDTH);
        assert_eq!(content_width(1200., 16., WIDE_WIDTH), 1168.);
        assert_eq!(content_width(783., 16., WIDE_WIDTH), 751.);
        assert_eq!(content_width(560., 20., READING_WIDTH), 520.);
        assert_eq!(content_width(0., 16., WIDE_WIDTH), 0.);
    }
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
            assert!(letter_trail_fits(40. * rem, rem));
            assert!(!letter_trail_fits(40. * rem - 1., rem));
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
        const { assert!(RADIUS_CONTROL < RADIUS_CARD) }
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

    /// The title keeps its room first, and the reason takes what is over.
    #[test]
    fn a_reason_has_more_of_its_row_only_where_the_title_has_its_room() {
        let most = |window: f32| flow_meta(pane_width(px(window), 16., true), 16.);
        let row = |window: f32| pane_width(px(window), 16., true) - 32.;
        assert_eq!(most(1280.), row(1280.) - 400.);
        assert_eq!(most(960.), row(960.) * 0.45);
        assert_eq!(most(WINDOW_MIN), row(WINDOW_MIN) * 0.45);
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
    }

    #[test]
    fn build_shares_the_pane_when_there_is_room_for_stage_details() {
        let wide = build_pane(px(1200.), 16., true);
        assert_eq!(wide, 836.);
        assert!(!build_floor(wide, 16.));
        assert_eq!(build_rail(wide, 16.), Some(wide / 3.));
        assert_eq!(build_rail(759., 16.), None);
        assert_eq!(build_rail(900., 20.), None);
        assert_eq!(build_rail(1600., 16.), Some(360.));
        // The column stands where the pane keeps more than its floor: not
        // at the window's 624, nor up to 924, and from 925 on. A larger
        // text widens the column and the floor with it.
        assert!(!build_column_fits(px(WINDOW_MIN), 16.) && !build_column_fits(px(924.), 16.));
        assert!(build_column_fits(px(925.), 16.) && build_column_fits(px(960.), 16.));
        assert_eq!(
            (build_column(px(1200.), 16.), build_column(px(1200.), 20.)),
            (300., 375.)
        );
        assert!(!build_column_fits(px(1139.), 20.) && build_column_fits(px(1140.), 20.));
        // Where it does not, nothing stands beside the pane, which has all
        // the rail leaves: at the window's minimum that is the floor, 560.
        let floor = build_pane(px(WINDOW_MIN), 16., false);
        assert_eq!(floor, 560.);
        assert!(build_floor(floor, 16.));
        assert!(!build_floor(build_pane(px(700.), 16., false), 16.));
        assert!(build_floor(700., 20.) && !build_floor(701., 20.));
        assert_eq!(build_rail(floor, 16.), None);
    }

    #[test]
    fn build_chat_shares_the_available_width_with_the_stage_editor() {
        for (window, expected) in [(1200., 300.), (1600., 352.), (1920., 400.)] {
            let width = build_column(px(window), 16.);
            assert_eq!(width, expected);
            assert_eq!(width + RAIL + build_pane(px(window), 16., true), window);
        }
    }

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
    }
}
