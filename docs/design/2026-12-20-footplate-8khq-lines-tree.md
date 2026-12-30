# A Lines tree that shows where a depot's flows end, what is selected, and what is on you

Design footplate-8khq, proposed 2026-12-20. A proposal as it was decided on, not a description of what the code does today; the decision is on the bead.

Design for bead footplate-8khq (flow `design.design`, stage `draft`). footplate is the yard's native window. Lines is its third mode, the one that shows the yard's work as a timetable. Its list column (mckean's "sidebar") is a tree: the yard's Overview and Arrivals, then each depot that has beads in transit, with the open depot's flows under it, then the beads that travel with no flow, then the depots with nothing in transit. A depot is a repository or a directory the yard works in. A flow is a depot's line of stages, and a bead in transit is one past its flow's backlog. The lamp is the 8-pixel dot at a row's left. Its meaning was settled by footplate-3dx6: fault (red) before on you (rust) before moving (green) before another person's turn (grey). "On you" counts the beads that wait on the person reading. See `docs/glossary.md` in the yardr repository for the rest of yardr's words.

The pictures are in `2026-12-20-footplate-8khq-lines-tree/`, all at the window's floor width, 624 by 800, drawn at scale 2:

- `before-dark.png`, `before-light.png`: today's window, shot on the Mac by `scripts/shot-mac.sh lines-tree <look>` with `SHOT_SIZE=624x800` at commit 33e610d.
- `after-a-dark.png`, `after-a-light.png`: direction A, recommended.
- `after-b-dark.png`, `after-b-light.png`: direction B.
- `after-a-shut-dark.png`, `after-a-shut-light.png`: direction A with yardr collapsed while contributors.pr stays selected (3.2).
- `mock.html`: draws them. `mock.html?f=a&t=dark` is one frame, `&s=shut` draws it with yardr collapsed, and with no query it shows all six. Its colours are footplate's palette, each named with its yardr-design token. Only the list column is the proposal: the rail and the pane are copied from the shots so that the eye goes to the column.

Every picture is the `lines-tree` state (below): yardr open, contributors.pr selected, design.design with 17 beads in backlog, three flows with nothing in them, and yardr.dev right below yardr.

## 1. The question

mckean, by mail on 20 December 2026: "Make the Lines sidebar easier to scan. I find the submenus confusing. In the narrow sidebar, with yardr expanded, it's difficult to tell where its flows end and the next depot, yardr.dev, begins. I want to see where I am and what needs my attention at a glance." He asked for disclosure chevrons in a column of their own, separate from the dots. Child flows should have a clear indent and a subtle tree guide that ends before the next depot. Depot names should be semibold and flow labels a step smaller. The expanded group should sit on a recessed background, and only the current destination should be highlighted, "so expansion and selection read differently", with the depot overview still reachable. He asked for quieter text for inactive flows, grouped under a counted "Quiet flows" disclosure, while selected flows, work that needs attention and backlog stay visible. "No flow" and "Quiet depots" should read as entries of their own. Counts should line up, "on you" should be easy to find, and the row should not repeat what the main pane already says. All of it should use yardr's tokens and keep the keyboard and focus clear. He asked for before and after pictures, light and dark, in a narrow window.

## 2. What exists today

"Today" in this document is 20 December 2026, commit 63d60a3, the base the design was drawn on. The column has changed since, and 2.11 says how.

### 2.1 The column, top to bottom

`Footplate::list_timetable` (`src/window/arrivals.rs`) draws the column. From the top:

1. Overview (`arrivals_tree_row`), with the yard's count in transit and the line "every depot's flows".
2. Arrivals (`eta_tree_row`), with the line "when each bead is expected".
3. The section head "Depots", counting the rows under it (`section_head` in `src/window/ask.rs`, `with_beads_words` in `src/window/words.rs`). No flow is one of the rows it counts.
4. Each depot with beads in transit (`depot_tree_row`), followed by its flows, but only while it is open (`open_depot_flows`, `flow_tree_row`).
5. No flow (`no_flow_tree_row`), where beads travel with no flow, with the line "beads moving with no stages".
6. "Quiet depots N" (an inline head in `list_timetable` with `fold_chevron` from `src/window/ui.rs` at its right end). It folds `quiet_tree_row` for each depot with nothing in transit (`Model::quiet_rows`, `src/model.rs`). Each quiet depot that is open shows its flows under it too.

### 2.2 One row shape

Every row is `lines_row` (`src/window/arrivals.rs`). It has a lamp column of `ROW_LAMP + ROW_LAMP_GAP` (8 + 8 px, `src/window/metrics.rs`), then the name at `TYPE_LABEL` (13 px) with the count or state at `TYPE_META` (12 px) at its right in `right`'s colour, then an optional faint line under the name. `tree_row` is the row's shell. It has 4 px of margin and 8 px of padding, the `open` fill where the row is open, and a `line` hairline under the pointer. It opens its row with `Footplate::select`. Flow rows add `SUB_ROW_INDENT` (22 px) of left padding. Nothing draws a guide line.

### 2.3 Open, expanded and selected are one thing

A depot has no chevron. Its flows show only while the depot is open, which `depot_open` defines as: its board, one of its flows, or a bead opened from its board is selected. The depot row then takes the `open` fill as well. So with contributors.pr selected, both yardr's row and contributors.pr's row are filled (`before-dark.png`), which is the confusion mckean names. Opening another depot shuts yardr's flows, so the tree can never show two depots' flows at once. A bead opened from a flow does not count, so opening one from contributors.pr shuts yardr's flows too, although `bead_back` still names the flow it came from.

### 2.4 Flows: moving and quiet

`Model::moving_flows` and `Model::quiet_flows` (`src/model.rs`) split a depot's flows by `Model::flow_travelling`: a quiet flow has nothing past its backlog. `open_depot_flows` lists the moving flows first, then the quiet ones. A quiet flow has no lamp, and its right side says "N backlog", or "quiet" where its backlog is empty too. In the shot, design.design says "17 backlog" and by-hand, type/hand and type/release each say "quiet": four rows that look the same as the moving flows above them.

### 2.5 Counts and words

A depot row's right side is "N on you" in `text_accent` where beads wait on the reader (`Model::depot_on_you`, `on_you_words`), and otherwise its count in transit in `faint`. Its line under the name repeats "N in transit · M flows moving, K quiet" (`moving_quiet_words`, `src/window/words.rs`). The depot's board, which a press on the row opens, says "N in transit · M flows" in its own head (`src/window/arrivals.rs`, the depot section head), and its flows stand there as tracks. A flow row's right side is its count on the reader in `text_accent`, else "N working", else its count in transit, else its backlog. The counts are in proportional figures, so "10", "2" and "17 backlog" do not share a right edge digit for digit.

### 2.6 Lamps (footplate-3dx6)

footplate-3dx6 landed at 63d60a3, this design's base, and the before pictures draw its rule. `line_counts` and `depot_lamp` (`src/window/words.rs`) order a flow's and a depot's lamp fault > you > moving > turn, and `lamp_color` paints them `warn`, `accent`, `ok` and `strong`. In the state, yardr and its default flow are green, contributors.issue and contributors.pr are grey (a person's turn), and yardr.dev is rust, with its one ask on jo.

### 2.7 Keys

In Lines, tab and shift+tab step the list (`Footplate::step` in `src/window/chrome.rs`, `Model::step_in`). They walk `Model::order_in(Mode::Timetable)`: one stop for Overview and Arrivals together, since both rows are `Selected::Arrivals` and differ only by the model's `departures` flag (a step lands on whichever of the two was last shown), then each depot followed by its moving flows (whether or not the depot is open), No flow, and the quiet depots while Quiet depots is unfolded. Quiet flows are not stops. Each step selects the row it lands on, so the keys' place is the selected row: the list draws no focus ring, and every list of the window works the same way. `Model::step_in` finds that place by the selection's position in the order, or a travelling bead's `bead_back`, and where the selection is in no stop it starts from the first, index 0. Quiet depots is a press alone (`toggle_quiet` on the inline head's `on_click`): no key folds or unfolds it. The up and down arrows (`ChoiceUp`, `ChoiceDown`) do nothing on a tree row: they move a card's pick or a parked bead's move (`Footplate::choice`, `src/window/asks.rs`). Left and right are bound only in a Lines view of a plugin (`src/window/line_view.rs`, its own key context), where they step the wagons. The cheatsheet's Lines rows are in `keys_for(KeysView::Timetable)` (`src/window/keys.rs`).

### 2.8 What the window keeps

The bead says expansion could be kept "in settings.json, as `quiet_expanded` is". It is not. `quiet_expanded` lives in the model and in `Place` (`src/window/state.rs`): per yard, for the run of the window, carried through a yard left and found again, and never written to disk. `empty_open` and `folded_stages`, the folds of a flow's list, are kept the same way.

### 2.9 The width

The list column is `LIST`, 288 px, narrowing to 270 at the window's floor (`list_cap`, `src/window/metrics.rs`). The pictures are at that floor.

### 2.10 The shot state

`lines-tree` is a shot state written for this design. It drew the before pictures, but it is **not on main**: a design lands its document alone, so its code was taken off this branch. It is kept as one commit, c2c8310, on the local branch `footplate-8khq-lines-tree-shot` (`tree_flows` and its arm of the states test in `src/shot.rs`, its selection in `shot_selected` in `src/window/chrome.rs`, and its line in `docs/building.md`). It needs one more answer before it can land: since b15102e, the states test (`every_state_loads_as_the_window_reads_it`) asks each state for the bead of every open ask, and this state has none for `yardr.dev-d1`. With that one answer added the test passes (tried on 3bf4d4f). The build bead brings the state in (section 6). It holds yardr with default (four in backlog, two worked in new, one in review), contributors.issue (five in triage, a person's turn), contributors.pr (two at the outside contributor's stage), design.design (17 in backlog, nothing past it) and by-hand, type/hand and type/release, each with nothing in it. yardr.dev follows, with one bead worked and one waiting on an ask to jo. Then footplate, two beads with no flow, and the quiet depots signalbox (four in backlog) and drafts. The window opens on contributors.pr.

### 2.11 What has changed since

ad9249f (footplate-x0t8, 23 December 2026), mckean's own polish of the Lines window, reworked this column after the design was drawn. Read in `src/window/arrivals.rs` and `src/model.rs` at 3bf4d4f, main now has part of the proposal:

- With a flow selected, only the flow's row is filled. A depot's row is filled for its board alone, or a bead opened from it (`depot_selected`).
- An open depot's flows stand beside a 1 px guide in `strong`.
- No row has a line under its name.
- A quiet flow's label is `faint`, and an empty quiet flow has no count.
- Quiet depots has its chevron at its left and its count at its right.
- A bead opened from a flow keeps that flow's depot open (`Model::depot_expanded`), which 2.3 says it did not.

It does not have the rest: a depot has no chevron, its flows still show only while something in it is selected, its name is not semibold, the group has no recess, the empty flows do not fold, No flow is still among the depots, and there are no arrow keys in the tree.

In four places main now differs from both 2 and 3:

- One row, "All depots", stands under the Depots head in place of Overview and Arrivals. The Arrivals row is gone, and the head has no count.
- A depot's count and a moving flow's count are always beads in transit. "N on you" is in the depot's tooltip, and its lamp is rust. "N working" is gone.
- A flow's row has no lamp.
- A row under the pointer takes the `hover` fill, not a hairline.

This document does not settle those four. Section 3 stands as it was decided on, and whoever shapes the build decides what is left of it from main as it then stands.

## 3. The proposal

The column keeps its order and its one row shape. A row gains a chevron column and a level, a depot's expansion becomes its own state, and a depot's flows split three ways. Every colour is a palette entry that is already in `src/theme.rs`, and every size is a token that is already in `src/window/metrics.rs` or `src/theme.rs`. Nothing new is read from the yard.

### 3.1 Columns

Each row is four columns, left to right: chevron (16 px), lamp (16 px: the 8 px dot and its 8 px gap, as today), name, count. The chevron column stands on every row of a level, empty where the row folds nothing, so every lamp of one level stands in one column and every name in another. A child level is one chevron column, 16 px, further in, and its parent's chevron column holds the tree guide (3.3). So:

- Overview, Arrivals, No flow and Quiet depots are level 0, beside the depots. Overview, Arrivals and No flow have an empty chevron and an empty lamp, so their names stand where the depots' names do.
- A depot row is level 0: chevron, lamp, name, count.
- A flow row is level 1: guide, empty chevron, lamp, name, count. Its lamp stands 16 px right of its depot's lamp. That step is the indent, and it replaces `SUB_ROW_INDENT`.
- The Quiet flows row is level 1, and its chevron stands in the flows' empty chevron column. Its name lines up with the flows' names.
- A quiet depot under Quiet depots is level 1, under the same guide.

The row keeps `tree_row`'s 4 px margin and 8 px padding, and becomes one line, 32 px high (the kit's control height), since no row keeps a line under its name (3.7). The chevron is `fold_chevron`, drawn at 12 px in `faint`, pointing down where the row is expanded and right where it is collapsed.

### 3.2 Expansion and selection are two states

- **Expanded** is a depot's own state, kept as a set of depot names in the model and in `Place`, as `quiet_expanded` is: per yard, for the run of the window, and not on disk. Nothing else in the Lines tree is on disk, and a set kept in settings.json would outlive the depots it names.
- **Pressing the chevron** expands or collapses the depot and selects nothing. Its press target is the chevron column and the lamp column together, 32 by 32, so the target meets the kit's 32 px. A press on the name or the count selects the row, as today: on a depot that opens its board, which keeps the depot overview mckean asked to keep.
- **Selecting** a depot or a flow, by a press or by the keys, expands that depot if it was collapsed, and never collapses one. When a yard is first opened, the selection's depot is the one expanded. In the pictures that is yardr. Collapsing the depot of the selected flow by its chevron leaves the flow selected and the pane on it, since a chevron press selects nothing. The flow's row is then hidden, so **the collapsed depot row stands for it**: it takes the `open` fill, as the row the selection is inside, with its chevron pointing right and its name, lamp and count as they are (`after-a-shut-*.png`). A collapsed depot filled says "you are in here"; an expanded depot filled says "you are on its board", and the chevron tells the two apart. The keys' place is then the depot row (3.8). Expanding it again shows the flow filled and the depot unfilled. The same holds for a travelling bead opened from a flow of a depot that is collapsed, by its `bead_back`. That is added behaviour: at this design's base a bead opened from a flow marks no depot row at all (2.3). The keys never reach this state, since ← from a flow selects its depot before it collapses it (3.8); only a press does.
- **Several depots can stand expanded at once.** Today opening yardr.dev shuts yardr. Expansion now changes only on a chevron press or on a selection inside a collapsed depot.
- **The expanded group** is the depot's row and its children, on the recessed ground (`side`, `--surface-sunken`) with `--radius-md` (6 px) corners, inset 4 px from the column's edges as a row is. A collapsed depot has no recess.
- **The selected row** alone takes the `open` fill (`--surface-pressed`), the one fill every list of the window gives its open row. The depot row of a selected flow is no longer filled. So at a glance the recess says "this depot is expanded" and the fill says "you are here". In dark, `open` is lighter than the recess. In light it is a shade darker than the recess (`#E2E2DF` on `#EDEDEB`), the same step every light list takes between the ground and the open row. `after-a-light.png` shows that it still reads.
- The hover hairline (`line`) stays as today, on every row but the selected one.

### 3.3 The tree guide

A 1 px vertical line in the depot's chevron column, centred under its chevron. It runs from the bottom of the depot's row to the middle of its last child row, and so ends inside the recess, above the recess's bottom edge, before the next depot. The selected row's fill stands over it. Its colour is direction A's or B's (3.9). A collapsed depot has no guide, and Quiet depots unfolded has one over its depots.

### 3.4 Type

- A depot's name is semibold (`--weight-semibold`, `FontWeight::SEMIBOLD`) at `TYPE_LABEL`, 13 px, in `text`.
- A flow's label is regular at `TYPE_META`, 12 px (the step below the label), in `text`.
- A quiet flow's label (nothing in transit, 3.5) is in `faint` (`--text-secondary`).
- Overview, Arrivals and No flow are regular at `TYPE_LABEL` in `text`: they are places in the yard, not depots, so they are not semibold.
- Quiet flows and Quiet depots, the two folds, are regular in `faint`, Quiet flows at `TYPE_META` and Quiet depots at `TYPE_LABEL`, their levels' sizes.
- Counts are `TYPE_META` in tabular figures (3.7).

### 3.5 Which flows fold

Under an expanded depot, a flow has a row of its own unless it folds into the depot's "Quiet flows N" row. A flow folds only if all four of these hold:

1. it has nothing in transit (`Model::flow_travelling` is 0);
2. it has nothing in its backlog;
3. nothing in it is on the reader (`Model::flow_on_you` is 0);
4. it is not selected, and no bead opened from it is (its row is not open, as `flow_tree_row` defines open).

That is what mckean's "keep selected flows, work needing attention and backlog visible" asks for. So design.design, with 17 in backlog, stays a row of its own: quiet, so its label and count are `faint` and it has no lamp, but visible. The three empty flows fold. The visible flows stand in the served order, moving first and then quiet, as `open_depot_flows` orders them today. The Quiet flows row comes last in the depot's group, with its count, and folds and unfolds its flows in place, in `faint`, at level 1. Whether each depot's Quiet flows stands open is kept as expansion is (3.2). A depot whose flows all fold shows only its Quiet flows row under it. A depot with no flow that folds has no Quiet flows row.

A selected flow that would fold, opened from Build or a bead's back link, keeps a row of its own while it is selected, at its place among the quiet flows, and folds again once another row is selected.

### 3.6 No flow and Quiet depots are entries of their own

The Depots head counts depots alone: "Depots 3 with beads" (`with_beads_words` over the depots, no longer adding No flow). Under the last depot a hairline (`line`, `--border-subtle`), inset 12 px from each side as the section heads are, ends the depots. Under it stand two level-0 entries:

- **No flow**, a row like Overview: no chevron, no lamp (as today), its name regular, its count of beads at its right. It opens the beads with no flow, as today. While none travel it is not drawn, as today.
- **Quiet depots**, a fold row: its chevron in the chevron column, its name in `faint`, its count of quiet depots at its right in the count column. Unfolded, its depots stand at level 1 under a guide, each opening its board on a press, with its backlog ("4 backlog") as its count or nothing where it has none. They take no chevron of their own: a quiet depot's flows are shown on its board.

So the column has three clear parts: the yard's two views, the depots, and the two entries that are not depots.

### 3.7 Counts and sub lines

- One count column, right-aligned, in tabular figures (`font_features` with `tnum` on the count's text). Where the face has no tabular figures, the right alignment still holds the column.
- What each row counts does not change. A depot shows "N on you" in `text_accent` where any wait on the reader, else its count in transit in `faint`. A flow shows its count on the reader as "N on you" in `text_accent` (today a bare number in rust, now in the depot row's words), else "N working", else its count in transit, else "N backlog". A flow with nothing in it has no count, since "quiet" says what the fold already says. "on you" always stands in the count column, where the eye goes down the right edge.
- **No row keeps a line under its name.** The depot's "N in transit · M flows moving, K quiet" goes: the count column says its transit, the guide and the folds show its flows, and its board says "N in transit · M flows" in its head. Overview's "every depot's flows", Arrivals' "when each bead is expected" and No flow's "beads moving with no stages" become each row's tooltip (gpui-kit's `Tooltip`). A quiet depot's "N backlog" moves to its count. So every row is one line, which is what lets the narrow column hold yardr's seven flows and the next depot in one view.

### 3.8 Keys and focus

The keys' place stays the selected row, so no focus ring is drawn in the list, as in every list of the window. The chevron is no tab stop. The kit's `--focus-ring` stays the ring of controls.

| Key | On a depot row | On a flow row | On Overview, Arrivals, No flow, a quiet depot |
| --- | --- | --- | --- |
| tab, shift+tab, ↓, ↑ | the next or previous row, as below | same | same |
| → | collapsed: expands it. Expanded: unfolds its Quiet flows, where it has one | nothing (its depot is expanded) | a quiet depot while Quiet depots stands folded for it: unfolds it. Else nothing |
| ← | Quiet flows unfolded: folds it. Else collapses the depot | selects its depot (its board), which stays expanded | a quiet depot: folds Quiet depots, the selection kept. Else nothing |
| enter | nothing: the row opened when the keys reached it | same | same |

- Tab and shift+tab walk the rows the column shows, in its order: Overview, Arrivals, each depot, its visible flows and its unfolded quiet flows if it is expanded, No flow, then the quiet depots (below). Today they also walk the moving flows of a depot that is not open, and today Overview and Arrivals are one stop (2.7): they become two, Arrivals being `Selected::Arrivals` with `departures` set, which is a change of behaviour. A step selects as today, and a selection expands its depot (3.2).
- **Where a step starts from a hidden selection.** A flow hidden in a collapsed depot (3.2) is in no stop. Its place is the stop of the row that stands for it, its depot: tab goes to the row after the depot, shift+tab to the row before. `Model::step_in`'s start therefore falls back from the selection to its depot's `Selected::Line` (and from a bead to its `bead_back`'s depot), and to index 0 only where neither is a stop. Today's fallback to 0 would send a tab from a hidden flow back to Overview.
- ↓ and ↑ step as tab and shift+tab do while the selection is a row of the tree. On a bead opened from the tree, they keep their meaning today, moving its card's pick or its moves.
- ← and → answer in the window's key context with a tree row selected. A plugin's Lines view keeps them for its wagons, in its own context.
- The two folds, Quiet flows and Quiet depots, are not stops, since neither has a pane to open and the keys' place is always an open row. Each is reached from the keys through what it holds:
  - **Quiet flows**: → on its depot unfolds it, ← on its depot or on one of its flows folds it (from a flow of the fold, ← first selects the depot, as from any flow).
  - **Quiet depots**: the quiet depots are stops whether it is folded or not, the last of the walk, after No flow. A step onto one, by tab from the last row above or by shift+tab around from Overview, selects it and so unfolds Quiet depots, as a selection expands its depot (3.2). ← on a quiet depot folds Quiet depots and leaves it selected; the Quiet depots row then stands for it, with the `open` fill, as a collapsed depot stands for its flow, and is its place for the next step. → on the Quiet depots row's stand-in, or the next step onto a quiet depot, unfolds it again. A press on the row still folds and unfolds it, as today. So every quiet depot can be opened, and the fold closed, from the keys.
  The asymmetry is on purpose: a collapsed depot has → to open it from its own row, which is a stop. Quiet depots has no row the keys stand on, so its depots stay in the walk; there are few of them and they are the column's last rows, so walking them costs little.
- "What opens shuts innermost first" (docs/look.md): ← folds a depot's Quiet flows before it collapses the depot.
- The cheatsheet's Lines rows (`keys_for(KeysView::Timetable)`) gain ↑↓ and ←→, and docs/window.md says the same.

### 3.9 The two directions

A and B agree on everything above. They differ only in how strongly the expanded group and its guide stand out, which is mckean's to choose (question 1).

- **A, recommended: the recess alone, the guide in `strong`.** The group is the recessed ground with no edge, and the guide is `strong` (`--border-strong`, `#333538` dark and `#CFCFCB` light). A `line` guide would be all but invisible on the recess in light (`#E2E2DF` on `#EDEDEB`), so A uses the one token that reads in both looks. The recess ends the group and the guide joins it, with no line drawn around it. `after-a-dark.png`, `after-a-light.png`.
- **B: the recess framed, the guide in `faint`.** The group also takes a 1 px `line` edge (`--border-subtle`), and the guide is `faint` (`--text-secondary`), the colour of the chevrons. The group's bottom edge is drawn as well as shaded, and the guide reads at a glance. It costs a second frame in the column, next to the hover hairline (the same `line` around a row), and a guide as loud as the words. `after-b-dark.png`, `after-b-light.png`.

I recommend A. mckean asked for "a subtly recessed background" and "a subtle continuous tree guide", and in the pictures A's recess alone already ends yardr's group above yardr.dev. B's frame repeats the hover's hairline around a whole group, so a framed group and a hovered row look alike.

### 3.10 What a person sees and does

In the narrow window with yardr expanded (`after-a-dark.png`): yardr's row and its flows stand on the recess, with a guide under yardr's chevron that stops at Quiet flows. contributors.pr alone is filled. design.design reads quieter, with 17 backlog at the right. "Quiet flows 3" ends the group. yardr.dev, with its chevron pointing right, a rust lamp and "1 on you" in rust at the right edge, stands below the group's edge. A hairline separates the depots from No flow and Quiet depots. A press on yardr.dev's chevron opens its flows under it, with yardr's still open. A press on its name opens its board and leaves yardr's flows as they stand. Pressing ← on contributors.pr opens yardr's board, and pressing ← again collapses yardr.

## 4. Left out

- **What a lamp means and what counts as on you.** That is footplate-3dx6's, landed. The pictures draw its rule. The grey `turn` lamp (`strong`) is hard to see on the `open` fill in dark (contributors.pr's lamp, before and after alike). That is a colour of 3dx6's lamp, not of the tree, and it is left for a bead of its own if mckean wants it.
- **Keeping expansion on disk.** No other fold of Lines is on disk (2.8). A set of depot names in settings.json would outlive the depots it names and need its own pruning. Opening on the selection's depot gives the same first view after a restart.
- **A focus ring apart from the selection.** It would make a row the keys stand on that is not open, which no list of the window has. Moving the keys without opening rows is a change to every list, not to this one.
- **Folding moving flows, or ordering flows by state.** The served order stays, moving first, so a row does not jump when a bead moves.
- **The rail, the panes, Decide's list and the phones.** Each draws its own tree or none. footplate-ios and footplate-android have no depot tree in their Lines strips.
- **A count of flows on a collapsed depot.** The count column already says what is in transit, and a second number would crowd the narrow column. The board says how many flows.

## 5. Open questions

**Question 1. Direction A or B (3.9)?**

- A: the recess alone, the guide in `strong`. Quiet, and the closest to "subtly recessed" and "subtle guide". The group's edge is a change of ground alone, which a dim display can lose.
- B: the recess framed by a `line` hairline, the guide in `faint`. The group and guide read at a glance. A second frame in the column, which looks like the hover's.

I would take A. Either way the build is the same size: B adds one border and changes one colour.

## 6. The beads it would become

One bead.

**1. footplate: the Lines tree with chevrons, a guide, a recessed group, quiet flows folded and No flow and Quiet depots apart.**

Goal: the Lines column as section 3 and mckean's direction draw it, with the same yard, the same rows opened by a press, and the same counts.

Where to look: `list_timetable`, `tree_row`, `lines_row`, `depot_tree_row`, `open_depot_flows`, `flow_tree_row`, `no_flow_tree_row`, `quiet_tree_row` and `depot_open` in `src/window/arrivals.rs`. `section_head` in `src/window/ask.rs` and `fold_chevron` in `src/window/ui.rs`. `ROW_LAMP`, `ROW_LAMP_GAP` and `SUB_ROW_INDENT` in `src/window/metrics.rs`. `moving_quiet_words`, `on_you_words` and `with_beads_words` in `src/window/words.rs`. In `src/model.rs`: `moving_flows`, `quiet_flows`, `flow_travelling`, `flow_on_you`, `quiet_rows`, `quiet_expanded` and `toggle_quiet`, and `order_in` (`Mode::Timetable`) with `step_in`. The new expanded set and the Quiet flows set go beside `quiet_expanded`, in the model and in `Place` (`src/window/state.rs`), with the code that carries `quiet_expanded` through a yard left and found. `Footplate::step` in `src/window/chrome.rs`, `Footplate::choice` in `src/window/asks.rs`, `bind_keys` in `src/window.rs` (new actions for ← and → in `CONTEXT`, which must not reach a plugin view's context in `src/window/line_view.rs`), and `keys_for(KeysView::Timetable)` in `src/window/keys.rs`. docs/window.md (Lines), docs/look.md (Rows: the tree's columns, the recess and the guide), AGENTS.md's paragraph on `arrivals.rs`, and docs/building.md's `lines-tree` line. The mock is `docs/design/2026-12-20-footplate-8khq-lines-tree/mock.html`. The shot state `lines-tree` is not on main: this bead brings it, from commit c2c8310 with the missing `Bead` answer for `yardr.dev-d1` added (2.10). The names here are those of 63d60a3. ad9249f has since replaced or removed some of them (`depot_open` and the Arrivals row among them) and already does part of what follows, so the bead is shaped from main as it then stands (2.11).

Done when:

- The `lines-tree` shot state is in `src/shot.rs` and `docs/building.md`, serves the bead of its one open ask, and passes `every_state_loads_as_the_window_reads_it`. It is the bead's first commit, so that the before shots are drawn from it.
- At `lines-tree`, the column draws as `after-a-*.png` (or `after-b-*.png`) in both looks. A window test on bounds holds that every lamp of a level stands in one column, that a flow's lamp stands one chevron column right of its depot's, and that the guide ends above the next depot's row.
- Only the selected row takes `open`, or, where a fold hides it, the collapsed depot or the Quiet depots row that stands for it. With contributors.pr selected, yardr's row has no `open` fill and stands on the recess; with yardr collapsed by its chevron, yardr's row takes `open` and the pane still shows contributors.pr (`after-a-shut-*.png`). A bead opened from contributors.pr is marked the same way: contributors.pr's row takes `open`, or yardr's while yardr is collapsed. A test reads the fills in each.
- A press on a depot's chevron expands or collapses it and leaves the selection as it was. A press on its name opens its board and expands it. Two depots stand expanded at once. The first open of a yard expands the selection's depot. Expansion is carried through a yard left and found, and is not in settings.json.
- The fold rule of 3.5 is a plain function of a depot, the selection and the reader's beads, tested for each of its four conditions, with design.design (17 in backlog) as a row and the three empty flows folded. A selected flow that would fold keeps its row.
- The Depots head counts depots alone. No flow and Quiet depots stand under a hairline at level 0. Quiet depots unfolds its depots at level 1 under a guide.
- No row has a line under its name. Overview, Arrivals and No flow carry theirs as a tooltip. Counts are right-aligned in tabular figures, and a flow's count on the reader reads "N on you" in `text_accent`.
- Tab, shift+tab, ↓ and ↑ walk the rows shown and the quiet depots, Overview and Arrivals as two stops, and ← and → act as the table in 3.8 says, tested with keystrokes. A step from a flow hidden by its collapsed depot goes to the row after or before that depot, not to Overview. Tab from No flow onto a quiet depot unfolds Quiet depots, and ← there folds it with the depot still selected. From that folded Quiet depots row, which stands for the hidden depot, tab and shift+tab go to the stop after or before that depot in the walk, and not to one counted from Overview; a step onto another quiet depot unfolds Quiet depots again. A keystroke test drives both directions. ← and → in a plugin Lines view still step its wagons. The cheatsheet lists the new keys.
- Before and after shots at `SHOT_SIZE=624x800` in light and dark on the bead, with the SHA. The macOS gate passes.

Depends on footplate-3dx6, which has landed (63d60a3), because both change `depot_tree_row` and `flow_tree_row`. The build starts from a base that includes it, so nothing blocks it, and it needs no other bead for the shot state. It takes the direction mckean picks in question 1. Lines, as estimated at 63d60a3: about +350 −150 product Rust, +300 −40 tests, +40 −20 docs, and about +200 for the shot state.
