//! A session's pane as it stands between the frames of the yard's screen
//! stream. herdr sends the whole screen once and then only the cells that
//! changed, each run placed by a cursor move, so what a frame does not name
//! stands: that takes a grid of cells where a snapshot (`ansi.rs`) takes
//! lines. What it gives to draw is the same styled lines.
//!
//! The bytes are untrusted, as a snapshot's are: vte parses them, and what
//! herdr is not known to send is dropped, never shown and never run. The
//! screen it streams is wider and higher than any pane (400 by 120), so that
//! no pane is cut, and what no frame has reached is never drawn.

use crate::ansi::{Screen, Span, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use vte::{Params, Parser, Perform};

/// The most columns and rows a frame is taken at: the grid is allocated at
/// the size the yard says, and no pane comes near these.
const MOST_COLS: usize = 1000;
const MOST_ROWS: usize = 500;

/// The most bytes of one cell's text. The longest joined emoji are half of
/// it, and marks without end on one letter would grow it with each frame.
const MOST_TEXT: usize = 64;

/// One cell: the character that stands in it, however many code points it is
/// (none for a blank), and how. A wide character's right half is a cell of
/// its own with nothing in it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Cell {
    text: String,
    style: Style,
    wide: bool,
    half: bool,
}

impl Cell {
    /// Whether the cell draws anything: a character, or a ground or a line
    /// under a blank one.
    fn shows(&self) -> bool {
        !self.text.is_empty()
            || self.half
            || self.style.bg.is_some()
            || self.style.inverse
            || self.style.underline
    }
}

/// The screen, kept from frame to frame.
pub struct Grid {
    parser: Parser,
    cells: Cells,
}

impl Default for Grid {
    fn default() -> Grid {
        Grid {
            parser: Parser::new(),
            cells: Cells::default(),
        }
    }
}

impl Grid {
    /// Takes in a frame that draws the whole screen anew, `cols` by `rows`:
    /// the first of a stream, and any the yard sends whole after it.
    pub fn full(&mut self, cols: usize, rows: usize, bytes: &[u8]) {
        let (cols, rows) = (cols.min(MOST_COLS), rows.min(MOST_ROWS));
        self.parser = Parser::new();
        self.cells = Cells {
            cols,
            rows,
            cells: vec![Cell::default(); cols * rows],
            cursor_shown: true,
            reached: self.cells.reached,
            ..Cells::default()
        };
        self.frame(bytes);
    }

    /// Takes in a frame of the cells that changed since the one before.
    pub fn frame(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.cells, bytes);
        self.cells.reach();
    }

    /// The screen to draw: its lines as far as any frame has reached, so
    /// that it does not shrink and grow under its reader as a pane is
    /// cleared and written again, each cut after the last cell that shows.
    pub fn screen(&self) -> Screen {
        let (rows, width) = self.cells.reached;
        let rows = rows.min(self.cells.rows);
        Screen {
            lines: (0..rows).map(|row| self.cells.line(row)).collect(),
            width,
        }
    }
}

/// The cells and where the next is written, as vte's callbacks need them.
#[derive(Default)]
struct Cells {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
    /// Row and column, from 0. The column stands one past the last after a
    /// character there.
    cursor: (usize, usize),
    cursor_shown: bool,
    style: Style,
    /// The cell written last, which a mark or a joined character goes into;
    /// none once the cursor was moved.
    last: Option<(usize, usize)>,
    /// How many rows and columns anything was ever drawn in.
    reached: (usize, usize),
}

impl Cells {
    fn row(&self, row: usize) -> &[Cell] {
        &self.cells[row * self.cols..][..self.cols]
    }

    /// The cell the cursor stands on, where it is shown: the last of its row
    /// while it waits past the edge, and a wide character's first.
    fn cursor_cell(&self) -> Option<(usize, usize)> {
        if !self.cursor_shown || self.cells.is_empty() {
            return None;
        }
        let (row, col) = (self.cursor.0, self.cursor.1.min(self.cols - 1));
        Some((row, col - usize::from(self.row(row)[col].half && col > 0)))
    }

    /// Where the row ends: after its last cell that shows, or the cursor.
    fn end(&self, row: usize) -> usize {
        let drawn = self.row(row).iter().rposition(Cell::shows);
        let cursor = (self.cursor_cell())
            .filter(|(at, _)| *at == row)
            .map(|(_, col)| col);
        drawn.max(cursor).map_or(0, |col| col + 1)
    }

    fn reach(&mut self) {
        for row in 0..self.rows {
            let end = self.end(row);
            if end > 0 {
                self.reached.0 = self.reached.0.max(row + 1);
                self.reached.1 = self.reached.1.max(end);
            }
        }
    }

    /// The row as spans of one style each, blanks as spaces.
    fn line(&self, row: usize) -> Vec<Span> {
        let cursor = self.cursor_cell();
        let mut spans: Vec<Span> = Vec::new();
        for (col, cell) in self.row(row)[..self.end(row)].iter().enumerate() {
            if cell.half {
                continue;
            }
            let text = match cell.text.as_str() {
                "" => " ",
                text => text,
            };
            let style = Style {
                cursor: cursor == Some((row, col)),
                ..cell.style
            };
            match spans.last_mut() {
                Some(span) if span.style == style => span.text.push_str(text),
                _ => spans.push(Span {
                    text: text.to_string(),
                    style,
                }),
            }
        }
        spans
    }

    /// The cell `c` joins, where it belongs to the character written last: a
    /// mark, what a joiner joins, or the second letter of a flag.
    fn joins(&self, c: char) -> Option<(usize, usize)> {
        let (row, col) = self.last?;
        let text = &self.row(row)[col].text;
        let letter = |c: char| ('\u{1f1e6}'..='\u{1f1ff}').contains(&c);
        let joined = c.width() == Some(0)
            || text.ends_with('\u{200d}')
            || (letter(c) && text.chars().count() == 1 && text.chars().all(letter));
        joined.then_some((row, col))
    }

    /// Blanks the cell, and the other half of a wide character it was in.
    fn blank(&mut self, row: usize, col: usize) {
        let at = row * self.cols + col;
        if self.cells[at].half && col > 0 {
            self.cells[at - 1] = Cell::default();
        }
        if self.cells[at].wide && col + 1 < self.cols {
            self.cells[at + 1] = Cell::default();
        }
        self.cells[at] = Cell::default();
    }

    /// Stands `text` at the cell, over two where it is wide.
    fn put(&mut self, row: usize, col: usize, text: String) {
        let wide = text.width() > 1 && col + 1 < self.cols;
        self.blank(row, col);
        if wide {
            self.blank(row, col + 1);
        }
        let at = row * self.cols + col;
        let style = self.style;
        self.cells[at] = Cell {
            text: if text == " " { String::new() } else { text },
            style,
            wide,
            half: false,
        };
        if wide {
            self.cells[at + 1] = Cell {
                style,
                half: true,
                ..Cell::default()
            };
        }
        self.last = Some((row, col));
        self.cursor = (row, col + 1 + usize::from(wide));
    }
}

impl Perform for Cells {
    fn print(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        if let Some((row, col)) = self.joins(c) {
            let mut text = self.row(row)[col].text.clone();
            if text.len() + c.len_utf8() <= MOST_TEXT {
                text.push(c);
                self.put(row, col, text);
            }
            return;
        }
        let (row, col) = self.cursor;
        // herdr places every run inside the screen: nothing wraps.
        if row < self.rows && col < self.cols {
            self.put(row, col, c.to_string());
        }
    }

    fn csi_dispatch(&mut self, params: &Params, between: &[u8], ignore: bool, action: char) {
        self.last = None;
        if ignore {
            return;
        }
        let n = |at: usize| params.iter().nth(at).map_or(0, |group| group[0]);
        match (between, action, n(0)) {
            ([], 'H', _) => {
                let to = |n: u16, most: usize| {
                    (usize::from(n).saturating_sub(1)).min(most.saturating_sub(1))
                };
                self.cursor = (to(n(0), self.rows), to(n(1), self.cols));
            }
            ([], 'm', _) => self.style.sgr(params),
            ([], 'J', 2) => self.cells.fill(Cell::default()),
            ([b'?'], 'h' | 'l', 25) => self.cursor_shown = action == 'h',
            // Any other, the marks around a frame among them: a frame is
            // taken in whole anyway.
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ansi::Color;

    fn fed(frames: &[&str]) -> Grid {
        let mut grid = Grid::default();
        grid.full(20, 3, frames[0].as_bytes());
        for frame in &frames[1..] {
            grid.frame(frame.as_bytes());
        }
        grid
    }

    /// The text of `row`, without the blanks at its end.
    fn text(grid: &Grid, row: usize) -> String {
        grid.screen().plain()[row].trim_end().to_string()
    }

    #[test]
    fn a_frame_changes_only_the_cells_it_names() {
        // The frames of a typed `echo hi` and a Backspace, as herdr sent them.
        let grid = fed(&[
            "\x1b[?2026h\x1b[?25l\x1b]8;;\x1b\\\x1b[2J\x1b[1;1H\x1b[0;39;49msh-3.2$\x1b[?25h\x1b[?2026l",
            "\x1b[1;9H\x1b[0;39;49mecho\x1b[1;14Hhi\x1b[1;16H",
            "\x1b[1;15H \x1b[1;15H",
        ]);
        assert_eq!(text(&grid, 0), "sh-3.2$ echo h");
        // The cursor is a span of its own, on the blank it stands on.
        let screen = grid.screen();
        let last = screen.lines[0].last().unwrap();
        assert_eq!((last.text.as_str(), last.style.cursor), (" ", true));
        // What no frame reached is not drawn.
        assert_eq!((screen.lines.len(), screen.width), (1, 16));
        // A hidden cursor is not drawn, nor the blank it stood on.
        let mut grid = grid;
        grid.frame(b"\x1b[?25l");
        assert_eq!(grid.screen().plain(), ["sh-3.2$ echo h"]);
    }

    #[test]
    fn wide_and_joined_characters_take_their_cells() {
        // As herdr sent them: it places the cursor after each.
        let grid = fed(&[
            "\x1b[1;1Ha漢\x1b[1;4H字\x1b[1;6Hb\x1b[1;8H👩\u{200d}💻\x1b[1;10Hx\x1b[1;12He\u{301}\x1b[1;13Hz",
            "\x1b[2;1H❤\u{fe0f}\x1b[2;3Hy\x1b[2;5H🇩🇪\x1b[2;7Hw\x1b[3;1H",
        ]);
        assert_eq!(text(&grid, 0), "a漢字b 👩\u{200d}💻x e\u{301}z");
        assert_eq!(text(&grid, 1), "❤\u{fe0f}y 🇩🇪w");
        // Two halves are one character, and the width counts both: the last
        // letter is the thirteenth cell, and the cursor stood after it.
        assert_eq!(grid.screen().width, 14);
    }

    #[test]
    fn half_of_a_wide_character_written_over_takes_the_other_half_too() {
        assert_eq!(text(&fed(&["\x1b[1;1H漢", "\x1b[1;2Hx"]), 0), " x");
        assert_eq!(text(&fed(&["\x1b[1;1H漢z", "\x1b[1;1Hx"]), 0), "x z");
    }

    /// A pane that clears itself is as high and wide to its reader as it was,
    /// and one drawn whole anew within the stream too.
    #[test]
    fn a_screen_does_not_shrink() {
        let mut grid = fed(&["\x1b[1;1Hone\x1b[3;1Hthree", "\x1b[2J\x1b[1;1H"]);
        assert_eq!((grid.screen().lines.len(), grid.screen().width), (3, 6));
        grid.full(20, 3, b"\x1b[1;1Hx");
        assert_eq!((grid.screen().lines.len(), grid.screen().width), (3, 6));
        assert_eq!(text(&grid, 0), "x");
        // One of fewer rows has no more than it says.
        grid.full(20, 2, b"");
        assert_eq!(grid.screen().lines.len(), 2);
    }

    #[test]
    fn styles_are_a_snapshot_s_and_what_is_not_known_is_dropped() {
        let grid = fed(&[
            "\x1b[?25l\x1b[0;1;4:3;9;38;5;1;48;2;1;2;3mc\x1b[5 q\x1b]8;;http://x\x1b\\\x1b[3S\x1b[0m\x1b[1;5H\x1b[7m \x1b[0m",
        ]);
        let line = &grid.screen().lines[0];
        assert_eq!(line.len(), 3, "{line:?}");
        let style = line[0].style;
        assert!(style.bold && style.underline && !style.cursor);
        assert_eq!(style.fg, Some(Color::Ansi(1)));
        assert_eq!(style.bg, Some(Color::Rgb(1, 2, 3)));
        // A blank with a ground of its own is drawn.
        assert_eq!((line[2].text.as_str(), line[2].style.inverse), (" ", true));
    }

    /// The frames recorded of real panes (each a stream's lines as the yard
    /// says them, the first the pane whole) leave the screen that herdr's own
    /// read of the pane gave at the same moment, as a snapshot draws it: the
    /// same characters in the same styles, but for the cursor, which a read
    /// does not say, and blanks at a line's end. Two more are herdr's. Its
    /// frames say reversed text in the colours it comes to, with black on
    /// white for the pane's own, where its read says that it is reversed. And
    /// its read goes on in the ground of the character before over cells that
    /// nothing was written to (a program that moved the cursor past them),
    /// where its frames say that they have none.
    #[test]
    fn recorded_panes_stand_as_herdr_reads_them() {
        /// Each line's characters with their styles, without what draws
        /// nothing at its end, and without the empty lines at the foot.
        fn drawn(screen: &Screen) -> Vec<Vec<(char, Style)>> {
            let mut lines: Vec<Vec<(char, Style)>> = Vec::new();
            for line in &screen.lines {
                let mut cells: Vec<(char, Style)> = Vec::new();
                for span in line {
                    let mut style = Style {
                        cursor: false,
                        ..span.style
                    };
                    if style.inverse {
                        style = Style {
                            inverse: false,
                            fg: Some(style.bg.unwrap_or(Color::Rgb(0, 0, 0))),
                            bg: Some(style.fg.unwrap_or(Color::Rgb(255, 255, 255))),
                            ..style
                        };
                    }
                    cells.extend(span.text.chars().map(|c| (c, style)));
                }
                let shows =
                    |(c, style): &(char, Style)| *c != ' ' || style.bg.is_some() || style.underline;
                let end = cells.iter().rposition(shows).map_or(0, |at| at + 1);
                cells.truncate(end);
                // A blank has no colour of its own to see.
                for (c, style) in &mut cells {
                    if *c == ' ' && !style.underline {
                        *style = Style {
                            bg: style.bg,
                            ..Style::default()
                        };
                    }
                }
                lines.push(cells);
            }
            while lines.last().is_some_and(Vec::is_empty) {
                lines.pop();
            }
            lines
        }
        for (name, frames, read) in [
            (
                "Claude Code",
                include_str!("fixtures/pane-claude.jsonl"),
                include_str!("fixtures/pane-claude.ansi"),
            ),
            (
                "Muse",
                include_str!("fixtures/pane-muse.jsonl"),
                include_str!("fixtures/pane-muse.ansi"),
            ),
            (
                "vi",
                include_str!("fixtures/pane-vi.jsonl"),
                include_str!("fixtures/pane-vi.ansi"),
            ),
            (
                "top",
                include_str!("fixtures/pane-top.jsonl"),
                include_str!("fixtures/pane-top.ansi"),
            ),
        ] {
            let mut grid = Grid::default();
            let mut changes = 0;
            for line in frames.lines() {
                let line: crate::api::ScreenLine = serde_json::from_str(line).unwrap();
                let bytes = line.frame().unwrap();
                if line.full {
                    grid.full(line.cols, line.rows, &bytes);
                } else {
                    grid.frame(&bytes);
                    changes += 1;
                }
            }
            assert!(changes > 5, "{name}: {changes}");
            let (stands, wants) = (drawn(&grid.screen()), drawn(&crate::ansi::parse(read)));
            for (row, (stands, wants)) in stands.iter().zip(&wants).enumerate() {
                let mut wants = wants.clone();
                // From the end, so that each is held against the one before
                // it as the read has it.
                for at in (1..wants.len().min(stands.len())).rev() {
                    let bare = stands[at] == (' ', Style::default());
                    if bare && wants[at].0 == ' ' && wants[at].1.bg == wants[at - 1].1.bg {
                        wants[at].1 = Style::default();
                    }
                }
                assert_eq!(stands, &wants, "{name}, row {row}");
            }
            assert_eq!(stands.len(), wants.len(), "{name}");
        }
    }

    /// Whatever size a frame says and whatever it writes, the grid stays
    /// within its bounds.
    #[test]
    fn a_frame_beyond_all_bounds_is_kept_in_them() {
        let mut grid = Grid::default();
        // Before any size is said there is nowhere to write.
        grid.frame(b"\x1b[9;9Hx\x1b[2J");
        assert!(grid.screen().lines.is_empty());
        grid.full(usize::MAX, usize::MAX, b"\x1b[65535;65535Hxyz");
        let screen = grid.screen();
        assert_eq!((screen.lines.len(), screen.width), (MOST_ROWS, MOST_COLS));
        grid.full(4, 1, format!("a{}", "\u{301}".repeat(1000)).as_bytes());
        assert!(text(&grid, 0).len() <= MOST_TEXT);
        // A wide character with one cell left takes that one.
        grid.full(4, 1, "\x1b[1;4H漢".as_bytes());
        assert_eq!(text(&grid, 0), "   漢");
    }
}
