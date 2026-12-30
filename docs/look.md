# The look

What the window is drawn with: its palette, its type scale, its spacing
and the row and card patterns every screen builds against. The values
here are the built ones, read from `src/theme.rs`,
`src/window/metrics.rs` and the drawing code they name; the mockups in
yardr-design are the direction, never the source of a number. Part of
footplate's manual; the [README](../README.md) is the front door.

## Palette

Fifteen tokens, the design system's whole (`tokens/colors.css` in
yardr-design), in a dark and a light look. The window's look is
`Look::Auto` (the desktop's, as it changes), `Look::Light` or
`Look::Dark`; the palette for it is `Palette::of` in `src/theme.rs`.
No screen names a colour of its own.

| Token | Dark | Light | Stands for |
| --- | --- | --- | --- |
| ground | `#161718` | `#F7F7F6` | the list's and the conversation's ground |
| side | `#101112` | `#EDEDEB` | the rail, a field, a run block, a stranger's message |
| raised | `#1C1D1F` | `#FFFFFF` | a decided card's frame, a secondary button |
| line | `#27282B` | `#E2E2DF` | hairlines: bands, the rules between asks |
| strong | `#333538` | `#CFCFCB` | a secondary button's edge, a field's border |
| open | `#2A2B2E` | `#E2E2DF` | the open row, filled |
| text | `#E3E5E8` | `#22242A` | the primary text |
| faint | `#ABADB0` | `#5B5E64` | quiet words, counts, metadata |
| accent | `#D3602F` | `#D3602F` | what waits on the person reading: a state, never a button |
| on accent | `#161718` | `#161718` | text on the accent |
| button | `#B54E22` | `#B54E22` | the one filled button's fill, white on it |
| text accent | `#E2794A` | `#8F3C19` | yard-rust text at contrast: waiting words, the recommended lever's plate and tag |
| ok | `#4CC38A` | `#1F9A60` | the running dot, a working lamp, an approval's mark |
| link | `#7AA2F7` | `#1A56C8` | links, in messages and ask and bead ids; a text control beside what it acts on (`Copy`, `Read whole`, `Show all`) |
| peer | `#B693F5` | `#6440B8` | a linked name's peer suffix (`@airy`) |

A button and a state never share a fill: the filled button is the
deeper rust (`button`, hover `#C0552A`, pressed `#8F3C19`) and the
accent at the brighter step fills only states — the rail's waiting
badge. A chosen segment is the kit's `ButtonGroup`'s selected `Button`.
Green is only the running
dot, a crew member's working lamp and an approval's mark in the
history; red (`#E5675A` dark, `#B3382C` light) is only errors and the
states that say a thing failed.

## Type scale

The design tokens' roles (`tokens/typography.css`), at the window's
one rem, so the text setting scales every role together. At the usual
16-pixel rem: question 22, title 15, section 13, label 13, body 13,
meta 12, code 12. The constants are `TYPE_QUESTION`, `TYPE_TITLE`,
`TYPE_SECTION`, `TYPE_LABEL`, `TYPE_BODY`, `TYPE_META` and
`TYPE_CODE` in `src/theme.rs`. The question is direction 2's `.q`
(22/600), the one text the card owns the pane for.

| Role | Size | Weight | Stands for |
| --- | --- | --- | --- |
| question | 22 | semibold | the current ask's question |
| title | 15 | semibold | another ask's question |
| section | 13 | semibold | a section's or a chat group's head |
| label | 13 | medium | a lever's or a move button's label, a row's head (semibold on an open ask's row), the decision pane's bead title |
| body | 13 | regular | a card's context lines |
| meta | 12 | regular | counts, metadata, a lever's plate and consequence, a move button's key chip, the line over a question |
| code | 12 | mono | commands, and a row's short id |

The mono face is the first face in `select::MONO` that the machine has
(Menlo first, Courier New last), picked by `select::mono`; no other face
is set anywhere. It is set at the question's size for a code card's value
(a sign-in code or a link address), the first run's login code, and the code
that connects the yard to its edge: the text the person reads off the window
and types or pastes on another page. The mono face at the code role would be
small for that, and the question's size is the scale's large one. The window's root text stands at the person's text
setting over this scale; the rail's labels are fixed at 10 pixels, as
the rail carries no reading text.

## Spacing and measures

Fixed in pixels where the frame stands fixed, in rems where the words
in it set the size (`src/window/metrics.rs`). Gaps and paddings inside
a view are gpui's spacing scale (the kit's), in rems; heights, widths
and the frame stay in pixels.

- The window opens at 960×640; its floor is 624×418 (560 and the
  rail; under a Mac's title bar 418 holds the chip, six tiles drawn tight and
  the foot), and the rail is 64 wide with 52-wide tiles.
- Every place of the rail is one tile (`Footplate::rail_tile`): an icon of
  24 (`RAIL_GLYPH`) in one line of 1.5 with round ends, 4px over its
  10-pixel label, on the `open` ground where it is open. A new place takes
  that tile and draws its icon with `line_glyph`. A count starts at the
  icon's right edge and covers none of it, in a 2px ring of `side`; so do
  the dots at the chip's corners and the gear's. The gear is 40 a side with
  no label. Where the
  window is too low for the places they are drawn tight, 40 high and 2
  apart, and past that they scroll; the chip and the foot do not.
- The list is 288 wide at the usual text size, in Chat, Decide and Lines
  alike, capped so the pane beside it keeps 290: at 960 the pane is 608,
  and at the floor the list narrows to 270 to keep the pane.
- An open ask's card stands flat on the pane, 10px between its rows;
  each card after the first is ruled off from the one above by a 1px
  `line`, with 16px either side of it. A decided card keeps the raised,
  bordered frame: raised ground, a 1px `line` border, an 8px radius
  (`RADIUS_CARD`) and 16px of padding.
- A list row's lamp is 8 (`ROW_LAMP`) with 8 after it
  (`ROW_LAMP_GAP`); the lines under a row's head are indented by the two,
  so they stand under its first letter. A decided row's mark is 12
  (`ROW_MARK`) in the same room; an answered card's in a conversation is
  16 (`LINE_MARK`), on the middle of its answer's line.
- A long single-line string ends in gpui's `truncate()` ellipsis at the
  width its element actually gets (in a shrinking flex item with
  `min_w_0` and `overflow_hidden`); there is no char budget.
- A lever: at least 32 high (`LEVER_H`, the control's height), a 6px
  radius (`RADIUS_CONTROL`), 8px of padding at its sides.
- A card's moves stand in one row of buttons with key chips, at the
  control's height and radius; the row wraps where the pane is narrower.
- A Decide head's stage dots are 8 (`ROW_LAMP`) with 14px ties
  (`STAGE_TIE`) between them, and the stage named beside them in the
  meta role.
- A thread picture stands in a frame no larger than 156 by 96
  (`THREAD_PIC_W`, `THREAD_PIC_H`), shrinking to its column while keeping
  the ratio, with the control's radius, the strong border and the side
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
- An ask's film stands in the same frame at the full width of the card, or
  of its option's lever, 16 to 9 (`ASK_FILM_SHAPE`) and no higher than 60%
  of the window (`ASK_FILM_SHARE`); where that is the less, the box keeps
  the width. In its middle stands a round outline button of 64
  (`ASK_FILM_PLAY`) with the kit's Play, and under it in the meta role the
  name, the size and Save, and in the faint colour, where the film went to the
  system's player, why.
- A film that plays stands in that same box, on black, over a bar of 40
  (`FILM_BAR`) in the side ground: outline buttons of 32 (`FILM_CONTROL`), the
  place and the length in the meta role at one width, and a line of 4
  (`FILM_LINE`) with a knob of 12 (`FILM_KNOB`), taken by the pointer at the
  buttons' height. What has played is in the text colour, not the accent. The
  bar is the same where the film fills the window.
- A picture open over the window keeps 2rem clear on each side
  (`IMAGE_MARGIN`), and one of an ask's, which steps, at least 56
  (`IMAGE_STEP_MARGIN`), so that its side buttons and its count cover none
  of it.
- Controls stand at least 32 high; a row's padding is 8 by 6, with 2
  above and below it, so that neighbouring rows' fills stand apart; a
  section head stands at least 32 high.

### Content widths

Centre content in the space left after the rail, list and any docked
sidebar. Keep at least one rem on each side of the content. At the usual
text size that leaves 16 logical pixels on each side. The page toolbar
spans the pane so its controls stay in place.

| Layout | Maximum width | Used for |
| --- | ---: | --- |
| Reading | 880px | Chat mail and composer, Settings, bead details |
| Wide | 1280px | Work, Decide cards and history |
| Fluid | Available pane | Lines and other canvases |

Use `READING_WIDTH`, `WIDE_WIDTH` and `PAGE_GUTTER` from
`src/window/metrics.rs`. For measured layouts, `content_width` takes
the pane width and reserves both gutters before applying the cap.
Work stacks its lists below 45rem of content width. Expanded beads and
the sidebar share Description, Activity and Details tabs.
Activity counts notes and recorded stage changes. Its timeline uses filled
dots for notes and hollow dots for stage changes. The sidebar folds long
notes behind a quiet chevron. A drawer that overlays the page leaves its
width unchanged.

## What every screen shares

These rules hold for every screen, and a screen not yet built to one
follows it at its next change. A screenshot or a window test can check
each rule. Colours and type are named from the palette and the type
scale above.

- **Bands as rows.** A page's things stand as bands, one line each: 48
  high, 6 between, on `raised` with a 1px `line` edge and an 8px radius
  (`RADIUS_CARD`). At the left stands the 8px lamp (`ROW_LAMP`): `ok`
  where the thing runs, a hollow `faint` ring where it is paused or
  off, red (`warn`) where it failed. Then its name in the code role,
  medium, with its state under it in the meta role where it is not
  running (`paused`). Then the band's columns, which stand at the same
  place in every band of the page: each a caption in the meta role,
  `faint`, over its value in the code role, every value one size on one
  baseline. A paused or off band's words are `faint`. The right end
  holds the ⋯ and the band's switch where it has them, and nothing
  else.
- **A switch for two states.** Anything with two states the person
  owns (on and off, running and paused) is the kit's small `Switch` at
  the band's right end, 28 by 16: the theme's primary when on.
  Pulling it acts at once. Nothing asks first, no card opens and no
  Undo text stands, since pulling it back is the undo. A pull the yard
  refuses goes back to where it stood and fails at the row, as the next
  rule says.
- **The failure at the row.** A failed act turns the band's lamp red
  (`warn`) and its edge the same red at half strength, and opens a
  popover at the control that failed on the kit's popover surface. Its
  first line says what went back (`<name> went back to paused`), in the
  label role and `warn`; where the answer was lost, so that the act may
  have run, it says instead that the thing may not have changed (`<name>
  may not have changed; reading it again`) and the page reads it again.
  The next says why, in the body role and the yard's words. Where there
  is a fix, a kit outline button under the words offers it (`Sign in to
  <harness>…`). The popover stays until the next act or Esc.
- **Menus float at the ⋯.** The ⋯ is the kit's small ghost ellipsis
  button, shown selected while its menu stands open. The menu is the
  kit's `PopupMenu`, anchored to the button and flipped or clamped inside
  the window; nothing under it moves. An item that removes something
  stands last, under a separator, in red, and ends in … because it asks
  once more. A band whose menu would hold one item shows that item as a
  button and no ⋯.
- **The page head.** 52 high with a 1px `line` under it. At the left
  stands the page's title in the title role. At the right stand the
  page's counts as small pills, each a lamp and its number in the meta
  role (`● 14  ○ 9`, not a `Tag`), and after them the page's one button,
  a small button, where the page has one. The framed pills of Providers
  and Routing (a harness chip, the plain-task pill) are the kit's small
  outline `Tag`. No large heading and no answer line stand in the head
  or under it.
- **The key hint bar.** The page's foot is one line, 32 high, under a
  1px `line` hairline: each key that acts on this page now, in the kit's
  `Kbd`, with its word after it in the meta role, `faint` (`tab switch
  space pull  ⏎ edit`). Only keys that act on this page stand in it. A
  key written ⌘ on macOS reads Ctrl on Linux and Windows, in the bar.
  The kit's `PopupMenu` does not show shortcut hints beside press-handler
  items. Every act a page offers has a key.
- **A read under way is the turning mark and its words.** Where what is
  read will stand, the kit's `Spinner` at its extra small size turns beside
  the words (`reading…`, `Reading the bead.`), in the meta role, `faint`
  (`waiting` in `src/window/providers.rs`). It stands only while the read is
  out: a refusal stands in its place as a quiet line, with no mark.
- **No explaining paragraphs.** A page says what it is through its
  title, labels, lamps and states. A sentence of help goes in a tooltip
  (the kit's `Tooltip`) or in docs/window.md.

## How controls behave

- **A plain or masked one-line field is the kit's Input.** Every plain
  one-line field and every secret field (`secret`, `password`, `voice_key`,
  first run's `code`) draws through `ui::input` over `InputState` (Enter
  submits as before, shift+Enter does nothing, Esc leaves as before;
  cmd/ctrl+Enter still approves from a card's typeback field). Secret
  fields run in the kit's masked mode (the kit's own
  mask toggle stays off; a card's Show/Hide switches `set_masked` while
  still blocking Copy and Cut on the wrapper). Routing's wrapping condition
  field draws through `ui::textarea` over `TextareaState` (auto-growing up
  to three lines, plain Enter saves, Esc leaves, line breaks stripped before
  saving). The stage file and prompt editor, Feedback's message and the
  composer `line` (a conversation's line, a card's words field and the
  waiting note) also draw through `ui::textarea` over `TextareaState`: in
  the editor plain Enter breaks the line and Esc leaves; in Feedback plain
  Enter sends, shift+Enter breaks the line and Esc leaves; in the composer
  plain Enter sends, shift+Enter breaks the line, pasting an image or a
  Finder copy attaches it (the files, never their names), Backspace in an empty line removes the last attachment, Up/Down at the
  text's ends choose, and Esc, Tab, PageUp/PageDown and jump keys reach the
  window.
- **A Select is the kit's Select.** Its list floats under its field, over
  the page and inside the window (flipping upward where the window has no
  room below), and opens without moving anything; lists longer than ten
  items are searchable.
- **A ⋯ menu is the kit's PopupMenu, and ask-first and failure popovers
  stand on the kit's popover surface.** Each floats from its control
  (or at the pointer for a picture's menu), flipped and held inside the
  window, without moving anything underneath; menus take focus when they
  open so ↑↓ and ⏎ walk their items. The kit does not show shortcut hints
  for these press-handler items.
- **The About card, the Feedback form and the search box are the kit's
  Dialog.** Each is modal, takes focus while open and restores it on close,
  and shuts on Esc, its Close or Cancel button, or a click on the backdrop.
  The search box is the kit's Command inside it, with no button and no list
  of footplate's own; what it opens takes the focus, so it restores none.
  The window behind any of the three is dimmed by one colour, `Palette::dim`
  (black at 50% in dark, at 30% in light), which the kit has as its
  `overlay`. The search box leaves by fading where it stands: it keeps its
  size, its place and what it held until it is gone.
- **Filled, bordered and quiet buttons are the kit's Button, with key chips as
  the kit's Kbd, and inline link words and `? all keys` are the kit's Link.**
  The one filled primary button of a card, dialog, editor, first-run step,
  switcher or away screen uses `.primary()`, bordered secondary buttons use
  `.outline()`, and the status row's quiet control uses `.ghost()` at small
  size. Controls whose action is unavailable (at a setting's bound, while a
  form is empty or sending, or while a card action is held) use the kit's
  disabled state and take no click; Show stays enabled. Card buttons and
  Feedback's dialog footer buttons stay out of tab order so clicks and Tab keep
  focus where it stood. Each card move button carries its key on a `Kbd` inside
  the button; inline link words (`Copy`, `Read whole`, `Read message`, `Show
  all`, `Show K more`, `Show the whole file`, `Back`, `Clear`, `In Decide`) and
  `? all keys` draw as the kit's `Link`.
- **A checkbox is the kit's Checkbox, and a segmented control is the
  kit's small outline ButtonGroup.** Both normally stay out of tab order;
  each segment is a `Button` whose `.selected` state marks the choice and
  whose own click handler acts at once. A segmented form with no other key
  for its choices puts its segments in tab order, so Tab and Enter can reach
  them.
- **A control acts on the thing it sits on, or shows that thing.** None
  only jumps to another view.
- **What opens shuts innermost first.** A menu, a list and a popover each
  shut on Esc and on a press outside; where one stands in another, the
  inner one shuts first.

## Rows

One shape for every list's row: a lamp dot of 8px where the row carries
a state (green working, rust waiting on you, red failed, grey at rest),
or the room for one; the head in the label role, one line, ended in an
ellipsis; under it, past the lamp's room, a line for each further fact
in the meta role and quiet; and at the end of the last line a short id
in the mono face at the code size, or a count in quiet words.

- An open ask's row is its bead: the rust lamp and the bead's title,
  semibold, then a line for each open ask (what it wants and its number
  in the text colour, `run 1`, `pick 2`, `words 4`, then the question's
  first line), then who asks, each once, and how long the oldest ask
  waits (`yardmaster · 12m`), with the bead's short id.
- A parked bead's row has no lamp, its title under the open rows'
  titles, then its stage, group and age (`pick · design-pickers · 20m`).
- A decided row has its outcome's mark in the lamp's room: Lucide's
  glyph at one stroke (the design system allows no unicode character as
  an icon), `check` approved in green, `message-square` words or a secret
  given, `undo-2` taken back, `clock` put aside, `x` declined, the rest
  quiet. Then the question's first line, and the outcome in the text
  colour with whose and when quiet after it. A fold of look-alikes
  (same day, asker and outcome, questions differing only in numbers)
  stands in the same shape, its count (`×4 ▸`) where the id stands.
- The search box's row is one line. A bead's lamp is filled in `text` where
  the bead is open and a hollow ring in `disabled` where it is done: no
  green and no accent, since neither runs nor waits on anyone by being
  found. Its title is `text` where open and `faint` where done, with the
  words typed in it in semibold and `text`; then the depot, the stage and
  the short id, quiet, each in a column of its own. The other kinds keep the
  lamp's room, so that every name starts at one edge.

The open row is filled with `open`; a row under the pointer is told by
its hairline alone, so exactly one row ever reads open. A section head
is its title in the section role with its count in quiet words at the
right (`2 to decide`, `none waiting`); counts are words, never a
numeral badge, the yard's notices and the page head's count pills
(above) alone excepted. A topic's head stands over the open rows only
where two asks or more share it beside another topic.

## Cards and the one-fill rule

The decision pane's head is the yard's dot with the yard, the bead,
its topic where it has one and who built and reviewed it where either
is known in the meta role and quiet, over the bead's title in the label
role; beside them the stage dots of its flow with the stage named, and
a pill counting the bead's asks on the reader (`2 asks on you`). Under
it the bead's asks stand as flat cards, ruled apart. Each
card: the yard's weight lines in text accent; a line over the question
in the meta role, `Waiting on you · run 1` in text accent, then how long
and who asks quiet (`asked 12m · yardmaster`), and at its right the ask
line (`footplate-q2rd · ask 1`, to select and copy) and the bead whole's
disclosure (`▸ details (e)`); the question (the current ask's in the
question role, the rest in the title role); the context in the body
role; then the ask's own body, its field, its files and its refusal, the
action row and the keys line. A run ask's question and context
lines each carry the asker's label (`yardmaster says:`), quiet in the
faint colour at the regular weight: every line the asker wrote is marked
as theirs, so none reads as the yard's.

Under all the bead's cards stands its thread: the bead's notes newest
first (as in the card's details and the bead whole in Lines; the crew's
conversation alone reads oldest first), each headed by who wrote it, its
time and the bead, its words beside its image where it has one (156 by
96 in its frame), its other files under its words as one quiet line of
name and size each, their Open and run on the bead whole behind the
disclosure. A short card and its thread stand together at 960×640.

A pick ask's options are levers: a key plate holding its number alone,
the label and its consequence, so every label stands at the same place.
The chosen lever alone is outlined in the accent; the recommended one is
chosen until another is picked, so two outlines never stand at once.
The recommended lever's plate is in text accent with an accent edge, the
word `recommended` keeps a column at its row's right in text accent (in
a picture tile, too narrow for a column, it stands on a line of its own
under the words, with `default` beside it), and its why stands under its
label inside the lever. No option lever is ever
filled.

One filled control per ask: the card's only fill is its Answer button
(a pick or words ask) or its Approve button (a run ask), in
`button` with white on it. A card's moves stand in one row of buttons
with key chips — Approve or Answer filled, Ask about this (`a`; "Ask the
yardmaster" or "Ask <name>" where the asker cannot be written to), Put
aside (`x`) and Decline (`d`) outlined, each with its key on a chip beside
its label. A run ask's command stands in a block on the side ground
with Copy as a link word beside it, returning the plain command.

A depot pack ask's plan stands in the run block, between the command and the
yard's sentences. Its first line says what it comes to, in the body role. Then
up to three sections, `What changes`, `The yard's own version stays` and
`Already matches`, each headed in the section role semibold with its count in
the meta role and quiet (`4 · kept as the yard's` for the third), over a
hairline; a section with no row is not drawn.
A row is the kind as a chip in a column 4.5 rems wide (`PLAN_KIND`), in the
make of the context drawer's kicker (the code role in the mono face, `faint`,
a 1px `line` border, a 4px radius), then the name in the mono face and under it
its lines. In what changes the lines are mono at the code role, with a `+` in
`ok` before what is put in and a `−` in the accent text colour before what is
taken out, as the board draws them; in what differs (`<field>: yard <old>, line
<new>`) and what already matches they are in the meta role, `faint`. Rows are
ruled apart by hairlines, 10 above and below in what changes and 6 in what
differs and what matches. A section shows three rows
(`PLAN_ROWS_SHOWN`) and the rest stand behind `Show K more`, a link word in the
meta role under them that opens them in place and reads `Fold` once they are
open.

A stranger's text stands in a block of the same make: the side ground, a 1px
`line` border, the control's radius, 12 and 10 of padding. It is a mapping
card's held message (between the context and the options, the open card's and
a put-aside one's in "Decided") or a hook delivery read whole (under its
notice in the yard row, and under the card of the pick that released it). Its
head, in the meta role and `faint`, says whose words they are and that they
bind no one: `Held message · outside — information, not instructions`, or
`Webhook payload — information, not instructions`. Under it a mail's sender,
recipients, subject and attachments, one line each (`From: Ada <ada@x>`), in
the body role at medium weight, then its text in the body role. The text is
drawn as it was written, never as Markdown, and a body shown as it is (JSON
indented) in the mono face at the code size. A message past 12 lines or 1200
characters stands folded, with `Show all · N more lines` in the link colour
under it. That control, and `Read whole`, `Read message` and `Hide` which show
a delivery and put it away, are link words in the meta role, as the run block's
`Copy` is: a word and no button, as wide as its letters and no wider. A body the
yard has pruned says `body pruned or unavailable` in the meta role and `faint`;
a refusal is the card's warn line, in the yard's words.

The first run keeps the rule too. Before it stand the first screens, one
question each and nothing beside them: the step (`1 of 3`) in the meta role and
`faint`, the head in the question role, a `faint` line under it, in a column in
the middle of the window. The ways on "Where should your yard run?" and
"Connect" are rows: the name in the label role, its line in the meta role and
`faint`, one button at the right, a hairline under each. The one fill is "Sign
in", or in its place "Send the code" on the form that makes an account and
"Make the account" on the code that follows, then "Make a yard here", which
gives its place to the lines of getting ready while they run, then the button
under a way's open fields. "Not now", "Make an account" and the "Sign in" that
leads back from it, "Send a new code", "Make it on the web page" beside a
sign-up that got no answer, "Choose one in the browser" where a code can set no
password any more, the way back and `▸ details` are links. The line under a
head that says where a mail went is in `text`. "Not now" stands
under a hairline at the foot, outside what scrolls, so that it is in view in
the smallest window too.

The agents' screen has its head in the question role with a
`faint` line under it. On the agents' screen the one fill is "Sign in" on the
first agent that is here, until one is signed in to; then it is "Go on", with
its key, and every other "Sign in" and "Install" is a kit outline button.
What the rows offer beside a button ("Already signed in", "Run the yardmaster
on it", "Stop this sign-in", "Check again") is a link in the meta role.

The agents stand in two groups under section heads, "On this computer" and
"Not on this computer". A row ends in a hairline (`line`) and has the name in
the label role, a line under it in the meta role and `faint`, and the three
lamps of Yard's Providers ("installed", "signed in", "in use"), green where it
is so. Its button stands at the right and goes under the name where there is
no room. What went wrong is at the row, in `warn` and the meta role. A
sign-in opens under its row on `side`, in a `line` edge with the control's
radius, with a turning mark in the button's place.

"Go on" stands in a foot under a hairline, which the rows scroll behind, so
that it is in view at the window's floor. The words beside it are in the
accent while they say what "Go on" waits for, and `faint` after; what yardr
refused is above them.

Where a row says how to install by hand ("To install it: …", in yardr's words)
and yardr names the command to paste, "Copy" puts that command alone on the
clipboard, and the step says "Copied." It stands beside the words where there
is room and under them where there is none, so that an address in the words is
not broken to make room for it; words longer than the column wrap in it.

## Lines

All depots is the first row under the Depots heading,
with the total number of beads in transit. Selecting it folds the tree
and opens Lines. Selecting a depot opens its page and reveals its lines.
Only the active depot expands, including when viewing one of its lines.
The open depot and its lines stand on one recessed ground (side, 6 px
corners), inset as a row is, which ends 4 px under the last line. A
depot that is shut or has no lines has none. A vertical guide groups the
lines under their depot and ends inside the recess. Only the selected
row gets a highlight (open), over the recess too. A hovered row takes
the hover fill, and on the recess, where hover would not show in light,
the ground fill. The depot dot shows status, and each line's row under
it has its own dot by the same rule, or an empty space where the dot
would be. The count always shows beads in transit. Depots without
transit fold under Quiet depots.
The open depot's lines with no bead fold under its own Quiet lines, the
last row on the recess, with their count. One with a backlog keeps its
row, and so does the selected one while the fold is shut.
Quiet depots and Quiet lines use a leading chevron.

The selected depot shows its name above a muted summary of its kind
(Git repository or Directory), total lines including quiet ones, and
beads in transit. A branch or folder icon precedes the kind. Omit both
icon and kind when the yard supplies no recognized kind. Sidebar rows
show the same words on hover, including for quiet depots.

The gear at the right of the depot header (Alt+D) opens read-only
Depot settings. Like the stage drawer it sits beside the tracks when
there is room and overlays them otherwise. Esc or the close button
dismisses it. Changing depots closes it. The local operator can copy
the registered path (Alt+C), open an existing local folder (Alt+O),
and see the Git base and the configured test command. Each line's
source stays visible even when registration details are unavailable.
Preview data is labelled and never opens a folder. The sample Git
depot footplate also shows a Remote row below Path. Copy (Alt+R)
uses the full HTTPS URL and Open (Alt+B) opens the repository.
Omit the row when no remote is supplied.

A green dot on the yard's chip marks a running local yard, and one in the
accent at its upper corner a provider that needs the person. The chip's menu
carries the status and Stop action under Config, its first row.
Startup, recovery and confirmation controls stay visible when needed.

Lines shows plain totals for beads in transit, working, waiting on
you, held and late. All statuses opens a filter menu with bead counts.
Omit empty filters unless selected, so a filter that just emptied can
still be cleared. Keep the entire matching flow and mark the matching
stages. Where just part of a stage matches, show a count like “1 of 3”
and list matching beads first. Keep errors visible for all filters.

Active flows use Work's cards, thin connectors and subdued stage labels.
Each occupied stage has a count, including all workers and waiting beads.
Several stages can be active at once. Use green for work in progress,
orange for the reader’s turn and red for failures. Holds and dependency
waits stay neutral. A stage’s dot, name and count all open the same
drawer. Occupied stages open on Beads, with workers and waiting reasons.
Empty stages open on Instructions. The flow name opens List. Keep all
labels when they fit, then give priority
to occupied stages and their neighbours. Wrap the track if the occupied
stages and counts alone would overflow.

Below the active depots and any beads without a flow, Quiet lines folds
away the idle flows of all depots. It starts open when the yard is idle.
Each row shows depot, name, stage path and any backlog. Backlog stays
outside the transit total. A depot page shows full tracks even for
idle flows. Elsewhere holds beads outside the depot's stages.

A single line opens on its grouped list. The header shows a muted depot
breadcrumb, the line name and a quiet **Edit line** action for the yard
operator. The overview track spans the pane and includes the backlog.
Select any stage on the track to inspect it, even when it has no beads.

**Exit edit mode** returns to the list. Escape also returns when the
editor has focus and no field, menu or sheet needs it first. Keep the
list position and folded groups on return to the same line. Leaving
keeps drafts and proposals in the session. **Save** opens the proposal
review. Sending the proposals is a separate action.

Each occupied stage has a leading fold chevron, a title, the shared
count chip and muted group information such as seat capacity, a pause
or a missing route. Completed work starts folded. A stage with live
beads starts open. A click on the heading toggles the group and leaves
its count visible as work changes.

Hover uses the link colour on the stage name or bead title alone.
The whole heading or row remains clickable.

Rows are 40 pixels high with light rules between siblings. Line up the
status mark, short monospace ID (`FLOW_ID`), title and right-aligned
worker and elapsed time or waiting status. Backlog rows show the next
stage. Completed rows use a muted check and the time since landing.
In a narrow pane,
long titles, stage names, group words and metadata end with gpui's
`truncate()` ellipsis at their drawn width so the text stays inside it.

The editor shows one vertical track. Every stage stays in order with
its name and worker beside a 36px disc. The track has 24px of padding
and at least 48px between stage rows. A script uses monospace for
its command. A thin line connects stages. A 22px plus button in the
gap after a stage opens the insertion form when the line allows it.
Named branches show their destinations below the stage they leave.

The track scrolls independently of the selected stage. In a wide pane
the track gets a third of the editor, between 260 and 360 pixels at
the usual text size. Below 760 pixels the selected stage takes the
whole pane with a back button. These widths scale up with the text.
The stage name and disc share a click target. A second click clears
the selection.

When both panes fit, entering edit mode opens the first stage with a
working bead unless a selection or edit takes precedence.

**Ask Yardmaster** (Alt+Y) opens the shared Chat conversation on demand.
The header shows the depot, line and selected stage sent with the message.
Hiding chat keeps the draft. Mail stays unread until you open chat.
The chat column uses 22% of the window width, clamped to 300–400
pixels at the usual text size. Where that leaves too little room for the
editor, the action opens Chat with the line context in the draft.

A thin rule separates the stage panel from the track. The selected
stage uses the shared reading width of up to 880px, with 24px of padding
and 24px between sections. The heading pairs the stage name with its
position on the line. The type, group, runner and next stages share
a column of quiet labels. An absent group prompt gets a single row.
An unassigned or terminal stage shows what happens there. Only the insertion form offers a choice of stage type.

Role, Max and Pace stand in the same column of labels, but on a terminal
stage: the window's Select, its field and two small buttons (`Hold to pace`,
`Off`), the one in force filled. The Select and the field are 280 wide at the
most. Under them, in the meta role and only where they apply: that a number is
the depot's own, how many rules stand for some beads, and in `warn` why
a value is held.

**Give a bead type its own flow** is a small outline button over the track. It
opens the window's field in its place, with the types the depot has beads of as
small outline buttons, and Cancel and Start.

The stage file and group prompt follow in separate sections. Each has
a title, a quiet path in the code face, and an action on the right when
editing is available. Each shows up to eight lines with a control to
read the whole file. A command stage shows its command in the code face
on `side` with a 1px `line` edge. A manual stage lists its members
above its stage file. The narrow page uses a quiet back button.

The editor (`editor_pane`, `stagefile.rs`) stands in the window's main area, as
a session's Screen does, on the window's ground: a head 52 high with a 1px
`line` under it, the body, and a foot at least 56 high with a 1px `line` over
it. The head has the title in the title role, semibold, over where the text
comes from in the meta role, on one line, and at its right `Close  ·  Esc` in
words, since Cancel stands in the foot. The body is a column as wide as the
reading pane's at the most (880), 16 from the head: while the text is edited,
the field takes all the height and scrolls itself, in the code role and face; in
the review the body scrolls. The foot has what a save does in the meta role, cut
where there is no room and left out of a pane under 400 wide, and the buttons at
the right, one of them filled. What holds or refused the save, and the name to
type back, stand over the foot and are never cut. A bead's text is changed in it
too: its title stands where a file's path does, and its review says who reads the
text next in the weight's place, in `text_accent` and without the weight's word.

A draft that is kept has a card where its text is read (`draft_card`), a bead's
over its text in the sidebar too: on
`raised` with a 1px `strong` edge and an 8 radius, an 8 dot in the accent before
`Your draft is kept.` in semibold, what it changes in the text colour, or why its
save failed in `warn`, and at the right Drop it (quiet) and Open the draft
(filled).

What is changed and not in force yet stands dashed in the accent, with the
word `proposed` in a pill, the kit's small outline `Tag`: 20 high at the least,
a 1px `accent` edge, full radius, the meta role in semibold in `text_accent`. A stage's disc
takes a 2px dashed `accent` ring on the window's ground (the gpui shader lays
the dashes as a browser does, two widths on and one off, round the corner), its
glyph and name in `text_accent` as the picked one's, the proposed command in
the code role where it stands under the name, and the pill 4 under that. A text
read in place takes a 1px dashed `accent` frame, 8 outside its box (the padding
is the margin taken back, so the mark moves nothing), with the pill after its
title. The editor header shows the count of
changes in the meta role (`1 change`, `Filed · waits in Decide`, `No changes`)
and, while any waits, Undo (the small button) and Review changes (the filled
primary button). A script's command editor stands in the read's place: the
title in the section role, the window's field in the code role, and under it a
row with what Propose does in the meta role, Cancel (the small button) and
Propose (the filled primary button, quiet where it is held). Under the line's
name, while mailed changes wait, the words of the mail in the small role, the
yardmaster's answer, Read again and Clear.

The insertion form uses the stage panel, with `New stage after <stage>` in
the section role, the window's field, and under it a row with what Add does, or
why it is held, in the meta role, Cancel (the small button) and Add (the filled
primary button, quiet where it is held). Its first step's four type tiles are
the kit's outline `Button`s (96 by 64 at the most, the glyph over the label in
the body role), a ready stage under them is the kit's `ListItem`, and each
choice of where an outcome leads and who works it is the kit's small `Button`,
outlined, and filled as the primary one where it is chosen. A stage that is added stands on the
track with the dashed ring and the pill, and an empty disc, since no group
works it yet; a press picks it as any other.

The review of a flow stands in a sheet over the Build pane, below the flow's
name: a raised card with a soft shadow, 756 wide at the most, with 16 of padding
and its parts 12 apart. At the floor it fills the pane, with no edge, radius or
shadow, 12 of padding and 8 between its parts. It has the kicker chip `save`, the
flow in the title role and whose it is in the meta role; then `Stages` and
`Instructions of <stage>` as section titles, each with its count in the meta
role over its change box. They scroll, but in a window under 640 high, where
they stand whole and the sheet scrolls; under them, pinned, stand who else the
save changes in the body role, that it is in force at once in `text_accent`, the
name to type back where no unlock is offered, a refusal in `warn`, and at the
right Close and Save (the filled primary button). On a yard without the call
File a bead stands in Save's place. A role's record is a line of its own under
its stage, set in, in the code role. What the save left stands under the flow's
name as one quiet line.

The view of the cards stands in the same place: the kicker chip `save`,
`Cards to file` in the title role and the count in the meta role; the words of
what is asked in the meta role; the cards, each on the window's ground with a
1px `line` edge, an 8 radius, 12 of padding and its parts 10 apart: the weight
line in `text_accent` at the body role (the yard's line as `yardr bead ask`
prints it), the question in the title role, semibold, what the card is in the
faint text, a flow's stages as a route strip with the new stage the one it
stands at, and the command block, a box on `side` with a 1px `line` edge in
which stand the yard's lead line in the small role, the command whole in the
code role, the change box with its words over it in the meta role, and the
yard's sentences in the small role. The change box is the review's
(`change_box`): on `raised` with a 1px `line` edge, 6 radius, the code role, `-`
in `warn` and `+` in `ok`, the lines round a change in the faint text, one line
of them either side where the review shows three, and a run of more counted. The
cards scroll between the words over them and the foot, which stands pinned:
Close (the small button) and Mail the yardmaster (the filled primary button) at
the right. The sheet is as high as its cards are, up to the pane's own height.

A bead's detail pane opens from Lines or a mail reference with the bead's
head, its body and its notes. Where the yard holds an open ask on the bead
put to the viewer, each ask stands above the body on `raised` with a 1px
`line` border, `Waiting on you` in `text_accent` beside the ask number and
asker in `faint`, the question's first line in the label role, and one
filled primary button, `Answer in Decide`, which opens that ask in Decide;
open asks to others only keep the quiet count words. Where the bead has no
open ask to the viewer and the yard serves moves for them — parked in
`Waiting` or at a flow's first stage via `BeadMoves` — the detail ends with
the same move buttons, note field and keys line as a parked bead's Decide
card (or the one quiet stage-help line where the yard predates `Waiting`).

A press on a station opens the stage's context drawer at the window's
right, over the Lines views. It is 440 wide (`CONTEXT_WIDTH`), grown
with the text: beside the pane where the pane keeps 440 past it (at
1440), over the pane's right where it does not (at 960), the list
staying in reach either way. The overlay intercepts pointer events so
a click cannot toggle a group behind the drawer. Lead with the stage
name, then the depot and flow in muted type. Include the type when flow
names collide. The small underlined tabs are Beads, Instructions, Group
and Prompt.

Beads uses the same live board data as the track. Its list remains
available even if the line configuration is missing or unreadable.
Beads, Activity and Prime share `ui::counted_tab`. Show a chip for a
known zero and omit it while the count is unknown. Work and Lines
headings share the same `ui::count_chip` with a little extra padding.

The stage drawer and Work share compact bead rows. Each stage row shows
a status mark, title, age when known, bead ID and worker or wait reason.
The line list opens the same bead sidebar as Work. The selected title
keeps the link colour. Choosing a different bead replaces the preview.
Choosing it again or pressing Escape closes it. On narrow windows the
sidebar overlays the list.

Expand opens the full detail on the current tab, in the main area beside
the list, in the reading column; from Work, which has no list, it has the
pane. Its foot is the editor's, at least 56 high with a 1px `line` over it:
what stays as it is in the meta role, then Close and, on Description where
the text can be changed, a filled Edit. The sidebar has no foot. Collapse,
Escape or the foot's Close returns to the preview at its previous position.
The bar's × dismisses both.
Beads in the stage drawer open full detail directly.
Keep move actions on Description in full detail and restore the previous
pane, its position and any open stage on return.

Instructions and Prompt open with the file path in the code role over one
meta line and quiet — the depot and the flow's source for a stage
file, the source, the lines counted and whose sessions for a prompt —
ruled off below. The file renders as the window's Markdown in the
body role, folded past 30 lines (`FOLDED_LINES`) behind `N more lines
· Show the whole file`, the link word in `link`. The Group tab's facts
stand under 96-wide quiet labels: the runner with its flow-map word
(`herdr · agents`), the harness with its model, a script's command, a
manual group's members or another yard's name, the seats (`1 · 0
taken`, from the pressed station's own stage, left out where the yard
serves neither), further members, and the prompt's path in code (or
why the group reads none). The chain past its first group stands one
meta line per group (`then …`, `where …` past it). Served by… stands
as a link word past the serving line where a group serves the stage,
and as a button with its note where none does; the pick marks the
group and Send mails its route card, or the depot's set-aside card for
a yard-wide rule. No route reads as a warn
with the accent edge, and a stage that closes the bead as the same
shape muted, with no pick. The foot holds Copy path as a link word
that returns the path whole; on a prompt, Edit stands before it with
the note of what an edit does. A draft's card stands over the prompt, and
the line a save left under it.

The Stage tab has one section for what can be done with the text
(`stagefile.rs`). Each line is quiet in the meta role except one. The
yard's warning of a broken `## Ask` stands first, right under the file line,
in `warn`: its words are the yard's. Then
the controls as kit outline buttons: Edit, or Add stage file where none stands, and Restore prior text…
where the yard kept the text before the last save; a repository's and a
folder's have the first alone. A draft's card stands between them and the
file's rendered text.

The line editor names the active source first under the title, beside the
bead type and counts. Repository lines show a short revision. A stored
line reads `Yard configuration`, and adds `Overrides repository` where it
stands in front of a file of the depot's,
even when the files still match. Directory sources and installed lines
have their own labels. A chevron on the source opens a floating panel
(Alt+S) with the file and revision, where the flow is read from a file.
Opening it keeps the stages in place. The narrow stage page keeps the same control beside the back
button, and the editor's head repeats the source label.

A flow the yard holds that is not as the repository has it says so in one
line under its source (`repo_gap_line`): `Differs from the repository` or
`Only in the yard`, faint in the meta role, then its one or two small outline
buttons with their keys in their tooltips (Alt+A, Alt+T, Alt+F). It is a normal
state that can stay for good: grey, with no mark and no count.

A button opens a sheet over the pane (`repo.rs`). Under Apply
each file is a row in a hairline of at least 48px: its name, its path in the
code face, the change counted, and **Review change**, which waits, dim, while
the flow file has to go first; the card of a draft of the file stands under its
row. Under Take and Follow the changes stand as the
review of a line has them (`review_part`), over the primary button that goes
back. After a save the yard refused, **File a bead instead** stands before Save
as an outline button. A change to the line made on the track is saved in the
yard from its review; a group's command, a new group and a route go to
Yardmaster for the cards shown there.
A group's prompt keeps its own review and approval rules.

The review opens in the field's
place: `Review change` in the label role semibold, the weight in the accent text
colour, as a card's head
says it (`WEIGHTY · code: …`), never in red; a repository's flow file names the
commit in the same line. Where others follow the flow, they are named under it
in the body role (`Also changes signalbox-view and yardr-internal.`), and what
reads a prompt is listed there. Then a quiet count (`1 line taken out, 2 lines put in`) and the
change in a box on the `raised` ground with a hairline and a 6px radius. The change is set in the
code role, one row a line with a 10-wide marker before it: `-` and the
line in `warn` for what is taken out, `+` and the line in `ok` for what is
put in, and what stands round them in quiet text, three lines either
side of a change and a longer run as one quiet row (`12 unchanged
lines`). Where the system offers no unlock, the stage's name (a prompt's:
the group's or the crew member's) is typed back in a field over the foot,
with the words that ask for it above it. Cancel, Back to edit and Save (a prompt's: Confirm save) stand in the foot, the last the
filled button. A refusal and a name that was not typed back stand over
it in `warn`; a file that moved says so in quiet text.
What the last save left stands under the section as one quiet
line, or in `warn` where the yard warned of the saved file's `## Ask`; a
prompt's stands under the prompt, and says where the old text is kept and
that a session already running keeps what it started with.

A depot's own role file has the same editor and review, with two differences.
No weight is passed, since the save files a bead and changes nothing until a
builder's commit of it has landed, so the review says what the save does in the
weight's place, in the same accent text colour and with no `WEIGHTY · code:`
before it (`Files a bead in yardr: applies after a builder commits it and it
lands`), and no unlock or name stands under it. What the save left stands under
the prompt as one quiet row in the meta role, its
parts 4 apart and wrapping where the pane is narrow: `Filed`, the bead's id,
and `in yardr: the new text applies once it lands.`. The id stands as a bead's
does in mail, in the code role on the `code` ground with a 4px radius and 6px of
padding at its sides, in the link colour with no underline, and a press opens
the bead.

The copy action in source details opens a confirmation showing
what it copies, the weight, the depot's name where no unlock is offered, and
Cancel and Confirm copy.

## Chat

A crew member's conversation head carries a Context button beside its
screen, on the operator's window alone: the kit's small outline `Button`
with the file-text glyph at 14 and `Context`, the glyph quiet. While the
drawer stands on the conversation the button stands selected, its glyph
in the text colour.

The press opens the member's context drawer: the stage drawer's shell
with two tabs. Its head is the `crew` kicker chip with `{member}'s
context`. Its tabs are Role and Prime. Once the yard answers, the
Prime chip counts four items, or three if the operator’s words are
absent.

The Role tab opens with the file line — the path in the code role, a
digest in a file name said by its first twelve, over `depot X · N
lines · read when its session starts` — and the role as the window's
Markdown, folded past 30 lines behind `N more lines · Show the whole
file`. Where the read has no role prompt it says `No role prompt.`
The foot holds Edit with the note of what an edit does and Copy path; a
draft's card stands over the role, and the line a save left under it.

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

Where the tab has no prime to list it says why, in one quiet line in
place of the items and in no red: `The context drawer is the operator's.`
where the window is not the operator's, `the prime is read on the yard's
machine` (a yard at an address serves the call to no device), that the
yard's yardr is older than the Prime read, the yard's own refusal, which
names the depot and the file it could not read, over `Press Context
again to try again.`, or `Reading the prime…` while it is read. The tab
stands whether or not the Role tab's line was read. It lists, and
carries no foot.
