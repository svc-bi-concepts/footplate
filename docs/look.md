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
is set anywhere. It is set at the question's size in one place, the
sign-in code of a code card, the text the person reads off the card and
types on another page: the mono face at the code role would be small for
that, and the question's size is the scale's large one. The window's root text stands at the person's text
setting over this scale; the rail's labels are fixed at 10 pixels, as
the rail carries no reading text.

## Spacing and measures

Fixed in pixels where the frame stands fixed, in rems where the words
in it set the size (`src/window/metrics.rs`). Gaps and paddings inside
a view are gpui's spacing scale (the kit's), in rems; heights, widths
and the frame stay in pixels.

- The window opens at 960×640; its floor is 624×389 (560 and the
  rail, and the 360 the rail's foot held Feedback and the gear in, with
  the 29 the Yard tile takes between them), and the rail is 64 wide
  with 52-wide tiles.
- The list is 288 wide at the usual text size, in Crew, Decide and Lines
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
  (`ROW_MARK`) in the same room.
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
- A thread picture stands in a 156 by 96 frame (`THREAD_PIC_W`,
  `THREAD_PIC_H`), the control's radius, the strong border, the side
  ground, the image scaled inside it.
- An ask's file side by side with others (a context picture or text, an
  option's tile) takes its share of the card and no less than 200
  (`ASK_TILE_MIN`); a picture stands in a frame 160 high (`ASK_PIC_H`)
  as a thread picture's is drawn, a text in the side ground no higher
  than 240 (`ASK_TEXT_H`), which scrolls past it.
- Controls stand at least 32 high; a row's padding is 8 by 6, with 2
  above and below it, so that neighbouring rows' fills stand apart; a
  section head stands at least 32 high.
- The conversation's reading column stands full width up to 880,
  centred in the pane.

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
- **The About card and the Feedback form are the kit's Dialog.** Each is
  modal, takes focus while open and restores it on close, and shuts on
  Esc, its Close or Cancel button, or a click on the backdrop.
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
  kit's small outline ButtonGroup.** Both stay out of tab order; each
  segment is a `Button` whose `.selected` state marks the choice and
  whose own click handler acts at once.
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
with key chips — Approve or Answer filled, Ask about this (`a`), Put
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

The first run's step of what the machine needs keeps the rule: its one fill
is "go on", and "install", "open its page", "check again" and the rest are
kit outline buttons. Where a row
says how to install by hand ("To install it: …", in yardr's words) and
yardr names the command to paste, "copy" is one more of them: it puts that
command alone on the clipboard, and the step says "Copied." under its rows.
It stands beside the words where there is room and under them where there
is none, so that an address in the words is not broken to make room for it.
"check again" is there while something is missing; once git, herdr and a
harness are all found it goes, and "go on" stands alone.

## Lines

The timetable's list has every list's one shape (quiet heads with their
counts, rows with the lamp's room at their left, one line under each name):
first, under no head, the whole yard's two views, the Overview row with the
yard-wide total at its right and the Arrivals row; under the Depots head,
which counts its rows with beads (`N with beads`), each active depot is one
row with its lamp, its name, and at the right how many wait on the reader in
rust, else its travelling total, and under it its transit with its moving and
quiet flows (`4 in transit · 2 flows moving, 3 quiet`). The depot that
stands open (its page, one of its flows or a bead opened from them) has its flows under its row, indented, each in the same row
shape: its moving flows with their lamp and, at the right, how many wait on
the reader in rust, else what is worked, else its travelling total; then
its quiet flows, with no lamp and their backlog, else `quiet`. Every other
depot stands as its one row. A depot's page, quiet or moving, is its section of
the Overview alone, under its own head: its
moving flows as tracks, its quiet ones a line each, and its beads in no stage
of them each a card under Elsewhere. A flow's stages as columns with a card
for each bead are its Board's. Rust on a depot or stage lamp is for the reader's
own waits alone (an open ask or a bead parked for their move, or a remark
naming them on an older yard); a stage waiting on another person's turn draws
quietly in the strong dot. Depot and flow lamps show a fault first, then
the reader's wait, then running work in green. Another person's turn shows
only when none of those applies. The No flow row stands last while beads travel
with none, then the Quiet depots head (`N`), folded until pressed, its
chevron at its right. A depot's row opens the depot's page, a flow's card
or quiet row in the pane its list.

The list's first two rows are each a view of their own: Overview, every
depot's flows as tracks, and Arrivals, the beads in transit by when each is
expected. The Overview's head is `Overview` in the title role with `N in
transit across all flows` under it, then the stats, each a pill only where
any stands: what is worked (the kit's small outline `Tag`, the running dot
after it, split by kind where two or more work, the working groups with their
seats on hover), what waits to decide in rust with the accent edge and to
move after it (each the kit's small round outline `Button`), each opening
Decide. The Arrivals' head is `Arrivals` with `N in transit, by when each is
expected` under it, and its board keeps its columns: Expected, Bead,
Platform, Line, Remark.

The panel opens with the legend of the five nodes, then one section
per depot with beads in transit. Each moving flow is a track: its
head above its stations — the flow's name with its type (`type X`)
or source chip, who it waits on with its backlog counted apart — one
station per stage but the backlog's in travel order, each a node on
the track's line with its name and its beads' chips under it (two,
then `+N`). The card reads rust-edged where any of its beads waits
on the reader. Each quiet flow is one line of its path (`a › b › T1
/ T2`, the backlog left out) with its backlog; the Elsewhere line
stands where beads stand in no stage of the depot's flows. The beads
travelling with no flow stand in their own section with its line,
which opens their list. Where no depot has a flow, the panel opens instead
with `No depot has a flow yet.`, faint, over an outline `New line…`, in a
window that may make one. Stations share the card's width down to 82
(`TRACK_STATION`), past which the track scrolls sideways.

A station's node is 14 wide: the plain crew dot, the hollow people
ring (which also draws a stage waiting on another person's turn), the
working ring, the rust fill where a fault burns or a bead waits on the
reader, the end square. A bead's chip is a 20-high pill with its short
handle in mono: rust filled where it waits on the reader alone (its
on-you set on a yard that serves `Waiting`, or its remark on an older
one), semibold where worked, red where held or stalled, and plain
otherwise — including where a remark names several people with the
reader among them. A quiet flow's name holds 150 (`QUIET_NAME`) with
its path past it.

A flow's pane opens with the depot, the flow under it and the flow's
source, with the List/Board/Build segmented at the right. Under it the
stages' strip — each but the backlog's a 10-wide knot on the track
with its name and the stages with beads named with their count —
scrolling sideways past the pane's edge; `Grouped by stage · moving a
bead goes through a Decide card`; then one group per stage with beads,
each head with its count and its group words (the group's name, then
what it waits for: `waiting on a person`, a siding's `1 of 4 to fold`
— this depot's beads against its fold — or a served group's `2 of 3
seats`; `paused` and `no route matches` say why a stage cannot move),
the backlog's rows with the stage past them (`→ next`), and the served
landing rows under the flow's landed end with their elapsed time. Empty
stages fold to one row naming them. A press on a head folds its group to
the head alone, which keeps its mark, name, count and words where they
stood and shows a chevron at its right end in the faint text (down while
the rows stand, right while they are folded); a second press stands them
again, with the pointer and the hover the other folds have. A bead that
comes to a folded stage does not open it: the count and the lamp say it
came. A row is 40 high: the
mark (the working dot, the rust dot, the backlog's ring, the landed
check), the short id in mono (`FLOW_ID`), the title, and at the
right who works it with how long it has stood. The board under the
toggle is the depot board's columns for the one flow. In a narrow pane,
long titles, stage names, group words and metadata end with gpui's
`truncate()` ellipsis at their drawn width so the text stays inside it.

Build, the pane's third view, is the kit's drawing of the line, in pixels
(`BUILD_DISC` and its neighbours in `metrics.rs`). Its head holds a Select
for the depot, 120 wide (7.5 rems), in the crumbs' place. Under it the
flow's name in the question role, 22 semibold, and one meta line. A stage is
a disc 44 across, on `raised` with a 1px `strong` edge, its glyph 18 in the
faint text, and under it the stage's name in the title role, semibold, and
who works it in the body role (a script's command in the code role), each
truncated by gpui's `truncate()` to the step's width. A "+" is a disc of
28 (`BUILD_PLUS`) with a 1px `strong` edge on the window's ground, its plus
stroked at 14 in the faint text (2.25 on the 24 grid), halfway between two
stops and half a step past the last, with a 6px halo of the ground that cuts the
line (`BUILD_PLUS_HALO`); under the pointer it takes the filled button's fill and
edge and its text colour at once, and pressed its pressed step, and nothing
moves. The one picked has a 2px
`accent` ring on `Palette::picked`, the accent at 12% over the ground, and
its glyph and name in `text_accent`. A fold stop is 56 by 44, a pill, with
its count in the title role and a › in the meta role, and its names under it
in the body role, two lines at most. The line is 2px `strong` from the first
stop's centre to half a step past the last's, under the discs, where the "+"
stands after it. A way back or on is a dashed
1.5px curve, five on and four off, of the faint text at 55%
(`Palette::curve`), its corners 20 across, its arrowhead at the stop it
reaches, its words in the meta role under it; curves that would cross
stack in levels of 40. The word over a stage's exit is the meta role in
semibold. Margins are 84 at the left of the first stop's centre and 32
past the line's end, and the step is held between 96 and 148.4; at the
floor they are 56, 16 and a fixed 100; the floor is the pane the window's
minimum leaves with no list or column beside it, 560 (`BUILD_PANE`). Nothing
stands under the track but the picked stage's panel.

The list's place while Build is open is the yardmaster's column, 300 wide
(`BUILD_COLUMN`, grown with the text as the list is) with the list's own
shell: the band and status row at its head and a 1px `line` edge at its right.
In it stands the Crew conversation as the pane draws it, at the column's
width: the head is the name in semibold with its state after it in the quiet
colour and the Screen control at the right, `changes this line from plain
words` in the small role under it, the mail under that and the composer at the
foot, whose field asks `Say what to change…` and ends in an ellipsis where
those words run out.
It is drawn where the window leaves the pane more than the floor beside it
(`build_column_fits`), and is not where it does not.

The picked stage's panel is the kit's drawing too (`BUILD_MARGIN` and its
neighbours in `metrics.rs`). It stands under the track in from the pane's
sides by 40 (16 under a pane of 600), on `raised` with a 1px `line` edge, an
8px notch at the stage's disc, the popover's shadow and 16 of padding, its
parts 12 apart. Its head is the name in the title role over a 1px `strong`
rule (160 wide), the three type tiles (96 by 64, 8 apart, or down to 64
across where the pane has not the room: the runner's glyph at 18, its label
in the body role, semibold, and the runner in the code role; the stage's own
has a 2px `accent` edge on `Palette::picked` and its glyph in `text_accent`,
the others a 1px `strong` edge), and who works it, its label in the meta role
over the group's name and its words. They stand in one row where who works it
has 120 beside the other two (632 inside the padding), the name and the tiles
over who works it where those two fit (488), and each on its own below that
(`build_head`). Under the head the texts stand in two columns of at least 240
with 24 between them, one under the other where there is not the room
(`build_widths`), each with a head of its title in the section role, its path
in the code role and, at the right, an Edit (the small button) or the read's
reason in the meta role; then its first eight lines as the window's Markdown
in the body role, and "N more lines · Show the whole file" in the meta role
with the link colour on the last. The parts that wrap are given their widths
in pixels, since gpui does not hand a row's flexing to the text inside it.
A script's command stands in a box on `side` with a 1px `line` edge in the
code role, a person's members in a column 200 wide. At the floor the panel is
a page with no edge, notch or shadow under a quiet way back in the body role,
the kit's ghost `Button`.

The sheet is a card of the same ground, edge and shadow, 756 wide and 584
high at the most, with 16 of padding and its parts 12 apart: a head with the
kicker chip (`stage file` in the code role on a 1px `line` edge), the stage in
the title role, semibold, and the flow in the meta role; the path in the code
role on `code`, with where the text comes from in the meta role; and the
editor, whose field takes the rest of the height down to three rems, over its
words and its buttons. It layers over the Build pane below the flow name;
the track and panel stay under it. At the floor it covers the page and fills
the pane, with no edge, radius or shadow, 12 of padding and 8 between its
parts.

What is proposed and not approved yet stands dashed in the accent, with the
word `proposed` in a pill, the kit's small outline `Tag`: 20 high at the least,
a 1px `accent` edge, full radius, the meta role in semibold in `text_accent`. A stage's disc
takes a 2px dashed `accent` ring on the window's ground (the gpui shader lays
the dashes as a browser does, two widths on and one off, round the corner), its
glyph and name in `text_accent` as the picked one's, the proposed command in
the code role where it stands under the name, and the pill 4 under that. A text
read in place takes a 1px dashed `accent` frame, 8 outside its box (the padding
is the margin taken back, so the mark moves nothing), with the pill after its
title. Build's head holds, between its spacer and the segmented, the count of
changes in the meta role (`1 change`, `Filed · waits in Decide`, `No changes`)
and, while any waits for Save, Undo (the small button) and Save (the filled
primary button). A script's command editor stands in the read's place: the
title in the section role, the window's field in the code role, and under it a
row with what Propose does in the meta role, Cancel (the small button) and
Propose (the filled primary button, quiet where it is held). Under the line's
name, while mailed changes wait, the words of the mail in the small role, the
yardmaster's answer, Read again and Clear.

What a "+" asks stands under the track as a card on `raised` with a 1px `line`
edge, in from the pane's sides as the panel is: `New stage after <stage>` in
the section role, the window's field, and under it a row with what Add does, or
why it is held, in the meta role, Cancel (the small button) and Add (the filled
primary button, quiet where it is held). Its first step's four type tiles are
the kit's outline `Button`s (96 by 64 at the most, the glyph over the label in
the body role), a ready stage under them is the kit's `ListItem`, and each
choice of where an outcome leads and who works it is the kit's small `Button`,
outlined, and filled as the primary one where it is chosen. A stage that is added stands on the
track with the dashed ring and the pill, and an empty disc, since no group
works it yet. Its × takes the addition back.

On a store flow on this machine, the operator sees × beside an existing
disc on hover or selection. A grey × opens the reason below the station
with one button, OK. The first stage, terminal stages, the last stage
between them and stages with open beads stay in place. The reason gives
the bead count.
A stage needs an exit to another stage.

The × centres a popover below the station. Only that disc has the
selection ring. Under `Delete approved?` it says `Beads that finish
review will go straight to merged.` With several incoming stations it says
`Beads that would come to approved will go to merged instead.` A final line names
any other depots that use this flow, with types only where a depot
uses it more than once. Cancel or Esc closes it.
Delete applies the change immediately. The station disappears and the
toast says `approved deleted.` with Undo, or `Not deleted:` and the yard’s reason.
Only proposed additions use the dashed disc and Save for stage changes.

A group's prompt is edited in the same sheet as a stage file, its kicker chip
`prompt` and its group in the title role: the editor's field takes the height
down to three rems, and under it a row with what the text changes and what
Propose does in the meta role, the hint (`Enter breaks a line · esc leaves the
field and keeps the text`) under that, and at the right Cancel and Propose.

Save's view of the cards stands in the sheet's place: the kicker chip `save`,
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
the right. The sheet is 756 wide at the most and as high as its cards are, up to
the pane's own height (an editor's is 584 at the most).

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
staying in reach either way. Its head is 52 high: the `stage` kicker
chip in the code role, the depot, the flow and the stage in the label
role semibold (the type standing between depot and flow where the flow
is typed), and the drawers' × (the kit's small ghost `Button`). Under
it the three tabs are the kit's small underlined `TabBar`.

Each tab opens with the file line: the path in the code role over one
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
the note of what an edit does, and the stage file's editor stands under
the prompt, over the prompt, with the line a save left after it, the
foot going while the editor stands.

The Stage tab has one section for what can be done with the text
(`stagefile.rs`). Each line is quiet in the meta role except two. The
yard's warning of a broken `## Ask` stands first, right under the file line,
in `warn`: its words are the yard's. Where the yard says the store flow
differs from the repository's, one line follows it, in the accent text colour
and never in `warn`, since a difference is no error (`differs from the
repository's file: …` on the stage whose file differs, `this flow
differs from the repository's: …` on any other stage of the flow). Then
the controls as kit outline buttons: Edit, or Add stage file where none stands, and Restore prior text…
where the yard kept the text before the last save; a repository's stage has
them too. While the editor stands over the stage the controls give way to it,
and the file's rendered text with them.

Where the flow's stage files come from is said once, on the flow's top line,
and under no stage: one quiet line in the same meta role, under the flow's
meta line in Build's head. Its
parts stand in a row with 8px between them and wrap onto the next line where
the pane is narrow. A repository's flow has Copy flows into yard… in the row
after the words, a small button like the stage's controls, and its
confirmation stands under the line; a store flow the yard's read says is a
copy says where the flows went and from which file and source, with the file
and the yard's command for going back each in the code role on the `code`
ground, a 4px radius and 6px of padding at its sides, as a path stands on
Build's sheet.

The editor, a stage file's and a prompt's alike, is the window's field (the
`side` ground, a hairline, 8 rems high at the least) with one quiet line of
what Save… does, and Cancel and Save…, the primary button disabled
while there is nothing to save. Save… opens the review in its
place: `Review change` in the label role semibold, a quiet count (`1 line taken out, 2 lines put in`), the
change in a box on the `raised` ground with a hairline and a 6px radius,
and under it the weight in the accent text colour, as a card's head
says it (`WEIGHTY · code: …`), never in red; on a repository's flow a second
weight of the same colour follows it, the copy's, and one sentence in quiet
text stands between the change and the weights, that the save first copies
the depot's flows. The change is set in the
code role, one row a line with a 10-wide marker before it: `-` and the
line in `warn` for what is taken out, `+` and the line in `ok` for what is
put in, and what stands round them in quiet text, three lines either
side of a change and a longer run as one quiet row (`12 unchanged
lines`). Where the system offers no unlock, the stage's name (a prompt's:
the group's or the crew member's) is typed back in a field under the weight,
with the words that ask for it above it. Cancel, Back to edit and Confirm save stand under it, the last the
filled button. A refusal and a name that was not typed back stand over
the buttons in `warn`; a file that moved says so in quiet text.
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

Copy flows into yard… opens its confirmation under the top line the same way:
what it copies, the weight, the depot's name where no unlock is offered, and
Cancel and Confirm copy.

## Crew

A crew member's conversation head carries a Context button beside its
screen, on the operator's window alone: the kit's small outline `Button`
with the file-text glyph at 14 and `Context`, the glyph quiet. While the
drawer stands on the conversation the button stands selected, its glyph
in the text colour.

The press opens the member's context drawer: the stage drawer's shell
with two tabs. Its head is the `crew` kicker chip with `{member}'s
context`; its tabs are Role and Prime, the Prime tab with how many
items it lists once the yard has answered (`Prime · 4`, `Prime · 3`
where the prime carries none of the operator's words; the word alone
while the prime is read, and where it is not).

The Role tab opens with the file line — the path in the code role, a
digest in a file name said by its first twelve, over `depot X · N
lines · read when its session starts` — and the role as the window's
Markdown, folded past 30 lines behind `N more lines · Show the whole
file`. Where the read has no role prompt it says `No role prompt.`
The foot holds Edit with the note of what an edit does and Copy path;
the editor stands under the role, with the line a save left after it, the
foot going while the editor stands.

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
