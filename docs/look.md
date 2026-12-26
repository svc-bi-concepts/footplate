# The look

What the window is drawn with: its palette, its type scale, its spacing
and the row and card patterns every screen builds against. The values
here are the built ones, read from `src/theme.rs`,
`src/window/metrics.rs`, the shared pieces of `src/window/ui.rs` and the
drawing code they name; the mockups in yardr-design are the direction,
never the source of a number. Part of footplate's manual; the
[README](../README.md) is the front door.

## Palette

Fifteen tokens, the design system's whole (`tokens/colors.css` in
yardr-design), in a dark and a light look, and beside them only the steps
named under the table. The window's look is `Look::Auto` (the desktop's, as
it changes), `Look::Light` or `Look::Dark`; the palette for it is
`Palette::of`. No screen names a colour of its own, and none is added here:
what wants to be told apart is told by its place, its shape or its words.

| Token | Dark | Light | Stands for |
| --- | --- | --- | --- |
| ground | `#161718` | `#F7F7F6` | the pane, and a page that fills the window |
| side | `#101112` | `#EDEDEB` | the rail and the list column, one ground |
| raised | `#1C1D1F` | `#FFFFFF` | a group of rows, a card inside a pane, the composer, a plain button, what floats |
| line | `#27282B` | `#E2E2DF` | hairlines: under a head, between rows, round a group and round what floats; a row under the pointer except on a Mac |
| strong | `#333538` | `#CFCFCB` | a control's edge, a field's border, a plain button while it is pressed; the track of a ring or a bar |
| open | `#2A2B2E` | `#E2E2DF` | the chosen row, filled; a row while it is pressed; the person's own message |
| text | `#E3E5E8` | `#22242A` | the primary text |
| faint | `#ABADB0` | `#5B5E64` | quiet words: a second line, a caption, a count, a time; the providers' rings and bars |
| accent | `#D3602F` | `#D3602F` | what waits on the person reading, a dot; where the keys are |
| on accent | `#161718` | `#161718` | text on the accent |
| button | `#B54E22` | `#B54E22` | the one filled button's fill, white on it |
| text accent | `#E2794A` | `#8F3C19` | yard-rust text at contrast: how many wait for you |
| ok | `#4CC38A` | `#1F9A60` | a mark and no word: what runs, a line put in, an approval |
| link | `#7AA2F7` | `#1A56C8` | what leaves the window or opens an address or a file, and bead ids |
| peer | `#B693F5` | `#6440B8` | a linked name's peer suffix (`@airy`) |

Red (`warn`, `#E5675A` dark, `#B3382C` light) is what failed, a refusal, a
line taken out and a word that removes something. The palette carries four
more that upstream's has and the table does not name: the grey of what answers
no press (`disabled`, `#808286` dark, `#8E9196` light), the accent under
selected text (`selection`, at 33% and 25%), the ground under code (`code`,
white at 8%, black at 6%) and the shadow of what floats (`shadow`). Build has
two mixes of the tokens (`Palette::curve`, `Palette::picked`), and a session's
screen and a picture full size stand on black at 80%.

The accent has four jobs and no other: the one filled button of a view,
at its deeper step (`button`, under the pointer `#C0552A`, pressed
`#8F3C19`); what is on inside a control (a switch, the number of the
picked option); where the keyboard is (the focus ring, the bar of the row
the keys act on, the stage picked in Build, the place a file would land
in); and the dot or the words that say a thing waits on the person. A
button and a state never share a fill.

A state is told by a shape and only then by a colour (`MarkShape`,
`status_mark` in `src/window/ui.rs`): a filled dot is what runs, in `ok`,
or what waits on the person, in the accent; a ring in `disabled` is what
is off, paused or idle; a triangle in `warn` is a fault. Its words stand
in `text` or `faint` beside it. No word of consent, cost or weight is in
red: red is for what failed and for the word of an act that takes
something away.

The providers' rings are drawn alike, in `faint` over a track in `strong`, and
so are their bars in the panel: a ring is told by its place, and under the
pointer the tip has a row for each from the outermost in, which begins with
that place (`Outer: `, `Middle: `, `Inner: `). A place keeps its provider: the
first three of the yard's order have their own, and one that comes in from
after them takes that of the one it leaves out (`usage_meters`). A window that
is used up is in `warn`, and its ring is closed. Numbers that are kept since a
newer read failed have their ring and their bars at 45% of that colour, as the
rings of a yard that is away are, and their percent in `faint`; the words beside
them say `kept` and how old they are.

`hover` is a row's ground under the pointer, in the colour of `line`, and the
ground of nothing at rest. A Mac shows nothing on a row under the pointer, so
there it is clear (`Palette::on`); what has a ground of its own takes it by
`veiled`, which leaves that ground on a Mac. A press shows on every system: a
row stands on `open` while it is pressed. The chosen row keeps its fill under
the pointer (`Palette::under_pointer`). In the light look `line` and `open`
are one colour, so a row under the pointer looks as the chosen one does until
the pointer leaves it. The lit row of what floats, the one
Return takes, is filled as a chosen row is.

A window that stands behind another one is drawn by `Palette::behind`: the
filled button takes `strong` with `text` on it, and the selection `faint` at
its own strength. All else keeps its colour, since what the dots, the counts
and the marks tell is told there too.

The tokens' green, rust and disabled grey fall short of 3 to 1 on the deeper
grounds of the light look. None of them says anything by itself: a word or a
number beside it does. The tests of `src/theme.rs` name each such ground.

## Type scale

The design tokens' roles (`tokens/typography.css`), at the window's
one rem, so the text setting scales every role together. The sizes are at
the usual 16-pixel rem; the constants are `TYPE_QUESTION`, `TYPE_TITLE`,
`TYPE_SECTION`, `TYPE_LABEL`, `TYPE_BODY`, `TYPE_READ`, `TYPE_META` and
`TYPE_CODE` in `src/theme.rs`.

| Role | Size | Weight | Stands for |
| --- | --- | --- | --- |
| question | 22 | semibold | the open card's question, a parked bead's title, the title of a page that stands alone |
| title | 15 | semibold | a pane's head, a sheet's title, a question under a letter |
| section | 13 | semibold | the head of a stage, of a text in Build's panel |
| label | 13 | regular | a row's name, a button's words, an option's label |
| body | 13 | regular | sentences: help that must be read, a cost, a refusal |
| read | 14 | regular | prose: a message, a card's context, a bead's text |
| meta | 11 | regular | the second line of a row, a caption, a count, a time |
| code | 12 | mono | commands, files, models, and a bead's short id |

What a person agrees to, pays or is refused is in the body role at the
least, never in meta: a consent, what an approval runs, what it weighs, a
failure. What stands in meta can be missed without harm. A question's
line is 28 at its 22 and a second line's 16 at its 11 (`LINE_QUESTION`,
`LINE_META`); prose stands at 1.5 of its size and the rest at 1.4
(`select::LEADING`). Medium weight stands on a name that heads its row's
other words: a group's, a provider's, a list entry's in the Yard view.

The mono face is the first face in `MONO` (`src/select.rs`) that the
machine has (Menlo first, Courier New last), picked by `select::mono`; no
other face is set anywhere. It is for what is typed or copied as it
stands: a command, a file, a model, an id. The name of a group, a provider
or a route is in the window's own face. It is set at the question's size
for the value of a code card (a sign-in code or a link's address), for the first run's
login code and for the one that connects the yard to its edge, the text the person
reads off the window and types or pastes on another page: the mono face at the code role
would be small for that, and the question's size is the scale's large one.

The rail's labels are 11 pixels at the usual text size and grow with it
to 13 at the most (`rail_label`), as far as the rail's fixed width holds
the longest of them.

## Spacing and measures

Fixed in pixels where the frame stands fixed, in rems where the words
in it set the size (`src/window/metrics.rs`). Gaps and paddings inside
a view are gpui's spacing scale (the kit's), in rems; heights, widths
and the frame stay in pixels.

- A first launch opens the window at 1280×800 (`OPEN_W`, `OPEN_H`), or
  what the display shows less 24 at each edge; after it the window opens
  where it was left. Its floor is 624×418 (`WINDOW_MIN`, `WINDOW_MIN_H`):
  the rail and the 560 a list and a pane have between them, and the top
  line over eight of the rail's tiles at their lowest.
- The top line is 44 high over the rail, the list and the pane alike
  (`PANE_HEAD`), with one hairline under it. On a Mac the traffic lights
  stand in its middle.
- The rail is 64 wide. A tile is 52 high (`RAIL_TILE_H`), a 20 glyph over
  its label, and its fill stands in from it by 6 and 2. In a window too low
  for them all a tile is 44 (`RAIL_TILE_LOW`), and none has to be scrolled to. The dot at a
  glyph's corner is 6 (`RAIL_DOT`).
- The list is 288 wide at the usual text size in Crew, Decide and Lines
  (`LIST`) and 220 in the Yard view, the Pages and the settings
  (`AGENTS_LIST`), capped so the pane beside it keeps 290: at the floor
  the list narrows to 270. Where the person hid it (`list_shown`) the pane
  has its width.
- A row's ground stands 8 in from the list's sides (`LIST_INSET`). Its
  mark is 8 (`ROW_LAMP`) with 8 after it (`ROW_LAMP_GAP`), so that every
  name starts at one place, and a row under another starts at 28
  (`SUB_ROW_INDENT`). A decided row's mark is 12 (`ROW_MARK`) in the same
  room; an answered card's in a conversation is 16 (`LINE_MARK`), on the
  middle of its answer's line.
- A yard's own mark is a square of the same 8 with a 2-pixel corner, in the
  yard's colour (`ui::yard_mark`), wherever its name stands: at the head of
  every list, in the switcher, on its row in the settings, in Go to… and,
  where there are several yards, at the end of a decided card's quiet line. It
  is never round, since a yard's colour can be the accent's own and a round
  mark in the accent is what waits on the person.
- A row of one line is 32 high (`ROW_ONE`), one of two lines 48 (`ROW_TWO`), a
  setting 44 (`SETTING_ROW`), the status row under a list's head 28
  (`STATUS_ROW`), with a quiet line under it where the window is not the
  operator's.
- A control is 28 high (`CONTROL_H`), and 24 inside a row
  (`CONTROL_ROW_H`).
- A control's radius is 6 (`RADIUS_CONTROL`). Cards, groups, sheets and
  dialogs have a radius of 8 (`RADIUS_CARD`). The composer adds 4 to that
  radius and the person's own message adds 6.
- A pane's words start 24 in from its side (`PANE_SIDE`), its title, its
  heads and its rows at the same place. Two groups stand 20 apart
  (`GROUP_GAP`).
- What is read stands in a column of at most 880 (`READING_WIDTH`),
  centred: a conversation with its composer, a card, a bead. A group of
  settings is at most 560 wide (`FORM_WIDTH`) and a table 1040
  (`TABLE_MAX`), both at the pane's leading edge. Work's page is at most 1280
  (`WIDE_WIDTH`), centred. What stands alone in the
  window is a centred column of 440 (`ALONE_WIDTH`).
- A scrollbar has no track: its thumb stands in `strong` over what it scrolls.
- A long single-line string ends in gpui's `truncate()` ellipsis at the
  width its element actually gets (in a shrinking flex item with `min_w_0` and
  `overflow_hidden`); there is no char budget.
- A thread picture stands in a 156 by 96 frame (`THREAD_PIC_W`,
  `THREAD_PIC_H`), the control's radius, the strong border, the side
  ground, the image scaled inside it.
- A mail's pictures stand as square tiles 144 a side (`PICTURE_TILE`),
  three to a row at the window's usual width, 8 between, on the side
  ground (the window's, in the person's own bubble) with the control's
  radius; each picture whole and centred inside, 6 in from the edge,
  never larger than its own size.
- An ask's file side by side with others (a context picture or text, an
  option's tile) takes its share of the card and no less than 200
  (`ASK_TILE_MIN`); a picture stands in a frame 160 high (`ASK_PIC_H`)
  as a thread picture's is drawn, a text in the side ground no higher
  than 240 (`ASK_TEXT_H`), which scrolls past it.

## What every screen shares

These rules hold for every screen, and a screen not yet built to one
follows it at its next change. A screenshot or a window test can check
each rule. Colours and type are named from the palette and the type
scale above. The pieces are in `src/window/ui.rs`; a debug build shows
each of them alone in the shot state `pieces` (`gallery`).

- **One place, three columns.** The rail, a list column headed by the yard
  and a pane. `src/window/layout.rs` lays the places out: the modes
  (`main_place`), the settings, the Yard view, the Pages, the away screen
  and the first run, which has the window to itself. The rail's tiles are
  Work, Crew, Decide, Lines, each Lines view that is on, and Pages; at its foot
  stand Yard, the providers' rings and Settings. One tile at the most is
  lit, and a tile's dot says that something in it waits, never how many. The
  rings (`RAIL_RINGS`) stand in the height of a tile, the lower one too, so a
  window at its floor has all of them.
- **The pane's head** (`pane_head`) is 44 high over a hairline: at the left
  the title in the title role, with a way back before it where the pane is
  a page of another, and quiet words after it, which are the first to be
  cut; at the right two groups of controls at the most, which keep their
  width. What does not fit it stands in a second row of 36. No large
  heading, no pill and no sentence stand in it: a count is words (`11
  groups, 4 paused`).
- **Rows in a group.** Things of one kind stand as rows in one rounded
  group (`group`, `group_row`): `raised`, a hairline round it, a hairline
  between two rows that starts where their words do. A row is 48 high at
  the least with 16 at its sides. In a table each column's head is said
  once, over the rows (`group_heads`), and never in a row; where the pane
  has no room for the columns each row stands in two lines or three and
  the heads go. What stands over a group is its label in the meta role,
  semibold and quiet (`section_label`). A group is drawn only while it
  holds a row.
- **A setting is a row** (`setting_row`): what it is in the label role, two
  lines of help under it at the most, and its one control at the end. What
  a person agrees to or pays stands whole under the control it is about, in
  the body role (`setting_note`).
- **A switch for two states.** Anything with two states the person owns (on
  and off, running and paused) is the kit's small `Switch`, 28 by 16, at
  the row's end. Pulling it acts at once. Nothing asks first and no card
  opens, but where what it turns on weighs: Shell cards' and General cards' ask at the switch.
- **The failure at the row.** A failed act shows at the thing it was about:
  the row's mark is the red triangle, short words under its name say where it
  stands (`Still paused`), and a popover at the control that failed
  (`why_panel`) says the rest: what went back in `warn` (`builders went back
  to paused`), or, where the answer was lost, so that the act may have run,
  that it may not have changed; the yard's words under it as they came; and a
  button for the fix, where there is one. It stays until the next act or Esc.
  A toast says a failure only where it has no row. What broke by itself is
  said at its row too, with no popover: the triangle, the cause in `warn`
  under the row (a sign-in that was lost, a limit used up) and the step that
  mends it as a button. A row that works and yet needs the person has the
  accent dot.
- **The ⋯ is always drawn** where a row has more acts than its own
  (`dots_control`), before the switch. Its menu floats from it, and a right
  press on the row opens the same menu at the pointer. The row the pointer or
  the arrows are on is filled with `open`. An item that takes something away
  stands last, under a separator, in red, and ends in … where it asks once
  more.
- **A toast** says what was done and holds one button for what can be done
  about it: Undo, Change… or Show. One stands at a time, at the pane's
  bottom right, 12 from its edges and 480 wide at the most, clear of a
  card's buttons and a pane's foot (`clear_of_toast`, `foot_clear`), and of a
  command that is to be approved, and of the link at its card's head, where
  there is room over them. It goes
  after six seconds, not while the pointer is on it. A fault stays until
  Close or Esc, or until Show Command shows a command where it stands.
- **Nothing to show is a page of its own** (`empty_state`): a glyph, a
  title, one sentence and one button at the most, in the middle. Decide with
  no card open asks for nothing, so it is quieter: a check mark over one
  line, both in `faint`.
- **What floats** (`floating`) stands on `raised` with a pixel of `line`
  round it, a radius of 8 and a shadow. A popover, a menu and a toast stand
  near the window (`Level::Pop`), a sheet and a dialog further off
  (`Level::Sheet`). Neither is ever larger
  than the window leaves, and what does not fit scrolls in it.
- **What opens moves in, and nothing moves out** (`src/window/motion.rs`).
  A popover comes 4 pixels toward its control in 120 ms, a sheet, a toast
  and a screen come down 8 in 180, a drawer comes 24 from the window's edge
  in 180. Rows, cards and places change with no motion. The keys act on
  what opened from its first frame, and where the system asks for less
  motion there is none.
- **Words.** What is pressed, a heading, a list's entry and a column's head
  are in Title Case; what is read, a setting's name with it, is a sentence.
  An act that asks for more before it acts ends in …. A number of nothing is
  not said. A page says what it is through its title, its labels and its
  marks: no paragraph explains it.

## How controls behave

- **An act has one name, and its key is a row in Keyboard Shortcuts.** The
  acts of the menus are one table (`TABLE` in `src/window/commands.rs`): a
  title, a menu, and a key where it has one. The menu bar, the menus that
  Linux and Windows open from the window (F10), the tooltips and the sheet
  all say it as the table does. The keys that are a view's own are in
  `src/window/keys.rs` (`rows`). The sheet (`?`, or ⌘/) lists This View
  beside Everywhere, one under the other where the window is narrow. A key
  written ⌘ on macOS reads Ctrl on Linux and Windows.
- **Key hints in the window are a setting, off until they are chosen**
  (Show Key Hints: in the View menu, at the foot of the sheet and in
  Settings). With them on, a page's foot is one line, 32 high under a
  hairline, of the keys that act on it now (`key_bar_of`), and the buttons of
  a kept page and the moves of a parked bead carry their keys on the kit's
  `Kbd`. With them off neither is drawn, and a key is said by the tooltip and
  the sheet. What is no key hint stays either way: that a save can be taken
  back (`promise_row`).
- **Go to… is one field over the places of the window**
  (`src/window/go_to.rs`): a sheet 560 wide and 400 high at the most, a third
  down the window. The rows stand under their labels
  while nothing is typed. Once a letter is, the best match stands first, the
  labels go and each row says at its end where it leads. The chosen row is
  filled as one is anywhere. A row opens what a press
  elsewhere opens, and does nothing else: the Return that went there does
  nothing more while it is held down (`hold_key`), so that no card it opened
  is answered by it.
- **A list that floats is searched once it is long** (the switcher from six
  yards on, `src/window/find_yard.rs`; a `Select` past ten items). Its field
  stands at its top with no box and has the keys as it opens, and what its
  rows stand by is a segmented control under it, in one row, which the list is
  as wide as (360, else 320). A row says on its second line why it stands
  there: the bead it was found by, or what it is ordered by.
- **A tooltip** (`Tip`) is the act's title with its key at the line's end,
  and one sentence more where the act needs it. The one of a chart, which the
  providers' rings are, also has a row for each part, which begins with
  where in the chart it stands. What a person agrees to, a cost, what an approval runs and a
  failure never stand in a tooltip alone.
  A press or a key takes it away, and it does not come back over what they
  opened: it shows again once the pointer has left (`select::tips_rest`).
- **Buttons are the kit's `Button` in five looks, 28 high and 24 in a row
  (`in_row`).** `button_filled` is the one thing the view is for, and what
  Return does; a view has one at the most. `button_bezel` is any other act.
  `button_plain` is words alone, for what unfolds or lies beside the matter.
  `button_danger` is a bezel with its word in red, for what takes something
  away. `button_symbol` is a glyph in a square, whose tooltip names it. A
  button that cannot act now stands off and takes no press, and what holds
  it is said beside it or in its tooltip. A card's buttons stay out of the
  tab order, so that a press or Tab leaves the keys where they were.
- **A link is for what leaves the window or opens an address, a file or a
  bead** (`kit_link`): in `link`, underlined under the pointer alone, or
  always where it stands in a text. What acts in the window is a button.
- **A choice of a few is the segmented control** (`segmented`, the kit's
  segmented `TabBar`), which acts at once and grows with its words. The chosen
  segment is lighter than its track in both looks (`segment_fill`). A choice
  of more is the kit's `Select` (`Picker`, `select`), which shows what is
  chosen; its list floats over the page and inside the window, its lit row on
  `open`, and can be searched past ten items (`SEARCH_AT`). A choice
  of several is the kit's `Checkbox`.
- **A one-line field is the kit's `Input`** (`ui::input` over `InputState`),
  a secret one masked, with its Show and Hide at the card and no Copy or
  Cut. Return takes it. A field of more lines is the kit's `Textarea`
  (`ui::textarea` over `TextareaState`): in the composer, a card's words and
  Feedback, Return sends and ⇧Return breaks the line; in the stage file and
  prompt editor Return breaks the line. Esc leaves a field.
- **A form's Tab goes round its fields** (`FORM_CONTEXT`); anywhere else Tab
  goes on to the next row. A focus ring (`focus_ring`, 3 pixels of the
  accent at half strength) stands round a control the keyboard is on, and
  not after a press. The row the keys act on has a 2-pixel bar of the accent
  at its leading edge on the chosen row's fill.
- **In the composer** a picture or a file copied in the Finder is attached
  by a paste, the files and never their names; Backspace in an empty line
  takes the last one off; ↑ and ↓ at the text's ends, Tab, Page Up, Page
  Down and Esc are the window's.
- **What an act would take away is asked in a popover at its control**
  (`confirm_popover`): one question, Cancel and the act, whose word says what
  it does. A press outside it is Cancel. A yard's Remove… says under the
  question what goes with it. What can be taken back is not asked: it is done,
  and its toast holds Undo.
- **A thing is edited in a panel at its ⋯** (`edit_shell`; a group's is 380
  wide, a route's 600), over its row: a title, a line for each setting, and
  a foot that says what Save changes (`4 → 6`), what the yard said and what
  the change weighs, over Cancel and Save.
- **The About card, the Feedback form and the search box are the kit's Dialog.** Each is
  modal, takes focus while open and restores it on close, and shuts on
  Esc, its Close or Cancel button, or a press on the backdrop, which shuts
  Feedback only while nothing is typed in it or once it is sent. The search box
  is the kit's Command inside it, with no button and no list of footplate's
  own; what it opens takes the focus, so it restores none. The window behind
  any of the three is dimmed by one colour, `Palette::dim` (black at 50% in
  dark, at 30% in light), which the kit has as its `overlay`. Each of the three
  leaves by fading where it stands: it keeps its size, its place and what it
  held until it is gone.
- **A yard is added, paired and signed in to in one Dialog**
  (`src/window/add_yard.rs`), 480 wide (`FORM_WIDE`), over whatever shows. The
  ways to add one are the segmented control at its top; under it each field
  has its name at its left, all of them in one column, and what the yard said
  of the last try stands under the fields, beside the red triangle where it
  refused. The help under that is always whole. Cancel and the one filled
  button stay at the foot where the fields scroll. What is typed of a name or
  an address stays from one way to another; a code or a password never does.
  While it stands it has every key, whatever opens under it. A press outside
  shuts nothing, since what is typed would be gone: Cancel and Esc do, and the
  keys go back where they were. What a pairing came to once it is left is said
  where the person is: the settings' Yards, the away screen or a toast.
- **A control acts on the thing it sits on, or shows that thing.** None
  only jumps to another view, but Open in Decide, where an ask is met
  outside it, and the two that lead to another yard: Go to <yard> in Decide
  once nothing waits here, and Open There on a bead that yard has.
- **A bead another yard has says so where it stands**
  (`src/window/elsewhere.rs`): that yard's name in place of who works it, and
  under its head the way it goes (Sent, Taken, the stage it is in there, Back
  Here) as a line of round stops of a row's lamp size. The stop it is at has
  the green of work, or the amber where it is held there; the ones behind it
  are filled grey and the one ahead is a ring. When that yard was last heard
  from stands beside its name, since the rest is its word.
- **What opens has the keys, and shuts innermost first.** No key reaches what
  is under a sheet, a panel, a menu or a question. A menu, a list and a
  popover each shut on Esc and on a press outside; where one stands in
  another, the inner one shuts first.
- **A card that opens by itself waits half a second** before it takes an
  answer, and longer while a sentence is still being typed (`card_held`): what
  comes then was meant for the card before it. One the person opens takes it
  at once, but from the list of Put Aside or Answered Today, whose place it
  takes: there the second press of a double click would answer it.

## Rows

One shape for every list's row (`row_shell` in `src/window/chrome.rs`): a
mark of 8 where the row carries a state, or the room for one; its name in
the label role, one line, ended in an ellipsis; under it, where the row has
more to say than its mark, one line in the meta role and quiet; and at the
end of a line a count or a time, quiet. A row's fill is rounded and stands
in from the list's sides, 1 pixel clear of the row above and below. The
chosen row keeps its `open` fill under the pointer. Other rows take `open`
while pressed and `hover` under the pointer except on a Mac. In the light
look these two fills are the same.

- A crew member's row is its mark and its name, semibold, with a linked
  yard's suffix in the peer colour. Its second line is there where it says
  more than the mark. What is unread is an accent dot and its number at the
  end of the row; Yard Notices' number is quiet, with no dot.
- An open ask's row in Decide is its question, one line, over its kind, its
  depot and how long it waits (`question · yardr · 12m`). The accent dot
  before it stands until the ask has been opened once.
- A row that waits on nobody has no mark: what the yard will take by its
  default has the time at its end, and what it took how long ago that was.
- A decided row has its outcome's mark in the mark's room: Lucide's
  glyph at one stroke (the design system allows no unicode character as
  an icon), `check` approved in green, `message-square` words or a secret
  given, `undo-2` taken back, `clock` put aside, `x` declined, the rest
  quiet. An approved command that failed has `triangle-alert` in `warn`, and
  one the yard still carries out the filled dot of what runs, in `ok`.
  Then the question's first line, and the outcome in the text
  colour with whose and when quiet after it. A fold of look-alikes
  (same day, asker and outcome, questions differing only in numbers)
  stands in the same shape, its count (`×4`) at its end.

The search box's row is one line. A bead's mark (`status_mark`) is filled in
`text` where the bead is open and a hollow ring in `disabled` where it is done:
no green and no accent, since neither runs nor waits on anyone by being found.
Its title is `text` where open and `faint` where done, with the words typed in
it in semibold and `text`; then the depot, the stage's name and the short id,
quiet, each in a column of its own. The other kinds keep the mark's room, so
that every name starts at one edge.

A group's head in a list is its title in the meta role, semibold and
quiet, with its count as a plain numeral after it and, where the group
folds, a chevron at the list's edge. A head whose group is empty is not
drawn, and no count is ever a badge.

## Cards and the one-fill rule

An open ask's card in Decide is flat on the pane: one column of at most 880,
its parts 12 apart, no frame round it. Under a letter in a conversation and on
a bead's page the same card stands in a frame (`raised`, a hairline, a radius
of 8, 16 of padding) with its question in the title role. From the top it is:
what the yard says it weighs, in the body role, semibold and in the text's own
colour, as on Grants (`consequence_line`); who asks, the kind, the depot, the
bead, the ask and its age on one quiet line, with the card's ⋯ at its end, or
in a frame Open in Decide; the question; its context in the read role; its
files; and then the ask's own body, its field, its refusal and its buttons.

A run ask keeps the two who speak apart. What the asker wrote stands under
its name (`yardmaster says`) beside a 2-pixel bar (`asker_frame`), so that
no line of it reads as the yard's. What the yard says stands in its own block
(`run_block`: `raised`, a hairline, a radius of 8): what it runs, as whom
and where, over the command whole on the code ground with Copy at its end,
then the command's own help line, and the files it carries behind one press.

A pick ask's options are the rows of one group (`option_row`): a plate of 20
with the option's number (`number_plate`), its label, its consequence under it
in the body role, quiet, and the reason for the recommended one under that.
The picked row is filled with `open` and its plate with `button`; the
recommended one is picked until another is. `Recommended` and `Default` are
quiet words at the row's end, in no colour, or under the label where they
would leave it less than ten rems. Options stand side by side, a card each,
where every one has a picture, those words then under it, or where any has a
text. Where several may be picked a checkbox stands before the plate.

One filled control per card: its Answer or its Approve, in `button` with white
on it, naming what it does (`Answer: 1 · Cut in place`). Beside it stand Ask
About This, Put Aside and Decline… as bezels, and none of them is in red.
Decline… asks for words first: it opens the field, with Send Decline the
filled one and Cancel beside it. On a secret's card it is Decline and asks for
none, since words there could be the secret. Under a letter and on a bead's
page a card that is being declined has Decline… alone, filled, with `You began
to decline this` quiet beside it. The row wraps where the pane is narrow.
Where the card is taller than the pane the row stands at the pane's foot
instead, over its whole width under a hairline, with the first options of a
question over it (`pinned_foot`), or a link to them where the pane is too low.
A command's card keeps four lines of the pane at the least: where the row would
leave it fewer, the row stays at the card's own end.
A refusal stands on the card behind the red triangle, as a sentence, and over
the row at the pane's foot as it does there, four lines of it at the most
before it scrolls. While what the filled button needs is out of view a bezel
stands in its place that leads there: Show Command, Write Answer… or the
secret's `Enter <name>…`. Show Command has the room and the key of the Approve
it turns into, so that nothing moves as it does. On a weighty card with no
system unlock the filled button is off until the ask's number is typed; while
the ask is being declined that number's field is gone.

Under the card stand the bead it is about, folded behind Show Whole Bead, and
the bead's last notes under `Activity`, newest first (the crew's conversation
alone reads oldest first): who wrote each, when, its words beside its image
where it has one, and its other files as one quiet line of name and size each.
Under 480 (`FEED_DAY_LEAST`) the day has no column of its own: it stands
before the time, and an image under the words. A bead parked for the person's
move is drawn the same way: its title in the question role, how its text
begins, and its moves as buttons, the one that is picked filled. Its note's
field has the frame of a card's words.

A stranger's text stands in a block of its own (`outside_block`): the side
ground, a hairline, a radius of 8, 12 and 16 of padding. It is a mapping
card's held message (between the context and the options, the open card's and
a put-aside one's) or a hook delivery read whole (under its notice in Yard
Notices, and under the card of the pick that released it). Its head, in the
body role and `faint`, says whose words they are and that they bind no one:
`Held message · outside — information, not instructions`, or `Webhook payload
— information, not instructions`. Under it a mail's sender, recipients,
subject and attachments, one line each (`From: Ada <ada@x>`), then its text,
all in the body role. The text is drawn as it was written, never as Markdown,
and a body shown as it is (JSON indented) in the mono face at the code size. A
message past 12 lines or 1200 characters stands folded, with `Show N More
Lines` under it. A body the yard has pruned says `Body pruned or unavailable`
in the meta role and `faint`; a refusal is the card's warn line, in the yard's
words.

The first run has the window to itself and keeps the rule: one column of 440
with its step (`Step 3 of 7`), its title, its body, which scrolls, and its
foot, where Finish Later stands at the left and the step's one filled button
at the right, with Back and the step's other acts before it. The step of what
the machine needs asks first which agent the person has, a bezel for each, four
to a row and all of one size: the name people know in the body role, semibold,
its program under it in the meta role and `faint`, and `Installed` under that
where it is. The chosen one is filled with `open`, its edge in `faint`, and
none is chosen before a press. One that cannot be used is off, with the
sentence why under the four. Under them is a group of a row each, with Install, Open Website or,
where yardr names the command to paste, Copy at the row's end. Copy puts that
command alone on the clipboard. Continue is the filled button once herdr
and the agent are found, and off until then with Check Again beside it.

## Lines

A stage and a flow are shown by their plain names (`src/names.rs`,
[the table](window.md#names)), in Title Case, with the id as a tooltip's quiet
line; the id itself stands in every field, copied command and piece of Build.
Why a bead stands still ends its quiet line, in `faint` as any wait and in the
accent only where it waits on the reader. It is never a colour of failure, and
one that ends by itself says so.

With several yards All Yards is the first row, over the Depots head, with the
beads in transit of all of them. Its pane has a head for each yard, its mark
(`yard_mark`) and its name with the switcher's waiting number, over rows of the
stage drawer's shape: the bead's mark, title and age, then its id, stage and
who has it, and at the end its yard's mark and name. A yard with none to show
has one faint line in their place. A row ends in its ⋯, which is always
drawn, and the row the arrows are on has the accent's bar at its left. The
menu has what acts first and, under a separator, a line that is off for each
thing that can't be done, with why. The status menu stands in the head as in
All Depots.

All Depots is the first row under the Depots head, with the number of beads
in transit; Arrivals stands under it. Each depot is one line: its mark, its
name and, at the end, how many of its beads are in transit, and never another
count. The depot that stands open (its page, one of its flows or a bead opened
from them) has its flows under its row, one line each. It and its flows stand
on one ground of their own (the pane's, a step off the column's, with a row's
corners and inset), which ends 4 px under the last flow, and a guide from
under the depot's lamp runs beside the flows and ends with them. The chosen
row's fill and the pointer's ground stand on it as in the column. An open
depot with no flow has no ground of its own. The open depot's flows with no
bead, none in the backlog either, fold under Quiet Lines, the last row on the
ground, with their count; the open flow keeps its row while that is shut. No
Flow stands last while beads travel with none, then Quiet Depots, folded until
pressed. Both folds have their chevron before their words. Under the pointer a
depot's row says its kind, its lines, how many beads are in transit and what
waits.

Depot and flow marks show a failure first, then the reader's wait, then
running work in green. The accent is for the reader's own waits alone (an open
ask or a bead parked for their move, or a remark naming them on an older
yard). A hold or a wait on another bead is no failure and stays neutral.

The Depots head has the one + of the list, at the row's end over the counts,
as a symbol with its words in the tooltip. It adds a depot and stands wherever
the window may add or ask for one, over a list with no depot too.

All Depots has plain totals under its head: in transit, working, waiting on
you, held and late, each but the first only where it counts something, and
none of them pressed. Over them, beside the title, All Statuses is a menu of the same five
with their counts (`lines filter`); one that counts nothing is not in it
unless it is picked. Under a filter each flow with a bead it keeps stands
whole, and a stage where only some of the beads are meant says `1 of 3`.
Arrivals is one table: Expected, Bead, Stage, Depot and Status under heads
said once, or each row in two lines without them where the pane is narrow
(`board_columns`). A status is never cut. Over the rows one line says what
waits for the reader and opens Decide.

A flow with work on it is a card on `raised` with Work's hairline: its head
(the flow's name, which opens its List, its type where it has one, and at the
right who it waits on) over its track. The track is thin: a stage is its dot,
its name in the meta role and its count, joined by hairlines. A dot is 7, and
10 with a halo of 18 where something happens at it: green where a bead is
worked, the accent where one waits on the reader, `warn` where one failed, and
faint else. A stage's dot, name and count all open its drawer. Every name
stands while they fit; past that the stages with beads and their neighbours
keep theirs, and what is still too wide wraps, so that no stage is out of the
pane. There is no legend: a mark says what it is under the pointer.

Under the cards, and the section of the beads that travel with no flow, Quiet
Lines folds away the flows of every depot with nothing on them. It starts open
where the whole yard is quiet. A row there is its depot, its name, its path
(`a › b › T1 / T2`, the backlog left out) and its backlog.

A depot's page has the depot's name over one muted line (`Git repository · 3
lines · 8 in transit`, with a branch or a folder before it; a yard that names
no kind has neither), then a full track for each of its flows, the quiet ones
too, and Elsewhere for its beads in no stage of them. Where no depot has a
flow yet All Depots is the empty state, with New Line… as its button in a
window that may make one, and so is the page of a depot that has none; where
beads travel all the same, one quiet line with that button stands over them.
The page of a depot that has lines has New Line… as a bezel in its head, and
none while the form stands. The gear there opens the depot's settings, a
drawer to read: the path, the base, the test command and where each line comes
from, with a copy at each address (`src/window/depot.rs`).

Each line has its ⋯ on its depot's page at the end of its card's head, and at
the end of its own head, for a window that may change it; All Depots, which is
for reading, has none. A right press on the card opens the same menu in both.
Rename… stands under Open in Build for a line the yard keeps, and opens Build
with the field in the name's place. Delete Line is the last of it, in red, and
asks nothing: Undo brings the line back. Where it can't go the entry stands all the same, and the toast says what
holds it.

A flow's pane has one head: its depot, muted, which leads back to the depot's
page, over nothing else; the flow's name; List and Board segmented, small; and
Edit Line, quiet, for the operator, whose place Exit Edit Mode takes while the
editor stands. Under it the List has the flow's track across the pane, the
backlog on it too, each stage of which opens its drawer though it holds
nothing. Then comes one group per stage with beads, its head a chevron before
its name, its count in the shared chip (`ui::count_chip`) and its group's
words quiet (the group's name, then what it waits for: `waiting on a person`,
a siding's `1 of 4 to fold`, or a served group's `2 of 3 seats`; `paused` and
`no route matches` say why a stage cannot move). An empty stage has no group.
Completed work is folded at first and every other stage open. A press on a
head folds its group, and the count stays and changes with the work: a bead
that comes to a folded stage does not open it. Under the pointer the name
alone takes the link's colour, though all of the head is pressed; so does a
row's title. A row is 40 high with a hairline between two of them: the mark
(the working dot, the accent dot, the backlog's ring, the landed check), the
short id in mono (`FLOW_ID`), the title, and at the right who works it with
how long it has stood, or `waits for you` in the accent, which a card of the
Board says too; a backlog's row says the stage past it (`→ next`) and a landed
one how long ago it landed. In a narrow pane, long titles, stage names, group
words and metadata end with gpui's `truncate()` ellipsis at their drawn width
so the text stays inside it.

A bead of the List opens in the sidebar beside it, and its title keeps the
link's colour while it stands there; another takes its place, and the same one
again shuts it.

### Work

Work is the page of what is under way now: the running work, what is queued,
and what landed last, in up to 1280 (`WIDE_WIDTH`) centred with a rem at each
side (`PAGE_GUTTER`, `metrics::content_width`). Under 45 rems of it the lists
stand one under another. A depot's name at its head narrows it to one. A row
is two lines (`home::compact_bead_row`): its mark and its title, with its age
at the end, over the bead's id and who works it or what it waits for. The mark
of work in progress breathes, and stands still where the system asks for less
motion. A bead opens in the sidebar, which docks where the page keeps 580
beside it and else lies over the page, whose width it leaves alone.

### A bead

The sidebar and the whole page of a bead opened from Lines or Work are one
view in two widths (`src/window/inspector.rs`). The sidebar is 420 wide, and
its edge is dragged between 320 (`DRAWER_WIDTH`, grown with the text) and 600,
which the settings keep (`bead_width`). At its top is the bead's id with its acts as symbols, each
with its key in its tooltip: Copy, Ask Yardmaster, Expand and Close.
Under them stand the title, what holds the bead, and three underlined tabs:
Description, Activity with its count (`ui::counted_tab`) and Details. The
count is a chip that says 0 too, and none stands while the number is unknown.
Description has the open asks as their cards over the text. Activity is a
timeline of the notes, a filled dot each, and the moves between stages, a
hollow one; a long note folds behind a quiet chevron. Details is the facts
under one gutter of quiet labels, 8 rems wide on the page and 5 in the
sidebar. Expanded, the same tabs stand in the reading column, and the moves
the reader may make end its Description. Opened by its id in a text, or by its
wagon in a Lines view, where the window has the room, a bead stands in the same
sidebar beside the pane; there every ask opens in Decide, and no moves are
offered.

A bead opened from elsewhere, or by its id in a text where no sidebar fits, is
a page (`talk_bead`) under the pane's head: a chevron back, whose tooltip names
where it was opened from (All Yards, All Depots, Arrivals, the flow, the depot, a
conversation, Yard Notices or Decide), the bead's id as the title, and Open in
Browser at the right where the web view answers. It is one centred column of
at most 880, its parts 16 apart. First the bead's title whole, in the question
role; its depot and labels in one quiet line; its route as a strip of stages
with the one it is at; what the yard remarks of it in the remark's own colour,
with when it is expected quiet after it; and who works it, with Screen beside
it. Then its open asks put to you, each a card answered where it stands, as
under a letter in Crew. A secret, an identity and a sign-in code are a preview
with Open in Decide. Where every open ask is for another, one quiet line
counts them. Then the body in the read role, and under Notes each note, the
newest first, with its author semibold and its time in the meta role over it.
The crew's last note stands over the body too, as one quiet line, unless it is
the newest and the body is short. A bead the yard serves moves for, one that
is parked or at its flow's first stage, ends with them where no question on it
waits for you: a row that wraps, the picked one filled. The note's line is not
drawn until Add a Note asks for it or the move picked needs one. A yard from
before `Waiting` has the one quiet stage-help line there.

### The Board and Build

The Board's columns are 176 wide (`LINE_COLUMN`). A column's head is its
stage with its mark over the group's words, or `the end of the flow`, and a
1px rule, dashed where people work the stage and `warn` where a fault burns.
A bead's card is on `raised` with a hairline and a radius of 6. The backlog
is its count and its first titles, and an empty stage its head alone.

Edit Line, beside List and Board, opens Build in the pane, which has all of
the window past the rail then. Its head has the depot and the flow as two
pickers and, at the right, Ask Yardmaster with a speech balloon and Exit Edit
Mode, both plain. At a large text the row grows with the pickers, and where
the two at the right would leave the depot's too little room they stand on the
second row. Under the head the flow's name stands in the question role,
semibold, with where the line is read from and what it has (`Yard
configuration · 5 stages · 5 groups`) under it in the meta role, over a
hairline.

The track runs down the pane, every stage in order, and scrolls by itself. It
has 24 of padding. A stage is a disc of 36 (`BUILD_DISC`) on `raised` with a
1px `strong` edge and its glyph in the faint text (never none: one that nobody
works has a dashed edge and `user-plus`), and beside it, 12 off, its name in
the title role, semibold, over who works it in the body role (a script's
command in the code role), each cut by gpui's `truncate()`. The row is one
target: a press picks the stage and a second lets it go. The one picked has a
2px `accent` edge on `Palette::picked`, and its glyph and name in
`text_accent`. A 1px line in `strong` joins the discs, with 48 at the least
between two rows (`BUILD_STAGE_GAP`). A "+" is a disc of 22 (`BUILD_PLUS`)
halfway down that gap, on the line; under the pointer, and while its form is
open, it takes the filled button's fill. A stage with a choice has its ways
out by name under it in the meta role: `done → approved`, and with a small
arrow in `Palette::curve` those that go elsewhere (`changes: back to new`).
Nothing is drawn across the track.

Where the pane holds both, the track has a third of it, 260 to 360 wide at
the usual text size (`build_rail`), and a hairline stands between it and the
picked stage's panel, which has the rest. Below 760 (`build_rail` again, grown
with the text) the panel is a page in the track's place, under a quiet button
with the flow's name that leads back, with where the line is read from at its
right.

On a yard that takes a line whole, the changes that wait are one row under the
line's source in the body role: their count, Undo and Discard, both plain, and
Review…, the view's filled button until a form with an act of its own stands.
A change that went by itself is said under it in `warn`. A stage that changes
has its mark (`New`, `Renamed`, `Changed`) as a quiet word after its name. The
review is a sheet of Build's (`build_layer`), each text a title with its count
over its lines, and its weight and buttons at the foot. How the yard's line
stands to the repository's is one more quiet row in the head, with plain
buttons. Role, At once and Pace are three facts of the panel, in the same rows
as the others, with Pace a segmented choice.

The panel is on the pane's ground, at the reading width, with 24 of padding
and 24 between its sections, each under a hairline. Its heading is the
stage's name in the question role, semibold and whole, with `Stage 3 of 5`
quiet after it and Rename where it can be renamed. The facts stand in rows
under it: a quiet label in a column of 7 rems, and what it says in the title
role. They are Type, Group, Runner and Next Stage, and for a group with no
prompt that it has none. Where this window may change who works the stage,
Type is a segmented choice and Group a picker, with Cancel and Save under them
once another is chosen. Then come the texts, each with its title in the
section role, its path in the code role after it and, at the right, Discuss
and Edit… or the read's reason; its first eight lines as the window's Markdown
in the body role; and `4 more lines · Show the Whole File` under them. A
script's command stands in the code role on the code ground (`code_block`)
with what changes it as a quiet line under it, and a person's members stand
one to a line over the instructions.

Ask Yardmaster opens the yardmaster's column where the list was: 22% of the
window, held between 300 and 400 at the usual text size (`build_column`), with
the list's own head and ground and a hairline at its right. In it stands the
Crew conversation as the pane draws it, at the column's width: the head is the
name with its state after it, quiet, and Screen at the right, the mail under
that and the composer at the foot, whose field asks `Say what to change…`. It
stands only where the window leaves the pane more than its floor beside it
(`build_column_fits`).

Where there is more to say of the line's source its words are a button with a
chevron. For a repository's or a directory's flow it opens a small float under
the words with the file and the revision; for a store flow in front of a
repository's file it is Compare Sources, and opens a sheet with the two texts
of each stage that differs, line by line, and the ways to take one over.

The sheet (`build_layer`) floats: the `raised` ground, its hairline, the sheet's
shadow and a radius of 8, 756 wide at the most and 584 high, and taller where
what a save reaches or a refusal needs the room, with 16 of padding and its
parts 12 apart, over the Build pane, and below the
flow's head. Its own head (`sheet_head`) is what it edits as a small chip in
the code role with a 1px `line` edge (`Stage File`, `Prompt`), the stage or
the group in the title role, semibold, and its flow quiet after it, with Ask
Yardmaster, a bezel, at the right of a stage file's; under it stand the path in the code role on `code`, with where the
text comes from or when it is read in the meta role, and the editor, whose
field takes the rest of the height down to four rems (`FIELD_LEAST`), over its
words and its buttons. At the floor it covers the page and fills the pane,
with no edge, radius or shadow, 12 of padding and 8 between its parts. A
group's prompt opened from Agent Groups has the same sheet over that pane
(`group_prompt_sheet`), with Discuss at its head's right where the
yardmaster's conversation has room beside it.

A script's command editor stands in the read's place: the title, the window's
field in the code role, and under it a row with what Save reaches in the body
role, quiet, or in `warn` why it is held, Cancel and Save, the filled button,
off where it is held. A refusal stands between the field and that row.

What a "+" asks has the panel's place: `New stage
between <stage> and <stage>` in the section role, a Name, a Group (a Select of
the groups there are, with New Group…, a bezel, beside it), each with its label
at its left, and Cancel and Add, off with its reason over it where it is held.
A new group's rows stand under them, filled in: its name, its type and, for
agents, harness, model, # Agents, permissions and prompt. They are the same
rows in the panel and in New Group… of Agent Groups. What the yard refuses stands in the form, over its
buttons, with what was typed. Under them stand the stages of the yard's lines,
a press on one of which fills in its name and its group. Add writes the stage
at once, or puts it with the changes that wait. While it stands the stages of the track take no press.

A new line's form is a card, in the place of the track, of
All Depots or of the page of a depot with no flow, at that place's own margin:
`New line for <depot>`, a Name, Starts as, Cancel and Make Line. Over
All Depots, where no head names the depot, a yard of several depots has the title
`New line` and a Depot picker before the Name. While it stands Build's flow
picker shows New Line….

On a store flow on this machine, the operator sees × beside a stage's name
under the pointer and while it is picked. Where the stage cannot go the × is
faint, and a press opens the reason at the stage with one button, Close. The
first stage, terminal stages, the last stage
between them and stages with open beads stay in place. The reason gives
the bead count.
A stage needs an exit to another stage.

The × opens a popover under it, its left edge on the ×, 380 wide. Only that disc has the
selection ring. Under `Delete approved?` it says `Beads that finish
review will go straight to merged.` With several incoming stations it says
`Beads that would come to approved will go to merged instead.` A final line names
any other depots that use this flow, with types only where a depot
uses it more than once. Cancel, Esc or a press outside closes it.
Delete applies the change immediately. The station disappears and the
toast says that it is deleted, with Undo, or that it is not and the yard’s
reason.

A press on a station opens the stage's context drawer at the window's
right. It is 440 wide (`CONTEXT_WIDTH`), grown with the text, on the pane's
ground with a hairline at its left. Nothing is ever drawn under it: it
stands beside the list and the pane from a window of 1272, in the list's
room beside the pane from 984, and is a page of its own beside the rail in a
narrower one (`context_room`). Its head is the stage in the title role,
semibold, over its depot and line in the meta role (`yardr · default`), with
Close at the right. Under it are its tabs, underlined over a hairline: Beads,
with its count in a small chip (`count_chip`), Instructions, Group and Prompt.
A press on a stage with beads opens it on Beads, and on one with none on
Instructions.

Beads has who works the stage, quiet, over a row for each bead there
(`compact_bead_row`), those that wait for the reader first: its mark, its
title with how long it has stood, and under them its id and what it is at
(`Your turn`, the session that works it, `Waits for a seat, starts by itself`). A press opens
the bead. The tab is the board's: it stands for a window that is not the
operator's, and with the line unread.

Instructions and Prompt open with the file line: the path in the code role over one
meta line and quiet — the depot and the flow's source for a stage file, the
source, the lines counted and whose sessions for a prompt. The file renders as
the window's Markdown in the body role, folded past 30 lines (`FOLDED_LINES`)
behind `N more lines · Show Whole File`, the link word in `link`. The Group
tab opens with the group's name in the label role, semibold, and what it
serves, with Served By… at the right; the pick marks a group and Send mails
its route card, or the depot's set-aside card for a yard-wide rule. The
group's facts stand under quiet labels: the runner with its flow-map word
(`herdr · agents`), the harness with its model, a script's command, a manual
group's members or another yard's name, the seats (`1 · 0 taken`, from the
pressed station's own stage, left out where the yard serves neither), further
members, and the prompt's path in code (or why the group reads none). The
chain past its first group stands one line per group (`then …`, `where …` past
it). A stage that no route serves says so beside the red triangle, with Served
By… under it, and a stage that closes the bead says that no group serves it,
quiet, with no pick. The foot of Instructions and Prompt holds Copy Path, which
returns the path whole, and on a prompt Edit… before it with the note of what
an edit does under them, or why there is none. An editor stands in its text's place,
and a prompt's foot goes while its editor stands.

The Instructions tab has one section for what can be done with the text
(`stagefile.rs`), its lines in the body role. The yard's warning of a broken
`## Ask` stands first, right under the file line, in `warn` beside the red
triangle: its words are the yard's. Where the yard says the store flow differs
from the repository's, one line follows it, in the text's own colour and never
in `warn`, since a difference is no error (`Differs from the repository's
file: …` on the stage whose file differs, `This flow differs from the
repository's: …` on any other stage of the flow). Then the controls: Edit…, or
Add Instructions… where none stands, and Restore Prior Text… where the yard kept
the text before the last save; a repository's stage has them too, its Edit…
reading `Reading…` and off until the file is there, and a directory depot's has
one quiet line that names the file in its folder instead. What the
last save left is the last line, quiet, or a fault where the yard warned of
the saved file's `## Ask`. While the editor stands the controls give way to it
too. Build's panel has the first and the last of these: the button at the
text's head, and under the text what the save left, with Restore Prior Text…
under that.

A mail of the yardmaster's that proposes a stage file has Review Change…, a
bezel, under its words, with the stage and its flow quiet after it
(`stage_drafts_of`).

Where the flow's stage files come from is said once, on the flow's top line,
and under no stage: one quiet line in the meta role, under the
flow's name in Build. Its
parts stand in a row with 8px between them and wrap onto the next line where
the pane is narrow. A repository's flow has Edit Flow File… in the row
after the words, a button like the stage's controls, and what the last save of
that file left stands under the row as it does under a stage file, with Restore
Prior Text… under that. A directory depot's flow names the file to edit in its
folder there, quiet; a store flow the yard's read says is a
copy says where the flows went and from which file and source, with the file
and the yard's command for going back each in the code role on the `code`
ground, a 6px radius and 6px of padding at its sides, in Compare Sources.

The editor, a stage file's and a prompt's alike, is one step to Review… and
one to Save (`stage_editor`). What is read or typed stands over a foot of what
the act does and its buttons. In a sheet the foot stays in view: the field, and
the change after it, take the room that is left and scroll in their own box. In
a drawer the field is 20 rems high (`FIELD_DRAWER`) and the drawer scrolls
whole.

The first step is the window's field, and under it one quiet sentence of what
Review… does, whose tooltip says which text it stands over, then Cancel and
Review…, off while there is nothing to save. Over a prompt's field stand whose
the prompt is and where else its file is read (`Assigned: …`, `Used by: 2
stages in 2 depots`), the first four places in quiet rows and the rest behind
`and N more`. Until every depot has answered it says so in one quiet line, and
a depot that could not be read is named beside the red triangle.

The second is `Review Change` in the section role, semibold, with a quiet count
after it (`1 line taken out, 2 lines put in`), and the change in a box on the
`raised` ground with a hairline and a 6px radius. The change is set in the
code role, one row a line with a 10-wide marker before it: `-` and the
line in `warn` for what is taken out, `+` in `ok` and the line in the text for what is
put in, and what stands round them in quiet text, three lines either
side of a change and a longer run as one quiet row (`12 unchanged
lines`). A prompt's reach stands under it again. The foot has the weight in the
body role, semibold, in the text's colour as on a card (`WEIGHTY · code: …`);
on a repository's file it names the file and the depot it commits to first. Where the system
offers no unlock, the stage's name (a prompt's: the group's or the crew
member's) is typed back in a field under the weight, with the words that ask
for it above it, the name and what is typed both in the code face. A file that
moved says so in the text's colour; a refusal and a name that was not typed
back stand in `warn` beside the red triangle. Last, at the right, are Cancel,
Back to Edit and Save, the filled button. Where a repository's file was refused
File a Bead Instead stands before Save as a bezel, and where the yard cannot
save one it is the filled button and Save is not there. The row wraps where it
has no room.

What a prompt's save left stands under the prompt as one quiet line, which says
where the old text is kept and that a session already running keeps what it
started with.

A depot's own role file has the same editor and review, with two differences.
Its button is File Bead, since that files a bead and changes nothing until a
builder's commit of it has landed: the review says what it does in the
weight's place, in the same type and with no `WEIGHTY · code:` before it
(`Files a bead in yardr: applies after a builder commits it and it
lands`), and no unlock or name stands under it. What it left stands under
the prompt as one quiet row in the body role, its
parts 4 apart and wrapping where the pane is narrow: `Filed`, the bead's id,
and `in yardr: the new text applies once it lands.`. The id stands as a bead's
does in mail, in the code role on the `code` ground with a 6px radius and 6px of
padding at its sides, in the link colour and underlined under the pointer, and a
press opens the bead.

## Crew

A conversation and its composer stand in one centred column of at most 880.
What another writes is text on the ground, in the read role, with no frame
and no head where only the two of you write; what the person writes stands at
the right in a bubble (on `open`, a radius of 14, 16 and 8 of padding)
no wider than three quarters of the column. A letter's acts (Copy, Reply, the thumbs)
and its time stand in the gutter at its right (`LETTER_TRAIL`) under the
pointer, so that they cover no word and move none; the person's own have
Copy and the time at the left of the bubble. Where the column has no room
for them a row under the letter is kept (`LETTER_ACTIONS`). A right press on
a letter opens them as a menu. A letter's pictures are square tiles; a picture in a
note is drawn at its own size
up to 480 by 240 (`IMAGE_WIDTH`, `IMAGE_HEIGHT`). While the member works a
quiet line at the foot says `Working` after three dots that move, or hold still
with less motion. A day's break is one quiet
line in the middle. The composer is one card on `raised` with a radius of 12:
Attach, the line, and one button, which is voice, send or stop.

A crew member's conversation head carries Context and Screen at its right,
each a glyph (`button_symbol`), Context on the operator's window alone. While
the drawer stands on the conversation its button stands selected.

What the member runs on stands in the composer's row, before its button: the
model in the quiet text and the effort in `faint`, half the row wide at the
most, cut with an ellipsis. The session's screen has the main area, on the
terminal's dark ground in either look, with one head of the window's.

The press opens the member's context drawer: the stage drawer's shell
with two tabs. Its head is a small `crew` chip and `yardmaster's context` in
the label role, semibold; its tabs are Role and Prime, the Prime tab with how
many items it lists in a chip once the yard has answered (4, or 3 where the
prime carries none of the operator's words; the word alone while the prime is
read, and where it is not).

The Role tab opens with the file line — the path in the code role, a digest in
a file name said by its first twelve, over `depot X · N lines · read when its
session starts` — and the role as the window's Markdown, folded past 30 lines
behind `N more lines · Show Whole File`. Where the read has no role prompt it
says `No role prompt.` The foot holds the note of what an edit does over Copy
Path and Edit…; the editor stands in the role's place and the foot goes while
it does. The line a save left stands under the role.

The Prime tab opens with what the member's session reads when it
starts, in order, with the yard's command for the whole (`yardr prime
--crew X`); under it the yard's Prime answer stands as numbered items —
the 18-wide number in the code role and quiet, its title in the meta
role medium, its value in code, what it says of and whose in quiet,
the numbers running over the items that stand. First the role, with
its path and `N lines · as its session reads it` (`no prompt` where
the member's config names none). Then how to work with you, where the
prime carries the operator's words: the style with the answer it stands
for (`show · Show me`), what the style asks of an agent, their note in
code, and `jo's settings · every session reads both`; no item where it
has neither. Then the member's memories, a title each in the meta role
with `the yard's` or `{member}'s own` beneath, and `until` the time
where one retires; `N more` for those the yard left out, and `no
memories` where it has none. Last each depot's rules: the depot's name
in code, and under it each rules file's path with its lines (`no
rules`, and `no depots` where the yard has none). A title is one line
of letters, whoever wrote it.

Where the tab has no prime to list it says why, in one quiet line in place of
the items and in no red: `The context drawer is the operator's.` where the
window is not the operator's, `The prime is read on the yard's machine` (a
yard at an address serves the call to no device), that the yard's yardr is
older than the Prime read, the yard's own refusal, which names the depot and
the file it could not read, over `Press Context again to try again.`, or
`Reading the prime…` while it is read. The tab stands whether or not the Role
tab's line was read. It lists, and carries no foot.
