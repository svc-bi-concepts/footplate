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

/// The most of the thread's column the person's own bubble takes: a long
/// letter wraps there, and what is left at its side still tells whose it is.
pub(crate) const BUBBLE_SHARE: f32 = 0.88;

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

/// The least margin of an image that steps to others, in pixels: the button
/// at each side and the count and Save over it stand clear of the picture,
/// whose own colours could hide them.
pub(crate) const IMAGE_STEP_MARGIN: f32 = 56.;

/// The side of an attachment of the draft, above the line, in rems: its
/// name stands in it where it is no image, so it goes with the text size.
pub(crate) const ATTACHMENT: f32 = 3.5;

/// How wide the Voice section's labels stand before their fields, in rems:
/// the longest of them (`microphone`) whole, and every field after it at one
/// place. In rems because the words in it are.
pub(crate) const VOICE_LABEL: f32 = 6.;

/// How wide the Notifications section's kinds stand before their sounds, in
/// rems: the box and the words of the longest of them (`the yard's notices`)
/// whole, and every sound after it at one place.
pub(crate) const NOTIFY_KIND: f32 = 11.;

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

/// The reading pane's width after the list takes its capped width.
pub(crate) fn pane_width(window: Pixels, rem: f32) -> f32 {
    pane_width_at(LIST, window, rem)
}

/// The pane's width beside a list column `list` pixels wide at the usual
/// text size ([`LIST`], or [`AGENTS_LIST`] for the Agents view), capped as
/// the list is.
pub(crate) fn pane_width_at(list: f32, window: Pixels, rem: f32) -> f32 {
    let list = (list * rem / 16.).min(list_cap(window, rem));
    f32::from(window) - RAIL - list
}

/// The least pane the Providers entry's bands stand on one line in, in
/// rems: the pane's sides (24 pixels each), the band's padding (12 each),
/// its cells (the frame's lamp, name, windows and harness) and the right
/// end. A narrower pane lets the name and the windows take what the line
/// leaves, and each band wraps, as the window's floor leaves it; at 1280
/// the pane is 996, and holds them (at 1200 it is 916, which held them
/// until a window's cell took room for `used up`, footplate-4ffe).
pub(crate) const LEDGER_LEAST: f32 = 3. + 1.5 + providers::BAND_CELLS + providers::END_LEAST;

/// Whether a pane `pane` pixels wide, at a rem of `rem` pixels, holds the
/// providers' bands on one line ([`LEDGER_LEAST`]).
pub(crate) fn ledger_fits(pane: f32, rem: f32) -> bool {
    pane >= LEDGER_LEAST * rem
}

/// A list row's lamp, in pixels: the dot before a row's title that says
/// whose turn it is, as the crew's rows have it, and the gap after it,
/// which the lines under the title are indented by so they stand under
/// its first letter.
pub(crate) const ROW_LAMP: f32 = 8.;
pub(crate) const ROW_LAMP_GAP: f32 = 8.;

/// Left indent of a sub-row nested under a `row_shell` entry in a list
/// column, in pixels: Routing's stages under "Routing" and Decide's depots
/// under "Waiting".
pub(crate) const SUB_ROW_INDENT: f32 = 22.;

/// Vertical offset of a [`ROW_LAMP`] beside a top-aligned [`TYPE_LABEL`]
/// line, in pixels, so the dot sits centred against the first line of text.
pub(crate) const LAMP_LINE_OFFSET: f32 = 5.;

/// A dealt with row's outcome mark in pixels: Lucide's glyph, at a size
/// that sits in the lamp's room with a gap before the title.
pub(crate) const ROW_MARK: f32 = 12.;

/// An outcome's mark beside a line of body text, in pixels: an answered
/// card's in a conversation, and the done toast's.
pub(crate) const LINE_MARK: f32 = 16.;

/// A lever's measures, in pixels where the frame stands fixed and rems
/// where its words do: the key plate's least height is the control's
/// (32, the tokens' `--control-h`), its radius the control's (6), the
/// card's the card's (8). A lever row is one option of an ask card: its
/// plate, its label and its consequence, outlined where it stands
/// chosen or recommended, never filled (the one-fill rule: a card's
/// only fill is its Answer or Approve button). A card's moves are one
/// row of buttons with key chips, at the control's height and radius.
pub(crate) const LEVER_H: f32 = 32.;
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
/// minimum beside [`WINDOW_MIN`]: under a Mac's title bar it holds the
/// rail's chip, six tiles drawn tight ([`rail_tight`]) and the foot, and
/// leaves a card its question and its answer row. The tests of the
/// narrowest window read this number too.
pub(crate) const WINDOW_MIN_H: f32 = 418.;

/// Whether the rail draws its `tiles` tight, 2 pixels apart and with less
/// room in them and at the foot, in a window `height` high with the rail
/// starting `top` under its edge: where the usual ones, 51 high and 4 apart
/// between 8 of padding, do not all fit over the foot. Past what the tight
/// ones hold, the tiles scroll.
pub(crate) fn rail_tight(height: f32, top: f32, tiles: usize, feedback: bool) -> bool {
    let chip = 8. + 40.;
    let foot = 8. + 40. + 12. + if feedback { 24. } else { 0. };
    let usual = 16. + 55. * tiles as f32 - 4.;
    height - top - chip - foot < usual
}

/// A rail tile's width in pixels: the glyph with its label under it, in
/// the rail with its padding on both sides, 6 + 52 + 6.
pub(crate) const RAIL_TILE: f32 = 52.;

/// A rail label's size in pixels, fixed with its tile.
pub(crate) const RAIL_LABEL: f32 = 10.;

/// The dot a list or a menu row carries at its right end where something
/// behind it needs the person, in pixels.
pub(crate) const RAIL_DOT: f32 = 6.;

/// How far in from the list's left edge a head's first item stands where
/// the content reaches up into the title bar, in pixels: the list starts
/// at the rail's edge, and the traffic lights run 5 pixels past it, so the
/// item begins where [`titlebar::CLEAR`] says, from the window's left. In
/// pixels as the lights are, whatever the text.
pub(crate) const HEAD_INSET: f32 = titlebar::CLEAR - RAIL;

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

/// The editor's vertical track, with a small insertion button in each gap.
pub(crate) const BUILD_DISC: f32 = 36.;
pub(crate) const BUILD_STAGE_GAP: f32 = 48.;
pub(crate) const BUILD_PLUS: f32 = 22.;
pub(crate) const BUILD_PLUS_HALO: f32 = 3.;

/// A flow's pane in Build at its narrowest, in pixels at the usual text
/// size: what the window's minimum leaves it, 560, with neither the list
/// nor the column beside it. The drawing's floor is this pane.
pub(crate) const BUILD_PANE: f32 = WINDOW_MIN - RAIL;

/// Let the Yardmaster conversation grow on wide screens. The minimum
/// preserves the existing threshold for showing the conversation.
pub(crate) fn build_column(window: Pixels, rem: f32) -> f32 {
    let scale = (rem / 16.).max(1.);
    (f32::from(window) * 0.22)
        .round()
        .clamp(300. * scale, 400. * scale)
}

/// Whether the window `window` pixels wide holds the yardmaster's column
/// beside a flow in Build: the pane keeps more than its floor. Where it does
/// not the column is not drawn, and nothing takes the list's place, since
/// the line needs the width: at the window's 624 the pane has all 560, and
/// the rail's Chat opens the same conversation. `rem` is the window's rem in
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

/// Reserve room for a stage name and the selected stage’s details.
/// With less room, the stage opens as a page with a back button.
pub(crate) fn build_rail(pane: f32, rem: f32) -> Option<f32> {
    let scale = (rem / 16.).max(1.);
    (pane >= 760. * scale).then(|| (pane / 3.).clamp(260. * scale, 360. * scale))
}

/// Side margins of the sheets over Build on wide screens.
pub(crate) const BUILD_MARGIN: f32 = 40.;

/// The width at the most of a sheet over Build's pane.
pub(crate) const BUILD_SHEET_WIDE: f32 = 756.;

/// Whether a window `high` pixels high is too low for a review in Build whose
/// changes scroll between the words over them and the buttons: the heads over
/// the sheet, its words, its name typed back and its buttons take about 480 at
/// the usual text size, and under 160 more the changes are not to be read.
pub(crate) fn build_review_low(high: f32, rem: f32) -> bool {
    high < 640. * (rem / 16.).max(1.)
}

/// The insertion form’s stage type choices wrap on a narrow page.
pub(crate) const BUILD_TILE_WIDE: f32 = 96.;
pub(crate) const BUILD_TILE_LEAST: f32 = 64.;
pub(crate) const BUILD_TILE_HIGH: f32 = 64.;

/// How many lines of a text the panel reads in place before it folds the
/// rest behind "Show the whole file". The drawer folds at 30.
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

/// The narrowest and the widest the yard's menu stands, in rems: 320 and
/// 480 at the usual text size, between which it is as wide as its longest
/// row. The widest holds a row with its count, its key and its check whole,
/// its name and its address giving way. Where the window's width less the
/// rail is narrower still, the menu is capped at that.
///
/// The test beside the switcher's rows holds every key inside at the usual
/// size and the largest.
pub(crate) const SWITCHER_MIN: f32 = 20.;
pub(crate) const SWITCHER_MAX: f32 = 30.;

/// Width of the depot's Elsewhere cards at the usual text size.
pub(crate) const LINE_COLUMN: f32 = 176.;

/// The departures board's columns in pixels at the usual text size,
/// drawn once: the expected arrival in mono, the bead's title with its
/// headcode, the platform, the line, and the remark. Drawn through
/// [`grown`], so each stands its width at the usual size and grows with
/// the text above it. Past the pane's edge the board scrolls sideways;
/// the panel fits instead. The line holds this yard's longest depot
/// names: 88 cut `yardr-hosted` even at the usual size, so 92.
pub(crate) const BOARD_EXPECTED: f32 = 80.;
pub(crate) const BOARD_BEAD: f32 = 280.;
pub(crate) const BOARD_PLATFORM: f32 = 120.;
pub(crate) const BOARD_LINE: f32 = 92.;
pub(crate) const BOARD_REMARK: f32 = 220.;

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

/// Whether the window `window` pixels wide holds a context drawer
/// beside the reading pane: the pane keeps at least the drawer's own
/// width past it, as with the bead drawer. Where it does not, the
/// drawer stands over the pane's right instead: at 960 the pane is 544
/// and the drawer stands over it, at 1440 it stands beside it. `rem`
/// is the window's rem in pixels.
pub(crate) fn context_beside(window: Pixels, rem: f32) -> bool {
    let drawer = CONTEXT_WIDTH.max(CONTEXT_WIDTH / 16. * rem);
    let list = (LIST * rem / 16.).min((f32::from(window) - RAIL - 290. * rem / 16.).max(0.));
    f32::from(window) - RAIL - list - drawer >= drawer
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

/// Maximum content widths in logical pixels, measured inside the gutters.
/// Lines and other canvases use their entire pane without a cap.
pub(crate) const READING_WIDTH: f32 = 880.;
pub(crate) const WIDE_WIDTH: f32 = 1280.;
/// Minimum space on each side of centred content, in rems.
pub(crate) const PAGE_GUTTER: f32 = 1.;

/// Use the same limits when sizing columns and measuring the text inside them.
/// The pane excludes the rail and any docked sidebars.
pub(crate) fn content_width(pane: f32, rem: f32, limit: f32) -> f32 {
    (pane - 2. * PAGE_GUTTER * rem).clamp(0., limit)
}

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

/// How far a letter's body stands in from the reading column's left,
/// in rems: past the head's clock, so the clock's place is a gutter
/// the letter's own time stands in while the pointer is on it. The
/// clock says five characters at the text size; 3.5 rems clears the
/// widest of them with room past it, and the words stand roughly
/// under the sender's name. In rems because the clock in it is: a
/// gutter in pixels cut the time at the larger text sizes.
pub(crate) const LETTER_GUTTER: f32 = 3.5;

/// The row of a letter's actions under it, in pixels: its room kept whether
/// it shows or not, so that nothing moves as the pointer comes and goes.
pub(crate) const LETTER_ACTIONS: f32 = 26.;

/// A thread picture's maximum frame, in pixels: the board's 156 by 96,
/// shrinking to its column while keeping the ratio, with the control's
/// radius and strong border, the image scaled inside it.
pub(crate) const THREAD_PIC_W: f32 = 156.;
pub(crate) const THREAD_PIC_H: f32 = 96.;

/// An ask's file side by side with others (a context picture or text, an
/// option's tile), in pixels: each takes its share of the card's width and
/// no less than `ASK_TILE_MIN`, so that a pane too narrow for two stands
/// them one to a row. A picture stands in a frame `ASK_PIC_H` high, the
/// image scaled inside it, and a text in a box no higher than
/// `ASK_TEXT_H`, which scrolls past it. A note's words in the activity feed
/// ask for `ASK_TILE_MIN` too, where its pictures stand beside them: with
/// less left, the pictures go under the words.
pub(crate) const ASK_TILE_MIN: f32 = 200.;
pub(crate) const ASK_PIC_H: f32 = 160.;
pub(crate) const ASK_TEXT_H: f32 = 240.;

/// An ask's film: the shape of its box, which takes the width it stands in,
/// the most of the window's height the box takes, and the side of the round
/// button in its middle, in pixels.
pub(crate) const ASK_FILM_SHAPE: f32 = 16. / 9.;
pub(crate) const ASK_FILM_SHARE: f32 = 0.6;
pub(crate) const ASK_FILM_PLAY: f32 = 64.;

/// The bar under a film that plays, its buttons, and the line that says where
/// the film is with the knob on it, in pixels.
pub(crate) const FILM_BAR: f32 = 40.;
pub(crate) const FILM_CONTROL: f32 = 32.;
pub(crate) const FILM_LINE: f32 = 4.;
pub(crate) const FILM_KNOB: f32 = 12.;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_width_reserves_gutters_before_capping_the_page() {
        assert_eq!(content_width(2496., 16., WIDE_WIDTH), 1280.);
        assert_eq!(content_width(1200., 16., READING_WIDTH), 880.);
        assert_eq!(content_width(1200., 16., WIDE_WIDTH), 1168.);
        assert_eq!(content_width(783., 16., WIDE_WIDTH), 751.);
        assert_eq!(content_width(560., 20., READING_WIDTH), 520.);
        assert_eq!(content_width(0., 16., WIDE_WIDTH), 0.);
    }

    #[test]
    fn flow_pane_width_tracks_the_list_cap() {
        assert_eq!(list_cap(px(624.), 16.), 270.);
        assert_eq!(pane_width(px(624.), 16.), 290.);
        assert_eq!(pane_width(px(960.), 16.), 608.);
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
            agents(1200., 16.) - pane_width(px(1200.), 16.),
            LIST - AGENTS_LIST
        );
    }

    #[test]
    fn a_context_drawer_stands_beside_a_wide_pane_and_over_a_narrow_one() {
        assert!(context_beside(px(1440.), 16.));
        assert!(!context_beside(px(960.), 16.));
        assert!(!context_beside(px(624.), 16.));
    }

    #[test]
    fn narrow_panes_yield_chips_and_drop_sliver_lines() {
        // Arrivals at 624: the head's chip leaves too little room for a
        // flow name, so it yields; at 960 it stands; a short name that
        // fits whole keeps its chip even in tighter space.
        assert!(!panel_head_chip_fits(
            pane_width(px(624.), 16.),
            16.,
            "default".len(),
            "store".len(),
            "2 wait on you".len(),
            "· 2 backlog".chars().count(),
        ));
        assert!(panel_head_chip_fits(
            pane_width(px(960.), 16.),
            16.,
            "default".len(),
            "store".len(),
            "2 wait on you".len(),
            "· 2 backlog".chars().count(),
        ));
        assert!(!panel_head_chip_fits(
            pane_width(px(960.), 16.),
            16.,
            "default".len(),
            0,
            "2 wait on you".len(),
            "· 2 backlog".chars().count(),
        ));
        assert!(panel_head_chip_fits(
            pane_width(px(624.), 16.),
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
