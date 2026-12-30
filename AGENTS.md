# footplate

A native chat window onto a yardr yard (Rust, gpui). Product behaviour:
`README.md` is the front door (what it is, installing) and `docs/` the
manual: `docs/yards.md` (what it talks to, setting a yard up, starting it),
`docs/window.md` (the window, the settings, notifications),
`docs/look.md` (the palette, type scale, spacing and row and card
patterns), `docs/windows.md` (Windows) and `docs/building.md` (building,
releasing, the icon, the code). Design notes: `docs/design/`. The yard's side of the
protocol (`docs/api.md`, `docs/setup.md`, `docs/doctor.md`) lives in the
yardr repository, not here. `.yardr/depot.md` holds the yard's rules for
builders.

Before changing what the window shows, and when reviewing such a change, read `.claude/skills/footplate-screen/SKILL.md`.

## Layout

Top level: `src/` the program, `vendor/gpui-pre-apple/` the pinned Apple
renderer with BGRA surface support (see `vendor/README.md`), `build.rs` (the Windows stack size and
the Mac Lines Mach helper), `rust-toolchain.toml` (Rust 1.100.1, which gpui-pre needs),
`scripts/` release, screenshot, hand-out/back, the gate's Windows check and
shell-test helpers,
`assets/` icons, the Linux polkit action and the Linux desktop entry, `docs/`
the manual, `docs/design/` the decision notes, `.yardr/` the yard's gate and,
in `security_paths`, the paths whose change always has the security review,
and `.github/` the Windows jobs (build and test, of which the gate does only
the type check for Windows, `scripts/check-windows.sh`: nothing linked, no
test run there; and the release's Windows zip), the Linux job (build and test,
which the gate does not try, or the Linux page cage proof where a run asks)
and the AUR's (`aur.yml`), `packaging/arch/` the Arch
packages (`footplate-bin` from a release, `footplate-git` from the newest
commit; its `README.md` says how they are bumped and published), `spikes/`
throwaway programs that try a provider or a dependency before the product
takes it, each its own cargo package and its own workspace,
so that neither the gate nor a release sees it: `spikes/voice-harness/` is the
GPT-Live voice session of `docs/design/2026-10-31-footplate-vqze-voice.md`, run
by a person with a key (its `RUN.md` has the command); it is deleted when
`src/voice.rs` and `src/audio.rs` take what it proved. `spikes/mac-frames/`
is the Mac Lines frame transport proof (footplate-607m). Its `RUN.md`
describes the local gpui patch, Signalbox checkout and measurements.

The window, its state and the yard:

- `src/main.rs`: opens the one window, owns the app lifecycle; draws nothing.
  It puts gpui-kit in (`theme::kit_init`), gives the application the kit's
  icons (`AppAssets`: `gpui_kit::assets::Assets`, which embeds only the kit's
  default set, behind `ExtraIcons`, the few footplate draws outside it, such
  as the composer's `AudioLines`; `every_icon_the_sources_name_loads` walks
  `src/` for each `IconName::` and fails on one that loads nothing), and opens the window through the
  kit's `Root` (`gpui_kit::open_window`), over the `Footplate` view.
  `--version` is answered before any of it, on Windows once it has attached
  to the prompt's console (a release has none of its own); the Windows
  build's smoke test runs it.
- `src/window.rs`: draws the window from the model; no protocol. It holds the
  `Footplate` view, its actions and key bindings, and its `Render`, which
  picks what the window shows (the list with the open conversation, the
  settings, the first run, the away screen) and stacks the layers over it.
  The rest is in `src/window/`:
  - `src/window/accounts.rs`: the Providers page of the Agents view at a yard
    that tells its accounts (`Providers::accounts` is some): a band for each
    provider and a line for each account (`accounts_page`, `account_line`,
    `name_cell`, `limits_cell`, `line_end`), drawn with `providers.rs`'s and
    `agents.rs`'s pieces. What a line's acts reach is `account_acts`, a
    `providers.rs` `BandActs` keyed by `account_key`, so that the walk, the menu
    (`provider_menu_entries`), the pull and its refusal are the ones there;
    `Footplate::provider_band_acts` answers these where the yard tells accounts.
    `led` says whether the yard can lead a sign-in. The rows and words are plain
    functions (`limits_said`, `line_under`, `uses`, `accounts_count`,
    `bar_keys`), tested with no screen; the width a line needs is
    `accounts_least`, by the most windows an account has (`most_windows`).
    What needs the person is `Model::accounts_needing`, each account with its
    causes, whose windows are `model::account_limits`' rows; the dots and the
    list count `Model::needing_count`.
  - `src/window/agents.rs`: the open yard's Config (the Agents view, or the
    Yard view, of the code and of this file, whose names and selectors keep
    the words), which changes no mode of work: an agent group's switch changes its limit,
    and Connection edits the web view and run base in this machine's settings.
    It opens from the first row of the menu at the yard's chip (`yards.rs`'s
    `SwitchRow::Config`, selector "switch config"), which stands for every
    window with a yard open (`yard.rs`'s `yard_open`), the yard away or not.
    That row and the chip carry one dot (`rail_dot`, `ringed_dot`) where
    `Model::needing_count` counts anything (`agents_needing`, `marked`:
    none while the yard is away), and the words of `tip`, which names the
    key, in their tooltips. `OpenYard` (`secondary-shift-y`, an application action
    as `OpenSettings` is) calls `toggle_agents`. The view
    stands in the settings' place, the yard away or not (`agents_open`,
    `agents_shown`,
    `toggle_agents`; its Agents & you entry's own fields are `operator_*`
    in `src/window.rs`, so that they do not read as the view's `agents_*`;
    `sheet_open` is either sheet, which the
    keys, the open card, the scrolls and the notifications' "in view" treat
    alike, where `settings_open` alone is what the settings' own sections
    ask), built as the modes are: a list column (`agents_list` in
    `Footplate::column_sized` at `metrics::AGENTS_LIST`, 220 where the modes'
    list is `LIST`, headed by the open yard, `yard.rs`'s `Footplate::yard_head`;
    while it shows no tile of the rail is lit, `tile_lit` in
    `chrome.rs`, and the chip has its ring; the entries the window lists on `chrome.rs`'s `row_shell`, the
    shell of a list row, each with a count line under its name from what the
    yard answered (`providers_count`, `groups_count`, `routes_count`), standing
    in a scroll of their own and not in `list_body`, whose handle keeps where
    the modes' lists stood and would be clamped to the top by a list of three)
    and the chosen entry's pane beside it to the window's right edge, drawn as
    Decide's Grants is (`talk_agents`, root `agents content`: a head with the
    entry's name and its counts as pills (`pill`; Agent groups' two are
    `count_pill`, a lamp and a number); no band of its own, the column has
    the one; no button; a foot on Agent groups alone, look.md's key hint bar,
    `key_bar`; `pane_body` and `pane_frame` are the pane's column and frame,
    which Connection's page stands in too). `yard.rs`'s `YardEntry`,
    picked in `Footplate::agents_entry` for the run of the window and not
    written to disk, names the entries; the one shown is `yard_entry`, the
    picked one or the first listed; Tab moves between those listed
    (`yard::step`), in
    `step_agents`, which `step` calls ahead of Build's check, since Build may
    stand under the view; on Agent groups it walks the bands first (`walk`,
    `Footplate::agents_band`) and goes on past either end; on Providers it walks the bands by their menu key (`walked_names`). While the view
    shows the window's keys answer in `keys::AGENTS_CONTEXT`, where space
    (`Pull`) and Copy act on the band walked to, but on Agents & you and Connection, whose
    fields take letters, in `keys::CONTEXT`.
    Every page draws its pieces as bands, as the design's direction 2
    (ladder-bands, yardr-design-8c80) draws them: `piece_band` over
    `band_shell` and a `Tone` (plain; the accent's tint and left bar where it
    needs the person; quiet where it is paused; dashed where it is a kind not
    in use), a full-width raised ground in a hairline holding a `Piece`: its
    name in the code face with its lamp and a line under it, in a
    `NameColumn` the page shares, its fields each a small caption over a value
    in the code face at one size, in the `COLUMNS` every band shares (a field
    a band has none of is an empty cell where another follows, so that the
    next stands where it does in every band; a manual group's `Members` stand
    over the model's and the prompt's columns), the face's least height and
    its room (`height`), an `edge` where it is not its tone's (the accent
    where the keys walked to it, red at half strength where its pull failed),
    and a right end: an agent group's ⋯ and switch (`group_end`), which a
    band without them (a crew member's) keeps empty at their width
    (`end_room`, `BAND_END`). A band's fields wrap to lines of their own where
    the pane has no room for one; the gap after each cell is its margin,
    since gpui places a wrapping row's items with no column gap. "Providers" is `providers.rs`'s page, in the same
    bands. "Agent groups" (`groups_page`) is a band for each group an agent
    runs in (`agent_group`: runner `herdr`, `AGENT_RUNNER`; `agent_counts` is
    what the entry and the head count) that `Model::groups` holds
    (`Client::groups`, the yard's `Groups`), in the store's order
    (`group_fields`: `harness_words`, the kind's label for a herdr group and
    the runner for the rest; `account_field` over `providers.rs`'s
    `group_account`, `crew_accounts` and `account_words`, the one place an
    account is put in words, in a column that `columns` leaves out at a yard
    that tells no accounts; the model and `prompt_words` of its config,
    "harness default" for none; a manual group's members; `group_paused`: an
    agent group's limit of 0, another's with a `paused_limit` or
    `ProviderStatus::paused` naming it), then a "Crew" section, one band
    each from `providers::crew`. An agent group's switch (`switch_on`, its
    limit in `switch_tip`) pauses or resumes it at once: `pull_group` stands
    it as pulled in `Footplate::agents_pulled` and asks
    `Model::pull_group`'s `Effect::PutGroupLimit` (`Client::put_group_settings`,
    the limit alone over the one read, unweighed), whose answer
    `Model::group_settings_read` stands in the groups; `group_pulled` takes a
    refusal or no answer into `Footplate::agents_failed` (the group, the
    words, and whether the answer was lost), which draws the red lamp and
    edge and `why_panel` at the switch (`refused_heading`: `went_back`, or
    `may_not_have_changed` where the answer was lost, the yard's words,
    `group_fix`: the Providers step its harness needs, by `row_state`) until
    the next act (`next_act`), esc or the view shut, and reads the groups
    again (`Model::reread_groups`) where the call may have run
    (`model::answer_lost`: the edge's `no_answer`, a wait that ran out after
    the call was sent, a connection that went, an answer that could not be
    read; the edge's `away` and `busy`, answered before the call was sent,
    and the yard's own refusals stay refusals). Its ⋯ (`dots_control`,
    gpui-kit's small ghost ellipsis `Button`) floats a kit `PopupMenu`
    (`open_menu_spec`, `sync_menus`, `menu_frame`, placed by `kit_hang`),
    kept in `Footplate::providers_menu` by `menu_key` (`menu_items`: Edit…
    and Copy command, `group_command`). Edit… (and
    Enter on the walked band, `edit_walked`) floats `edit_panel` from the ⋯
    (`Footplate::agents_editing`, a `GroupDraft`: the `Settings` read and as
    edited), the first view drawn by
    gpui-kit: its Model and Effort the kit's `Select` over
    `SelectState`, the Effort `ui::input` over `InputState` on a yard that
    keeps no lists of models (`effort_typed`), its − and + and Cancel and Save the kit's
    `Button` (`Footplate::agents_fields`, a `GroupFields`, made when a panel
    is first drawn and told its choices, chosen rows and effort at the start
    of each frame by `sync_group_fields`; a pick is `pick_setting`, the open
    list `group_list_open`), its account to read with who set it
    (`account_set`), the panel itself on the kit's popover surface in
    the kit's anchored layer (`kit_hang`, `Positioner::side` from the ⋯'s
    bounds of the last frame, kept in `Footplate::panel_spots`);
    Save (`save_group_edit`) sends `group_edit`'s changed keys alone through
    `Client::put_group_settings` by `ask_in`, no Effect, held to what was read
    and weighed past an effort or a limit alone (`WEIGHT_LINE`); a refusal
    stays in the panel's foot (`save_failed_words`), no answer (a timeout
    after the call was sent, or the edge's `no_answer`) reads the groups
    again (`Model::reread_groups`). The answer is kept as
    `Footplate::agents_saved`, which ⌘Z (`TakeBack` in `AGENTS_CONTEXT`,
    `undo_group_save`) writes back once by `undo_edit`, and which a Groups
    read that differs drops (`drop_stale_undo`, from `chrome.rs`'s Groups
    arm); its refusal is `Footplate::agents_undo_failed`, drawn at the
    switch as a pull's is. The Edit panel's frame, foot, Cancel and Save are
    `edit_shell` (an `EditShell`), which Routing's route panel draws and
    floats by `kit_hang` too, and
    the popover that asks before what cannot be undone is `confirm_popover`
    (Providers' Remove sign-in… and Routing's Delete route…). Both
    `confirm_popover` and `why_panel` stand on the kit's popover surface
    (`popover_style`) with kit `Button`s (`outline` Cancel / fix, `danger`
    act) and float through `kit_hang`, as the ⋯ menus' `PopupMenu`s do. The names' column is the longest name's
    width where the band leaves the room for it (`name_column`, measured by
    the text system's advance of the code face; `fit_names`, `name_room`),
    and past that the room, each name cut to it. "Routing" (`routing_page`)
    is one stage's routes among `routed`: the yard defaults of
    `Model::routes` (the routes with no depot, from the yard's `Routes`; a
    seat's, which names a role and no stage, is left out) that
    name an agent group (`agent_route`), by stage (`by_stage`, the stages in
    the order `Flows` serves them, `stage_order`, then the ones no flow has by
    name). The stages stand under the entry in the list column while it
    shows (`stage_row`, selector `agents stage <stage>`, with the lamp of
    its `plain_task`), and the page is the one `Footplate::agents_stage`
    picks, kept for the run of the window, or the first (`shown_stage`),
    named in the pane's head with `answer_pill` (`plain_task`, `PlainTask`:
    who takes a bead the stage's first route that sets no filter takes, from
    that route's `now`) and its count of routes; each route a `route_band`
    (the frame's H3): its number, "Takes" over `takes_words` (its
    `filters_words` in the yard's own words, `originator any` left out, a
    route that sets none `a plain task`, in a column `takes_column` sizes
    for the stage), its `ladder` left to right (the first group and each of
    the others, up to the yard's `wait` link, which is no link), each a
    `route_link` with `›` between: its `LinkState` from the route's `now` at
    its place (`link_state`; `held_words` shortens a held link's why to
    `Weekly over pace` or `5h 95%`; quiet past the last link `now` judges,
    unread from a yard before `now`), its lamp and state line, and
    `link_tip`'s condition and `now: <why>` under the pointer (the kit's
    `Tooltip::element`);
    and its ⋯, whose kit `PopupMenu` (kept by `route_menu_key`)
    holds Show its group (`route_group`, `Footplate::show_group`, G),
    Copy command (`route_command`, ⌘C), Edit links… (⏎) and, over a
    separator, Delete route… (⌘⌫, in red), which with the
    head's New route… (`n`) are `route_edit.rs`'s. ↑↓ walk the routes
    (`Footplate::step_routes`, from `choice`), as Tab does by `walked_names`.
    The words, the counts, the fields, the ladder, the plain task, the
    names' column and the link states are plain functions of the
    reads, tested with no screen, as are the tip, `marked` and `asking` of
    the sheet. What an entry reads that failed or is too old
    for is said by `read_lines`, quiet and in no red.
  - `src/window/arrivals.rs`: the timetable's views: the arrivals pane with
    its panel of tracks and departures board, the lines' flows (their head's
    List, Board and Build segmented, and the first two views; the List's
    stage groups fold to their heads under a press, which the model keeps as
    `Model::stage_folded`, carried through a yard left and found as
    `empty_open` is, and never written to disk), and the beads that travel
    with no flow. The tree's open depot draws the flows `Model::tree_flows`
    gives rows of their own, then its Quiet lines (`quiet_flows_row`), the
    fold of those with no bead, which the keys pass while it is shut
    (`Model::flow_stops`).
  - `src/window/ask.rs`: the words and keys of an ask's card: its heads and
    counts (a section head, and the one that folds its rows), its buttons,
    and the texts a run holds (`run_texts`: each of `run.files` under its
    name).
  - `src/window/asks.rs`: the decisions' views: the column under
    `decide.rs`'s sections, with its decided history (a page at a time, a
    row for more), the grants, teammates and pairing rows,
    each open ask's card with its secret and run blocks, and what the
    cards do (answer, note, approve, give, decline, put aside). Each of
    those is the card's wait too, one at a time: `Model::sending` says it is
    with the yard (`Out`) or that its call got no answer (`Unsure`, the yard
    may have taken it), by ask and with the `Write` it is, so the card says
    so, in no word of failure, and takes no second write of any kind (its
    buttons and keys are off). `write_failed_in` starts that wait (or says
    the yard's refusal), and `Model::settle_writes` ends it from each whole
    queue read (`Footplate::queue_in`, where the `Asks` arm of
    `Footplate::run_in` ends, calls `settled_in` for an answer that carries
    the history, since what became of a write is there, and an open answer
    settles nothing) and `Model::settle_notes` from each bead read, since a
    note leaves the ask open and only the bead's notes say; `settled` says
    on the card what the read found, and `taken_in` takes back out what the
    window kept of a write the yard took (the words that came back to the
    line, a note's files, a give's value). `Model::resumed` settles from the
    state of a yard found again, where that state was read whole. The words
    of the four that have words come back to the line as for any refusal and
    stay while the yard is not known to have taken them; a give's value is
    kept in the secret field and `secret_typed` alone (the call hands it
    back, `give_kept`), never the line, and leaving the card forgets it.
    An ask's own files stand where `model::ask_file_places` says: films
    (`ask_film`, a `FilmBox`, whose Play is `film.rs`'s `play_film`), then pictures, over
    the question, and the rest under the context.
    A run ask's block is its command, its help line and, behind one tap,
    each file the ask carries (`run.files`), under its name. A card's
    follow-ons (`follows`, commands the yard runs after its own) stand in
    `follows_block` under it, or under a question's options; the approval
    or pick sends how many it drew at the press (`follows_drawn`) as
    `shown`, and the answer's `follows` goes into `approved_parts` and its line form.
    A mapping card's held messages (`IdentityHeldPayloads`, open or put
    aside, between the card's words and its options) and the hook
    deliveries its pick released (`HookPayload`, behind `Read message`)
    stand in `outside_block`, a stranger's words on the side ground, drawn
    verbatim and never as Markdown, headed as outside text, folded past 12
    lines; the operator's window alone asks for either, and `outside_lines`
    says what stands where a read is on its way, is gone or was refused.
    A code card (an open ask with `shows_code`, a harness's device sign-in)
    draws `code_lines` between its context and its options: `CODE_HEAD` over
    the code or address, which wraps, in the mono face at the question's size, drawn
    from `Model::login_code` as the frame is built and kept nowhere else
    (`Copy` reads it again when pressed), or the yard's one line, quiet,
    where it has none.
  - `src/window/bead.rs`: one bead's views: the bead whole (in the reading
    pane it ends with `waiting.rs`'s moves where the bead is parked), the
    conversation thread with its mail, and the pictures and attachments of
    both: a picture's full-size view with its Save (an ask's steps through
    `model::ask_pictures` by the arrows, `keys::IMAGE_CONTEXT`, and
    `image_step`'s buttons; a mail's and a note's opens alone), the menu a
    right press on a picture opens (gpui has none, so `picture_menu_layer` draws one), and
    the save itself (`save_picture`), which `src/save.rs` writes off the
    window's thread; a page's or a file's row has Save in every state of the
    web view (`save_file`, the bytes asked of the yard by `Client::blob`), and
    an MP4's has Play (`film.rs`'s `play_film`, and where that cannot play it
    `open_file`: the same save, then `Means::open` on the
    copy, kept by hash in `Footplate::copies` as a `rail.rs` `SavedCopy`, and
    only under a name `save::is_mp4` takes). A mail's files are `mail_file`'s
    rows, which ask nothing of the web view, since it serves a mail's file only
    to a browser signed in as the person: Open there is `open_file` too, for a
    type and a name `save::opens` takes together and bytes `save::holds` finds
    to be of that type, and a page or any other file has Save alone. A mail's
    pictures are `picture_tile`'s, equal squares in one wrapping row
    (`mail_files`); a note's and an ask's are `picture`'s. The person's own
    letter grows from the composer into its place as it is sent (`rise`, by
    position and opacity, on `Entry::rising`), and `crew_line`, at the end of
    the last row, says `Working` with the seconds since footplate first saw
    that status, or that the member is blocked (`Model::crew_line`;
    `sync_crew_line` in `chrome.rs` keeps the view at the foot for it), and
    ends a working line with what the member did last (`Footplate::crew_act`,
    a `CrewAct` of `state.rs`, apart from the line since the line's change
    restarts its count; `ask_crew_act` asks `Client::session_action` by the
    line's own clock, `Model::crew_act` leaves out an act from before the
    spell). The
    row under a hovered letter (`letter_actions`) has Reply where
    `Model::offers_reply` says and no voice session stands: `reply` names the
    letter in the conversation's draft (`draft::Answering`), `answering_line`
    draws it over the box, `answer` changes or drops it with the view kept at
    the newest, and `send` then posts to `Target::Reply` (`ReplyMail`), never
    files alone. What did not go comes back with its letter (`unsent`), but
    not from a yard from before the call (`Model::reply_unserved`). The
    thread's mail is gpui's `list` (`Footplate::mail`, a `ListState`), whose items are the line above the oldest mail and then
    the conversation's rows (a day's break, a head, a body: `MailRows`),
    made by `mail_item` for the rows in view alone: what a frame costs does
    not grow with the mail the window holds, which typing in a long
    conversation had paid (footplate-0v97). The yard row's notices stay a
    div with a `ScrollHandle` (`Footplate::conversation`). `talk_conversation`
    draws it in a `Thread`: the pane, or Build's column of the yardmaster's
    conversation, which is the same conversation and the same composer with
    the column's width, its words under the head and no Context button or
    reconnect strip (the flow's pane has that); `composer_words` is the line's
    placeholder for either (`Write to jo`, `Say what to change…`).
  - `src/window/build.rs`: Build, the flow pane's third view
    (`Model::flow_view`, `FlowView`): the depot's line as one track of round
    stages, read through `Line` as the context drawer reads it
    (`Model::read_build_line`, which `set_flow_view` and opening a flow ask
    for; `Model::reread_line` reads it again after a save where Build stands
    on the depot). The rules are plain functions of the model
    and the measures `metrics.rs`'s; this file draws and holds what a press
    does: the head's depot picker (the window's Select, in the crumbs'
    place), a column for each stop (a 44 px disc with its runner's glyph, or
    a fold stop that a press opens, `build_open`; a press on a disc picks it,
    `build_pick`), a canvas for the line under them and the dashed curves
    (`PathBuilder::stroke(..).dash_array(..)`, as `gear_glyph` draws its
    ring) and the words over the exits; it draws the one flow, and another
    opens from its row in the list. The picked stage's panel stands under the track
    (`build_panel`, with a notch at its disc, read from `build_scroll`): the
    name, the three types as inert tiles, who works it (`model::build_works`)
    and what it reads, each text in place (`build_read`) and folded at eight
    lines (`context.rs`'s `folded`, `build_whole`): an agents' stage its
    stage file and its group's prompt, a script's its `cmd` whole, a
    person's its members and its stage file. The stage file's Edit calls
    `edit_stage_file`, whose editor (`stagefile.rs`'s `editor_pane`) stands in
    the place of the whole pane. The sheets of the review, the cards and a
    repository's files are layers over the track and panel, below the line's
    name (`build_layer`, with `sheet_head` its head). The head
    (`build_name`) ends with the flow's top line, `stagefile.rs`'s
    `flow_source_line`, under which `repo.rs`'s `repo_gap_line` says how the
    flow differs from the repository's.
    At the floor the panel is a page
    with a way back (`build_page`). A script's
    command has an Edit too (`build_command`), whose editor stands in the
    panel in the read's place: the kit's `Input` (`ui::input`) in the code face
    (`Footplate::build_cmd`, `BuildCmd`), where Propose is held by
    `model::build_cmd_held` (several words are taken: a general card files
    them). A prompt a card can carry, or a depot's own role file, has an Edit
    as well (`build_prompt_read`, by `model::prompt_editable`):
    it opens the same editor over the prompt (`Footplate::edit_prompt`); its Save…,
    review and Confirm save are that editor's, and the save is `PutPrompt`
    (no change on the line, no mail), or for a role file a bead filed in the
    depot (`FileBead`, below). What Propose keeps of a command is a
    `model::Change` (below): every stage its group serves stands dashed with a
    `proposed` pill (`proposed_tag`, `border_dashed`) and the command's read in
    a dashed frame (`build_read`'s `mark`), and the head (`build_changes`,
    beside the segmented) says how many wait with Undo and Review changes. The "+" is
    `build_plus_control` (a stroked glyph in two layers, so that `group_hover`
    swaps its colour with the fill), drawn after every stop where
    the flow's source is `editable` (`model::line_stage_source`); a press asks who works the stage
    first (`build_press_plus`, `BuildPlus`, drawn by `build_naming`: four
    type tiles, `model::StageType`), then a name for "Write a new one" (held
    by `model::build_stage_held`) with the type's ready stages under it
    (`build_ready_list`, read by `Model::ask_ready` from `ReadyStages`), and
    for a ready stage picked (`BuildReady`) its name, where its outcomes lead
    and who works it (`build_ready_questions`); `build_add_plus` puts the
    change with `Model::build_add_stage` or `Model::build_add_ready`. The track draws the flow with the stages added
    to it (`Model::build_flow`), each with the mark and a panel of its own, in
    which its text is kept (`Model::build_keep_text`) until the flow is saved.
    The panel's Role, Max and Pace are `build_role_fields` (`BuildRole`, told
    the picked stage at each frame by `sync_build_role`; a change is
    `build_set_role`, over `Model::build_set_role`), and `build_kinds_row`
    gives a bead type a flow of its own (`BuildKind`, `build_start_kind`, drawn
    over the open row by `build_show_kind`). Review changes (`build_save`)
    opens one view (`Footplate::build_cards`, a `BuildSheet`): each flow that
    changed first (`build_flow_sheet`, over `Model::flow_review`), whose Save
    (`build_save_flow`) passes the weighty gate and makes the one call
    (`stagefile.rs`'s `put_line_in`), then goes on or closes
    (`build_sheet_on`); a refusal, a lost answer (settled by
    `build_sheet_read` once the line is read again) and a yard from before the
    call (`build_file_flow`, a bead) are said in it. With no flow left it is
    the cards' view (`build_cards_sheet`, a `model::BuildCard` drawn by
    `build_card` with `stagefile.rs`'s `change_box`) of a command, a new group
    or a route, whose Mail the
    yardmaster (`build_mail`) mails once through `file_line_mail`, which marks
    the changes mailed once the mail has gone and closes the view; under the
    line's name `build_filed` says so in the filing's words (`line.rs`'s
    `filed_said`) with Read again, which reads the line again, and Clear, and
    `build_flow_moved` says where a flow's change moved. No type change or
    yardmaster's column is drawn here: those are later beads'.
  - `src/window/chrome.rs`: the shell the views stand in: the rail, the list
    and the open conversation, the settings and the keys, the tray and the
    badge. The rail (`rail`) is the yard's chip (`yard_chip`), then
    `rail_tiles`, one shell (`rail_tile`, over a `Tile`) for Search, Work, the
    modes, Pages and the plugins' views, drawn tight where the window is
    too low for them (`rail_tight`) and scrolling past that, and the foot, which does not: Feedback's word where it is
    offered, over `settings_gear`. A new place of the rail is one more `Tile`
    there with an icon of `ui.rs`'s; `rail_count` is the count of what waits
    in one, which covers none of its icon. The root draws one `notice_toast` from the yard's `Model::notice`,
    clear of the answer rows and composer (`clear_of_toast`). A fault waits
    for Esc or Close. A success has six seconds off hover (`ToastTimer`).
    The yard log's own notices are `YardNotice`.
    `column_of`, the shell every list column stands in, draws a row for each
    crew member at a prompt in its pane (`blocked_rows` over
    `Model::blocked_crew`), with `screen.rs`'s `screen_control`.
    `told` takes in what the yard says, and `Footplate::run_in`
    performs the `Effect`s the model asks for, each a call by the yard's
    client. `select` opens a row chosen in the view that is up; `show_row`,
    one asked for from outside it (a notification, the search box), leaves
    the Work page, a bead in full and a plugin's view first. `forward`, the
    way in for a notification and for the menu bar's item, first shuts what
    stands over the window in passing, where it is on the yard asked for: the
    search box, the About card, a full-size picture with its menu, the
    switcher's list and the cheatsheet.
    `change`, `change_in`, `keep_place`, `sync_mail`, `reach_top` and
    `jump` are the plumbing that applies a change of the model to the view:
    `sync_mail` tells the conversation's list at the start of each frame what
    its rows are now (a splice of what changed, or a reset for another
    conversation), and a view that stands in the list is counted in what the
    list measures: rows are measured as they come into view and a view and
    more beyond it (`MAIL_OVERDRAW`), so a place is exact over the ground
    the view has covered. `list` is the mode's list column, and while Build is
    open (`Model::building`) it is `list_building`'s instead: the yardmaster's
    conversation in a column of 300 px (`column_of` is the list column's shell
    at another width), or nothing where the window has no room for it, and the
    pane then has the width (`flow_pane`). `sync_room` tells the model at each
    frame whether the window has that room (`Model::set_room`); the model
    follows it as `Model::beside`, and `Model::thread` is the conversation the
    window shows, the open row's or that one, which everything that reads,
    marks read, types in or sends to "the open conversation" goes through
    (`line_row` is the row the line's draft belongs to).
  - `src/window/context.rs`: the context drawer at the window's
    right: a stage's (its head and three tabs — the stage file, the
    serving group, the group's prompt — opened from a pressed station)
    or a crew member's (its head and two tabs — the role, the prime —
    opened from the conversation head's Context button), its foot with
    Copy path and Edit on a prompt, with a note of what an edit does (a
    role file's says a bead is filed: `edit_note`), and what opens and shuts
    it. It
    reads the depot's line through `Line` (`Model::open_context`), as Build
    does; its Group tab's Served-by picker (`line.rs`'s
    `line_served`) is drawn here, and its Stage, Prompt and Role tabs draw
    `src/window/stagefile.rs`'s pieces: the stage file's section, the line a
    save left and the card of a draft (`draft_card`). A crew drawer's Prime tab is not the line's: it lists
    the yard's `Prime` answer for its member (`Model::prime_read_for`),
    asked for when the drawer opens, on the socket alone (a yard at an
    address says the prime is read on the yard's machine, and is not
    asked), so it stands with the line unread or refused.
  - `src/window/crewrun.rs`: what a crew member runs on, beside the line of its
    conversation (`run_control`, drawn by `bead.rs`'s `talk_conversation` for
    the pane alone, where `run_shown` says: `Model::crew_run_offered`, the
    operator's window, a member of this yard's crew and a yard whose kinds
    carry `efforts`, which came with the call). Its menu is a kit `PopupMenu`
    of `agents.rs`'s (`run_menu_spec`, whose entries' check, note and side
    lists are `MenuMore`); a pick opens the popover (`Footplate::crew_run`, a
    `RunDraft`, over the `RunFields` Selects, on `agents.rs`'s `edit_shell`
    and `kit_hang`). Each pick asks the plan (`plan_crew_run`,
    `PutCrewSettings` with no `expect`), whose rows are `run_rows`; Switch
    (`switch_crew_run`) sends the edit planned (`RunDraft::ready`) with the
    plan as `expect`, whole. A refusal plans again and sends nothing by
    itself; no answer reads the crew again. `sync_crew_run`, at each frame's
    start, shuts what stands for a conversation not shown. The edit, the
    choices, the preset chosen beforehand (`preset_alike`) and the words are
    plain functions, tested with no screen. The waiting line is
    `Model::crew_waits`: a switch that stands, and whether the member was
    idle since it was made. `models_for` and `efforts_for` are the one place
    that says which models and efforts a crew member or a group is offered
    (`Offer`s, and the line under them), for the menu, the popover and
    `agents.rs`'s Edit panel; each asks for its own list as it opens
    (`Model::ask_model_list`). `models_shown` ends each list with
    `OTHER_MODEL` (`Other model…`), which stands a field for an id that no
    list names in the Model Select's place (`RunDraft::typing` and
    `type_run_model`, `take_run_model`; the Edit panel's `GroupDraft::typing`
    and `type_group_model`, `take_group_model`), kept while the window is
    another's (`InputEvent::Blur` counts in an active window alone).
  - `src/window/decide.rs`: Decide's column and pane. `Model::decide_cards`
    gives a row for each open ask, with beads ordered by their newest ask and
    each bead's asks in yard order, then parked beads newest first;
    `DecideCard::selected` and `open_card` keep each ask distinct while the
    selected bead holds its current ask. The column's Waits for you group
    (`decide_line`) has one row per ask with its question, kind, depot and age;
    `is_new` and `seen_with` keep the unread mark per yard in settings. Parked
    beads have their own count and rows (`decide_parked_line`), folded past
    `PARKED_FOLD` (five) behind `decide parked more`, which sets
    `decide_parked_all`; opening a card past the fold shows all rows. The
    group's head can fold it while leaving the open row visible. Put aside
    (`Model::put_aside`) and Answered (`Model::answered_today`) are its Done
    rows; a Put aside card answers early, as an open card does, while the
    bead's read, made afresh as it opens, still has it put aside
    (`Model::aside_open`), and stands read-only with
    `model::NO_LONGER_ASIDE` where not. The pane (`talk_decide`) draws only the picked card, alone from its
    top (`open_band`), or `nothing_waits` with no card open: only a question
    that waits opens by itself (`Model::first_wait`), and ↓ opens the
    column's first card (`Model::stepped_card`); a parked card's note line appears only after `i` asks
    for it, and its moves are `moves_row` / `waiting.rs`'s moves block. A card
    change (`open_decide`, stepped by ↑↓ through `step_decide`) resets the
    scroll to its top. A card taller than the pane (`foot_below`) keeps its
    answer row pinned at the pane's foot (`decide_pinned`, `recheck_pinned`,
    `pinned_foot`) with the next card's line above it. `decide_history_list`
    gives the Put aside and Answered lists their read-only key context;
    opening one of their rows selects `Selected::Decided`, whose card is drawn
    by `asks.rs`'s `talk_decided` and may be picked again.
    The column's one filter (`asks.rs`'s `decide_filter`, `Model::decide_filter`)
    narrows the open rows and the history by one rule (`model::finds`).
    `DecideCard::matches` says whether it finds a card; `decide_cards` and
    `order_in` keep every card, so that no filter shuts or refuses one, and the
    steps and what opens next pass those it hides. While words are typed
    `found_groups` draws the groups, and `standing_groups` where none are.
    An open ask that names a default (`model::waits_on_person` false) is no
    wait: `decide_cards` stands it after the waits, soonest first
    (`DecideCard::defaults`, `decide_waits`), under "Will take their
    default" (`defaulting_row`), and `Model::taken_by_default` (the last
    `TAKEN_DAYS`) is "Taken by default" (`taken_row`), whose rows open
    `Selected::Decided`; neither has a lamp or counts in `decisions_count`,
    `asked_beads` or the news. A card the yard took (`Model::taken`) says
    `model::taken_line` and offers Change (`Model::open_change`, the
    standing pick chosen), or on a bead whose `status` is `closed`
    `model::DEFAULT_STANDS`; a refused pick on an ask with a default reads
    it again (`Model::write_refused`).
  - `src/window/edge.rs`: "Use it from your phone" (`talk_phone`), on the
    open yard: what Pair a phone (`Selected::Pairing`)
    shows in place of `asks.rs`'s `talk_pairing` while `Model::phone_steps`.
    That is set as the row opens, or as the edge is read under it, where
    `Model::edge_offered` (a phone can be paired, the last `yardr edge
    status`, read with the switch by `yards.rs`'s `refresh_switch`, said the
    yard is not connected, and `api::Settings::own_address` is not so), and
    stays once the yard is connected until the row is opened again. Its parts
    (`part`, `finished` once done): the account, the connect, the app with
    the stores' QRs (`STORES`), the pairing (`asks.rs`'s `pairing_body`) and
    start at login (`set_login`); what was done there beyond what the yard
    says is `Footplate::phone` (a `PhoneSteps`), forgotten with the pane by
    `sync_phone`. Enter is the filled button (`phone_enter`), `h` and `s`
    are `phone_have` and `phone_login`, and Not now,
    Done and Esc go to the yardmaster (`leave_phone`). `connect_edge` starts
    `setup::EdgeConnect`, held in `Footplate::edge_connect` (an
    `EdgeConnecting`) and dropped, which ends the yardr that waits, by Stop,
    Esc, `sync_phone` once the pane is gone, and `switch_reset`; `edge_said`
    takes what it says and opens the page the yard is approved on. Its key
    bar (`key_bar_wrapped_of`) wraps at the window's floor so every act's
    hint stays whole.
  - `src/window/feedback.rs`: the Feedback form as the kit's `Dialog` (synced
    with `self.feedback` and `self.about` by `sync_dialogs` in `agents.rs`);
    what it sends is `src/feedback.rs`'s.
  - `src/window/film.rs`: a film played in the window over `src/film.rs`'s
    `Player`: `Footplate::film` (a `FilmOpen`), one at a time. `play_film` is
    the one door: a card's box (`boxed`) or a file's row, which fills the
    window; where `Means::films` finds no ffmpeg, or the film cannot be read,
    `open_file` has it and `film_said` keeps why (`film_why`, the line under
    it). `film_shown` is the picture over its bar (`film_bar`, `film_line`),
    drawn in the box (`film_in_box`) or over the window (`film_layer`, keys
    `keys::FILM_CONTEXT`, `leave_film` by Esc), the same player in both.
    `run_film` turns the player (`film_turn`) as often as a frame is due; a
    turn that finds the last frame drawn without the film (`film_drawn`), or
    the window hidden, pauses it. `sync_film`, at each frame's start, lets go
    of the images of frames gone by.
  - `src/window/firstrun.rs`: the first run, "Make a yard here" on
    `welcome.rs`'s screen; each step is a command of the yardr on this machine,
    made through `src/setup.rs`. `Step::Ready` draws its lines alone, in that
    screen's row, and puts yardr and herdr here with no
    press more (`find`, `check`, `herdr`; `put` is every install), and asks a
    Mac's installer for a missing git once (`Means::git`). `Step::Agents` is
    the agents' screen (`agents`, an `agent_row` each, `acts` its right end,
    `login_asks` the sign-in open under it, `foot` with "Go on"): what is
    signed in to is `signed`, in order, whose first runs the yardmaster unless
    the person gave it to another (`runner`); `failed` is what went wrong, by
    kind. A look at the machine there (`check`, `look_again`) holds no button
    back. "Go on" (`go_on`) runs `create` on a `Form` of defaults and then
    `start`; `made` keeps that this run created the yard, so that another
    press only starts it, and doctor is not asked. `Step::Start` is a home
    whose yard is there and stopped. Enter is the filled button
    (`keys::SETUP_CONTEXT`, `GoOn`, `enter`). It ends (`Ended::Talking`) with
    where the yard stands with its edge, which the switch shows, and
    `chrome.rs`'s `set_up_here` wants the yardmaster's conversation, following
    the yard anew where it was not found yet.
  - `src/window/invite.rs`: the Teammates pane's Invite form (`n` or the
    head's Invite), floating from its button by `agents.rs`'s `kit_hang`
    (`Footplate::invite`, an `InviteDraft`, over the `invite_name` and
    `invite_email` fields): name, address, role (the kit's segmented) and a
    member's crew-talk (the kit's switch), then the invite card's own
    sentences, which `InviteTeammate` with `preview` answers once the form
    stands still for `PREVIEW_PAUSE` (`preview_invite`, `send_preview`; an
    older answer is dropped by its count), or the card's refusal. Review
    (`review_invite`) files the card and opens it in Decide once the queue
    holds it (`Model::invite_filed`, `invite_card_in`), as a Providers
    step's card is opened. The roster it stands over is `asks.rs`'s
    `talk_teammates`, every user of `Users` joined to `Teammates` by name
    (`model::roster`).
  - `src/window/keys.rs`: the contexts the window's key bindings answer in,
    `key` (building a `KeyBinding` whose keys may say `secondary`, re-exported
    by `src/window.rs` for `src/main.rs`), and the tables the cheatsheet names
    for each view.
  - `src/window/views.rs` adds enabled Lines views to the rail and its
    bracket keys. `src/window/plugin_settings.rs` handles Settings → Plugins
    and refreshes the rail after a change. `src/window/updates.rs` handles
    Settings → Updates and the check behind it (`sync_updates`, started by the
    first frame; `check_updates`), and says when the gear has its dot
    (`update_told`). `src/window/line_view.rs` shares
    Lines' depot and flow selection, projects the data for a view and draws
    the pane and hit targets; while the yard is reconnected to, the picture
    stands and nothing in it moves. `src/window/renderer.rs` owns the worker,
    bounded lines-v1 pipe and frame checks. On the Mac, `src/view_surface.rs`
    and `src/view_surface.c` own the one-name bootstrap handoff and the
    optional three-slot IOSurface ring. Each frame returns its slot on
    last CoreVideo release, including gpui's scene and Metal command. The `lines-flow` shot serves a
    bead for each wagon. See `docs/line-views.md`.
  - `src/window/line.rs`: what the drawer and Build file by mail. The
    Served-by picker (`line_served`), which the context drawer's Group tab
    draws under its stage's rule, naming the rule, its scope and filters
    first: a pick only marks (`Footplate::line_served_marks`), and Send
    mails the route card of a depot's own rule, the set-aside of a yard-wide
    one, or a route card for a stage no rule serves (`file_served_pick`,
    with `model::line_route_mail` and its neighbours composing each).
    `file_line_mail` is the door for any filing, and Build's Mail the
    yardmaster goes through it too, with the changes the mail files
    (`build.rs`); the hand-off and the yardmaster's answer stand as
    `LineFiled` (`line_filed_row`, `filed_said`, `line_hears`). No approval
    is drawn here: every approval is Decide's. Each filing carries the `on`
    line of the view it was made in: `context_on` in `context.rs` for the
    picker, `build_on` in `build.rs` for Build's. The debug build's shot
    posing of Build and of the drawer's stage file review is here too
    (`shot_line_window`, `shot_line_edit`, `shot_build_changes`).
  - `src/window/metrics.rs`: the window's measures: fixed sizes in pixels,
    sizes the words set in rems, the small functions that fit a
    pane or a drawer to them (the Providers bands' least pane for one line,
    `LEDGER_LEAST` and `ledger_fits`; the Agents view's list, `AGENTS_LIST`,
    and its pane, `pane_width_at`; whether a panel track head has room for its
    chip beside the flow name, `panel_head_chip_fits`), what the conversation's
    list measures beyond its view (`MAIL_OVERDRAW`, `MAIL_NEAR_TOP`), and
    Build's track: the step and where it starts (`build_track`), how many stops
    the pane holds at the least step (`build_room`), the levels its curves stand
    at (`build_levels`), and the "+" (`BUILD_PLUS`). The
    column of the yardmaster's conversation beside Build is `BUILD_COLUMN`
    wide where the pane keeps more than its floor (`build_column_fits`), and
    Build's pane is what the rail and the column leave (`build_pane`); its
    floor (`build_floor`, `BUILD_PANE`) is the pane the window's minimum
    leaves with neither the list nor the column beside it. The window's
    floor is `WINDOW_MIN` wide and `WINDOW_MIN_H` high, which under a Mac's
    title bar holds the rail's chip, six tiles drawn tight (`rail_tight`) and
    its foot.
  - `src/window/pages.rs`: the Pages sheet (`Footplate::pages`, a `Pages`;
    `pages_shown`, `toggle_pages`, `OpenPages` on `secondary-shift-p`), a
    fourth sheet beside the settings and the Yard view (in `sheet_open`,
    `shut_sheets` and `leave`), opened from the rail's Pages, after Lines
    (selector "pages tile"): the list of `Client::pages` newest first
    (`newest_first`) in the list column, and the page shown beside it
    (`page_pane`), read by `Client::page` as the window's user, so that a
    page not theirs reads as missing: its versions (`versions`: notes with
    files, oldest first; any shown by `pick_version`), whose images and
    files `bead.rs`'s `picture` draws as a note's, its `page_from` by
    `bead_url`, its comments (`comments`: notes with none) and the note box,
    a kit `Textarea` whose Enter or Comment sends `AddNote` with no files, or
    `CommentPage` where a slide or frame of the shown file (`BlobRef::anchors`)
    is chosen in "Comment on" (`send_comment`; the kit Select kept by
    `sync_comment_on`, whose choice is of one version and whose open list,
    `Pages::choosing`, is a layer over a native page; a comment's place is
    `BeadNote::on`, said by `on_words`). Where `Means::web` answers `Engine::Proved` (a Mac on
    `webview::PROVED_WEBKIT`, or Windows on `webview::PROVED_WEBVIEW2`
    by `windows_engine`, a plain function tested with the shipped list;
    `engine_here`; Linux by `linux_held` over `src/wpe.rs`'s read,
    the compiled list and the passes kept on this machine, and for a build
    on neither by `proving_held` over `wpe::proof_here` (`Held::Checking`
    while the proof runs, which `Engine::settled` says `Means::web` must ask
    again and `sync_page_view` redraws for every `RECHECK`;
    `Held::CheckBlocked` or `CheckFailed` after),
    `Engine::Proved(linux_draws)` where it holds none: `painted.rs`'s
    `Painted` over a `wpe::page::PageView`), `page_drawn` draws the version's
    page in the web view (design footplate-yk75, 3.5): the head
    (`PAGE_HEAD`, the versions as buttons, as many as `head_versions` fits,
    "older…" past them), the line of an address the page asked to open
    (`Pages::asked`; Open in browser by `open_asked` once `webview::ask_ready`,
    the one call of `Means::open` for it; `dismiss_asked`), the page
    (`page_web`, a canvas whose prepaint makes the view through the engine's
    `Draws` from the bytes `read_page_bytes` read, and places it at each
    frame, and whose paint has a painted view (`Drawn::painted`) paint
    itself, set its cursor, take committed text through `Pages::text` and the
    pointer and wheel by `page_pointer`; the element tracks `Pages::focus`,
    whose focus and blur tell the page, and hands it the keys left over after
    the window's bindings, which answer in `keys::PAGE_WEB_CONTEXT` while it
    is focused), "The page stopped." with Reload (`reload_page`), and the foot
    (`page_foot`: the comments and the version's files folded, the note box,
    the keys of `keys::PAGES_CONTEXT`). The view is a `Drawn` (the Mac's or
    Windows' `WebView`, Linux's `Painted`, or a test's stand-in) in
    `Pages::web`, keyed by the page, its
    version note and the file hash (`ViewKey`), so equal bytes in another
    version still start a fresh view; its instance token rejects queued
    events from a dropped view. `sync_page_view` takes away a page when
    another page or version is chosen, reads its bytes where missing, hides
    it while another sheet or the window is away (`observe_window_visibility`)
    or a layer covers a native view (a painted image stays mapped under
    window layers), hears its events and lets go of retired images
    (`retired_images`). A stopped page loses the page keys so Reload answers
    in the Pages context; an address's second starts while its line is
    visible and restarts if that line is hidden. Any press gpui sees gives
    the keys back (`page_keys_back`). Elsewhere a
    version's page opens by `page_url` on the web view
    only where `open_gate` lets it, under `held_back` on a Mac off the list,
    or not at all for a window not the operator's there (`no_fallback`); a page
    with a host opens there for either, under `held_back` too: the view's `/health` `view.as`
    (`api::Address::view_as`, asked by `ask_view_as` through `rail.rs`'s
    `acts_as`, which no test asks of the usual view) is the window's own
    user; else Open stands disabled with the line that says why. The rules
    are plain functions tested with no screen.
  - `src/window/page_links.rs`: a page's outside links in the Pages sheet
    (`LinksOfPage`, `MakePageLink`, `EndPageLink`), which `pages.rs` places as
    a fold (`l`, `Pages::links_open`; `page_links_count` is none where no part
    stands, `page_links_body` what it opens) in the foot of a drawn page and
    under Versions elsewhere. `PageLinks` is one visit to a page and holds
    every address there is: `visit_page_links` begins one as a page is read,
    `sync_page_links` ends it with the page or the sheet and keeps the form's
    version `Picker`, and an answer of another visit, or of a list read before
    the newest, is dropped. The part stands where the yard answered the list
    (`listed`); a transient no-answer keeps what it last said, while a
    refusal drops the part and every held address. It compares no name or
    role, and is not asked for over the socket. An address is drawn nowhere
    and in no `Debug` or error
    (`api::PageLink`, `api::unquoted`); `once` is a link whose address only
    the answer that made it told. `make_page_link` is sent once, by
    `Client::call_once`. While the fold is open, Tab walks its controls, and
    Enter or Space uses the one focused.
  - `src/window/painted.rs`: a kept page painted in the Pages pane (design
    footplate-fpfs, 3.3 and 3.4), Linux's: `Painted`, a `pages::Drawn` over a
    `Source` (`wpe::page::PageView`, or a test's stand-in), keeps the newest
    frame from the page's events (a task splits them: frames and cursor names
    stay, the rest go on as `webview::Event`), and at each paint tells the
    page its size (`page_size`), makes a `RenderImage` of a new frame, lets go
    of the one before (`drop_image`; the last when it goes, through
    `pages::retired_images`), draws it at its own size from the top left over
    the pane's ground (`frame_bounds`) and says it drawn, but not while it is
    unmapped. Its task also writes a page's `Copied` text to the system's
    clipboard (the page thread tells only what the copy rule carries,
    `wpe::CopyWatch`) and keeps the page's `Caret`. `PageText` is the input
    handler committed text and an input method's text in progress
    (`Input::Preedit`, made by `preedit`) go through, and which places the
    input method's candidates at the caret (`Drawn::caret`). A paste key
    (`wpe::clip_key`) going down in `pages.rs`'s page element sends the
    system clipboard's text first (`Input::Clipboard`).
    The mappings are plain functions tested with no screen: `cursor_style`,
    `button`, `modifiers`, `page_point`, `key` (over `wpe::keysym`),
    `preedit`, `caret_bounds`.
  - `src/window/panel.rs`: the reading pane's column, day breaks and rows,
    and the panel's heads, tracks and cards.
  - `src/window/providers.rs`: the Providers page of a yard that tells no
    accounts (yardr 0.28 and older; its head says what can go when), and the
    pieces `accounts.rs` and `harnesses.rs` share with it. It is drawn as yardr-design's held Providers frame (585f,
    `6-held.png`). "Providers" (`providers_available`) is a `Ledger` band for
    each provider that a group or crew member burns, on `agents.rs`'s
    `band_shell`, in the frame's cells: `lamp_cell` (`band_lamp`: red for a
    lost sign-in, a window used up or over its pace or a refused step, an
    accent ring for a failed model list, hollow where every kind is off,
    green otherwise), `name_cell` (the name in the code face, the plan under
    it with `over pace` or the first cause in red or the text accent
    (`cause_color`), the whole cause or `as of` under the pointer), `usage_cell`
    (a `window_line` per window: its label over a 72 by 4 grey bar with a 2 px
    tick in the ink at its pace and the percent, never coloured; or "Limits"
    over `usage not read`, `no limits known` or `no_usage_line`),
    `harness_cell` ("Harness" over the labels, the models under the pointer
    with a quiet line where the yard kept an earlier list)
    and `band_end` (`band_uses`, the ⋯ with its menu, and the switch). The
    head's three count pills come back from `providers_available` as
    `LampCounts` and add up to the bands. A need no provider's band shows is a
    band of its own after them; a kind not in use that the yard can bring
    in is a dashed band under "Not in use" (`offer_cell`, `offer_steps`: three
    lamps by `row_state` and its next step) with Remove sign-in… as its one
    button where it applies; the kinds it cannot are `idle_line`. What a
    band's acts reach is `band_acts` (`BandActs`: its key, its groups, its
    switch where it holds one kind that turns off or on, the turns of a band
    of several kinds, the kinds whose sign-in can go, by `menu_steps`), which
    the drawing and the keys (`agents.rs`'s walk) share. The switch
    (`pull_provider`, `ProviderStep::{Off, On}` at once, no card; stood as
    pulled in `Footplate::providers_pulled` until `provider_stepped`) and the
    menu (`provider_menu_entries`: Show its groups, Ask its limits again,
    then the turns, `sign_in_words` for each kind `can_sign_in` says the yard
    can sign in, whatever it believes (`sign_in_kind_again`, the button's
    step, or `in Decide →` for its open card), and `remove_words` in red)
    are drawn through `agents.rs`'s `switch_control` (which wraps the kit's
    small `Switch`), `dots_control`, `PopupMenu` (`sync_menus`,
    `menu_frame`) and `kit_hang`, as Agent groups draws them. A refused step
    (`Footplate::providers_failed`, the yard's words the model's
    `provider_step_refused`) is `agents.rs`'s `why_panel` at the switch, the ⋯
    or the band's end: `stayed`, the words, and `kind_fix`. Remove sign-in…
    asks first: `confirm_remove` stands `confirm_panel` at the ⋯
    (`Footplate::providers_confirm`, `remove_question`), whose Remove is
    `remove_sign_in` (weighed). Install and Sign in still file a card
    (`step_control`, `Model::provider_step`), which `Footplate::step_card_in`
    opens in Decide; `in Decide →` stands for an open one. `provider_label`
    is the one place a provider word is shown, by its maker. `quiet` and
    `waiting` are the window's quiet line and its line for a read under way
    (the turning mark and the words), which the other views draw too. The rows, words
    and lamps are plain functions of the reads (`blocks`, `band_acts`,
    `band_uses`, `crew`, `block_limits`, `window_row`, `needs_by_block`,
    `need_words`, `cause_line`, `need_head`, `models_tip`, `idle_line`,
    `stayed`), tested with no screen; the crew are the Agent groups entry's
    Crew section. Times are `model::clock_time` for today and after
    `model::decided_day` for another day (`when`), ages `model::waits`.
  - `src/window/rail.rs`: the images a mail names, the web view's probes,
    and what leaves the window: the calls that post a draft or a note
    (`post`, `post_note`). `post` carries the
    `on` line of the composer it was written in (`Footplate::rail_on`, in
    `bead.rs`: `Chat`, or Build's `build_on` where the conversation is the
    column beside Build), and the voice's spoken request carries none.
  - `src/window/repo.rs`: a flow the yard holds that is not as the depot's
    repository has it. `repo_gap_line` is the quiet line under the flow's
    source in Build, with its buttons (`model::repo_gap`: `Differs from the
    repository` by `LineFlow::differs_from_repo`, or `Only in the yard` where
    the flow has no `shadows`; no Apply in a plain folder, no Take where the
    depot's own flow has no file). Each opens the one sheet
    (`Footplate::repo_sheet`, a `RepoSheet`; `RepoAct`, its key by `repo_key`),
    which `flow_build` draws in `build_layer` (`repo_sheet_view`). Apply
    (`read_apply`) lists the files that differ (`RepoFileGap`, at
    `model::RepoPlace`), read by `Client::depot_file` when the sheet opens and
    each time the line is read again (`repo_sheet_read`), the flow file first,
    whose text is `model::flow_file_over`; where the flow says who works a
    stage (`says_who_works`) or the repository has a `line.yaml`, it is a bead
    (`model::repo_line_bead`, `file_repo_line`). Take and Follow
    (`model::GoBack`) show `model::go_back_parts`, Take from the files
    (`read_take`) and Follow from the line, and `go_back` makes the call
    through the gate and `stagefile.rs`'s `put_line_in` (`SaveFrom::Back`).
  - `src/window/route_edit.rs`: Routing's edits, each written at once by
    `PutRoute` with `weighed` (no card, no unlock): Edit links… on a band
    (`edit_route`, ⏎ by `route_enter`) and New route… in the head
    (`new_route_button`, `n`) float `agents.rs`'s `edit_shell` (`route_panel`:
    New route…'s filters, `RouteFilters`; each link a group Select and a
    condition field with its `×`, `LinkDraft`; the end, `wait` or nothing;
    `+ else`), kept as `Footplate::agents_route_editing` (`RouteDraft`), and
    Delete route… (`confirm_delete_route`, ⌘⌫ by `walked_delete_route`)
    floats `confirm_popover` at the ⋯ (`Footplate::agents_route_confirm`,
    `DELETE_QUESTION`). Save (`save_route_edit`) sends `route_call`'s `set`
    held to the chain read (`expect`) or `add`, Delete `delete_call`'s `rm`;
    a refusal stays at the panel's foot, or for a delete or an undo at the ⋯
    by `why_panel` (`Footplate::agents_route_failed`, `route_band_float`, or
    `route_failed_line` where the route has no band). The answer stands in
    the model (`Model::route_put_read`, which reads the routes again) and is
    kept as Routing's one undo, `Footplate::agents_route_saved` (`{op, was,
    is}`), which ⌘Z on Routing (`undo_route_save`) makes once by
    `undo_call` and which a Routes read that differs drops
    (`drop_stale_route_undo`, `undo_stands`, from `chrome.rs`'s Routes arm).
    The bar is `route_bar_keys`. The chain read and written (`chain_of`,
    `route_of`, `chain_words`), the calls and the undo are plain functions,
    tested with no screen; the shot poses are `shot_route_edit`.
  - `src/window/screen.rs`: one session's screen in the window's main area
    (`screen_pane`, which `src/window.rs`'s `render` stands in the place of
    whatever pane was there, beside the list that stood with it), drawn like
    the terminal (monospace, dark in both looks, the styling as printed).
    Opened by `open_screen`, shut by `shut_screen` (the close button, Esc in
    `leave`), which gives the focus back, and by whatever chooses another row
    or view (`shut_sheets`, `sheet_changed` and the steps of a list call
    `leave_main`, which puts the editor of `stagefile.rs` away too).
    `covered` is `sheet_open`, an open screen or the open editor: what
    asks whether the row's pane is in view asks it (whether the row's mail
    is marked read asks `row_covered`). The yard's stream is
    asked for first (`ask_screen`, `Client::screen_stream`): a thread reads it
    (`follow`, which tells the program in front too, `Told::Program`) into a bounded channel, `Live` holds it and ends it when
    dropped, `src/grid.rs` keeps its cells, and `Pace` says when its lines
    come too late, where another is asked for. Where the stream does not open
    the pane is read by `SessionScreen`, which `src/ansi.rs` parses, and again
    `READ_AGAIN` later, by the wait `ScreenOpen` holds, so that shutting the
    screen ends it. `Ask` is how it is asked for next and `Standing` what the
    head says of it (`LIVE`, `READ`, `NOT_UPDATING`, `ENDED`). A window that
    cannot be seen holds no stream and makes no read (`screen_out_of_view`,
    `screen_in_view`). The open and every Refresh (`read_screen`) stand the
    lines at the pane's bottom, where the agent's input line is
    (`screen_scroll`); the open stands them at the left edge too. What comes
    after keeps the reader's place. A screen wider than the pane scrolls
    sideways: the lines are a `flex_none` item of a flex scroll, so gpui
    measures their width.
  - `src/window/search.rs`: the search box (`Footplate::search`, a `Search`;
    `SearchYard` on `secondary-k`, an application action, and the rail's
    Search, selector "search tile"): the kit's `Command` in its `Dialog`, drawn by
    `search_dialog` through `agents.rs`'s `sync_dialogs`, its rows and lines
    told to it by `sync_search` at each frame. The yard is asked by
    `Client::search` `SEARCH_PAUSE` after the words last changed
    (`search_typed`, `send_search`), or at once by Enter (`search_enter`,
    which opens the first row of that answer); an `Ask` names the box and its
    count, so that an older answer, or one to a box shut since, is dropped
    (`search_answered`). `Depth` is how far it looks, by the last row
    (`Row::Further`). `open_found` shuts the box and the sheets and opens a
    row's place, where `Model::has_place` says this window has one.
    `search_again` asks once more when the yard is back. The kit's `Cancel`
    and `Confirm` are taken by `capture_action`, ahead of the Command's own.
    A box that is shut leaves what it held to its dialog's builder
    (`leave_search`), which draws it while it fades and drops it with the last
    frame, as the About card and the Feedback form do (`agents.rs`'s
    `leave_dialog`, `state.rs`'s `Left`; the view has a `Weak` to it,
    `dialog_left`).
    What is typed goes in no log. The rows, the lines and the words marked in
    a name are plain functions (`groups`, `found_lines`, `marks`), tested with
    no screen.
  - `src/window/shellcards.rs`: the yard's three switches under the Yard
    view's Agents & you, Shell cards, General cards and Upgrade notices, each
    a row of `model::YARD_SWITCHES` (`YardSwitch`: its key, name, sentence,
    the values that mean on and off, the yard's default, and whether on asks
    first) drawn by `yard_switch_row`, which `yard.rs`'s `agents_you_page` calls for each of
    `yard_switches_shown`: for the operator's window alone and not while the
    yard is away, standing as `Model::switch_offered` says (the `Settings`
    read, a `setting_changed`, or the switch's own answer, kept by key).
    A key the yard did not tell (`Model::switch_told`) is one nobody has set
    on a yard of this machine, and stands at the table's copy of the yard's
    default (`unset`); on a far yard it has no row, but for Shell cards, whose
    row is then read-only. Off goes at once by `Client::set_switch` with no
    `weighed`, and so does Upgrade notices' on; on of the other two opens `agents.rs`'s
    `confirm_popover` at the switch (`Footplate::yard_switch_confirm`, the
    key, floated by `kit_hang`), and only its Turn on sends `SetSwitch` with
    `weighed`. A change underway is `Footplate::yard_switch_busy`, a refusal
    `Model::switch_said` under the row, a yard from before the call in
    `model::yard_switch_refusal`'s words; a far yard that tells a key turns
    it the same way for its operator's window.
  - `src/window/harnesses.rs`: the Harnesses page of the Agents view: a
    `Harness` band for each kind of `Providers` that is on the yard's machine
    or can be installed there (`Sections`, whose `rest` is the last line;
    `told`, whether the yard says what is installed), on `agents.rs`'s
    `band_shell`, with `providers.rs`'s `step_lamps`, its step button, its
    menu entries, its popovers and its state (`Footplate::providers_menu` by
    `band_key`, `providers_confirm`, `providers_failed`). No band has a
    switch. `Footplate::harness_open` is the one whose models stand open in
    its band (`toggle_harness_models`, which asks for them by
    `Model::ask_harness_lists`), drawn from `Model::harness_lists` as `parts`,
    one for each list that differs, headed by its accounts (`Part::heading`). Enter is `harness_enter`, from
    `edit_walked`, and `.` is `walked_harness_end`. The rows and words are
    plain functions, tested with no screen.
  - `src/window/inspector.rs`: a bead's sidebar and the bead expanded from it.
    Its bar, head and three tabs (`inspector_toolbar`, `inspector_head`,
    `Tabs`) serve both. `open_line_bead` expands every sidebar's bead but
    Work's, selecting it and keeping where it came from (`LineReturn`: the
    row, its sidebar, a stage's drawer), which `return_to_line` goes back to.
    `bead_pane` is the expanded bead, which `src/window.rs`'s `render` stands
    beside the list, or alone from Work (`home_open`), with `bead_foot` under
    it: Close, and Edit where `editable_bead` has one (`Model::bead_editable`,
    on Description), whose `edit_bead` opens the editor of `stagefile.rs`.
  - `src/window/stagefile.rs`: the one editor, over a stage file, a flow
    file, a prompt, a depot's role file or a bead's text, opened from the
    context drawer's tabs, Build's panel, the Apply sheet and the expanded
    bead. `editor_pane` draws it in the
    window's main area, where `src/window.rs`'s `render` stands a session's
    Screen and beside the same list, a Screen opened since over it
    (`editor_head`; `editor_text` or `editor_review` by the step; the foot with
    the buttons; what holds or refused a save, and the name to type back, over
    the foot). Close and Esc (`close_editor`, `leave_editor`) and whatever
    leaves for another row or view (`leave_main`) put it away
    (`put_editor_away`, `StageEdit::away`) with what was typed (`keeps`,
    against `seed`, what the field opened with), and a save on its way lands in
    it there. `editor_open` is an editor that stands; `draft_card` is the way
    back, drawn where the text is read (`stage_draft`, `prompt_draft`,
    `repo_draft`); an Edit of another text brings the draft back
    (`open_editor`, `editor_holds`). What an
    editor is over is `EditAt` (`StageFile(StageAt)`, `FlowFile` with the flow
    and its file's path, `Prompt` with its
    depot and `model::PromptOwner`, or the role file below): the editor, its
    review and its gate are one, and what differs is small: the digest the moved check holds (a
    stage file's, `model::line_stage_file_moved`, only where the stage is gone; a prompt's,
    `model::line_prompt_moved`), the name the gate takes back (the stage's, the
    group's or the crew member's), the weight, the unlock's reason
    (`unlock::stage_file_reason`, `prompt_reason`) and the write
    (`put_line_in`, `put_prompt_in`: `PutPrompt` over the digest the
    `Line` read named, `weighed`, the depot only for a group; a yard that has
    no such method is said in `model::PUT_PROMPT_TOO_OLD`, with the text
    kept and no mail in its place). A prompt's save reads the line again and
    leaves one line under the prompt (`prompt_saved`, over `StageSaved`): that
    it was saved, the file the yard kept the old text in (`prior_path`), that
    one more Edit with that text is the way back (no Restore), and that a
    session already running keeps its prompt. A prompt's editor also says,
    over its field (with the rows behind Show where) and again in the review under the weight line, whose the
    prompt is and where else its file is read (`reach_view`, over
    `model::prompt_uses` and `prompt_assigned_words`): the `Line` of every
    other depot of `Model::depots()`, which `read_reach` asks for once as the
    editor opens and keeps in the editor (`StageEdit::reach`, a
    `PromptReach` of `DepotRead`s, never in the model, whose one `line` is
    the open depot's), says `reading where this is used…` until they have
    all answered, names a depot that failed (`reach_unread`) and folds the
    rows past eight behind "and K more" (`show_reach`). A prompt that is a
    depot's own role file (`model::prompt_is_role_file`: `source` `depot`, a
    `found` path in the repository and the `commit` the line read it at; a
    directory depot's has no commit, so no Edit) is the third,
    `EditAt::RoleFile { depot, owner, found, commit }`, which `EditAt::over`
    makes: the same editor, review and list (from that depot's own line alone, since the
    file is its alone, so no other depot's is read), held to no gate
    (`EditAt::gated`: no unlock, no name typed back, no moved hold but for a
    prompt gone from the line) and written through `file_role_file_in`, which
    files a bead in the depot with `Client::file_bead` (its title and body by
    `model::role_file_title` and `role_file_body`) and writes no prompt. The
    review says `role_file_weight` in the weight's place, and the line a save
    leaves links the bead (`StageSaved::bead`, `filed_words`) while the line
    reads the file at the commit it was filed from; the line is not read again
    after it. One editor stands at
    a time, over either. The stage file's section stands on every flow whose source
    `model::StageSource`
    knows (`editable`): the yard's warning of a broken `## Ask` in warn and the
    controls that follow (Edit or Add stage file, Restore prior text…); the
    section is `stage_file_source` whole. Where
    the flow's stage files come from is said once, on the flow's top line
    (`flow_source_line`, over `model::line_source`), which Build draws in
    its head: a store flow whose read carries `shadows` (`LineShadow`, in
    `src/api.rs`) says it overrides the depot's file, and a repository's has the
    Edit of its own file. The one
    `StageEdit` on `Footplate` is the editor with its two steps: the text
    typed, and the review (`model::line_diff`, drawn by `change_box`, which
    the cards of Build's Save draw their change with too, at one line of
    context where the review shows three) where Save passes
    the weighty gate (`Footplate::unlock_then`, or the stage's name typed
    back where `unlock_available` is false) and only then calls
    `PutDepotFlow` over the digests the line was read at, with `weighed`:
    `put_line_in` is the one door for it, the editor's text (`SaveFrom::Editor`,
    `Model::stage_text_save`) and Build's flow (`SaveFrom::Build`) alike.
    `line_saved` leaves the line `Saved. In force for …`, `line_not_saved` keeps
    what was typed, and either has the line read again; `line_read_under` then
    puts what is open over what stands now, the flow's new name in it after a
    depot's first save (`context_follows`), and settles a save whose answer was
    lost. The text of a stage not in the yard yet is kept with Build's change
    (`keep_stage_text`), and a yard from before the call gets a bead
    (`file_text_bead`).
    A bead's text (`EditAt::Bead`) is of no depot's line and has no gate:
    `save_bead_text_in` calls `Client::reword_bead` over the body as it was
    read, and every read of a bead (`Effect::Bead`'s answer in `chrome.rs`)
    goes through `bead_read_under`, which follows another text and settles a
    save that got no answer. Texts are compared as the yard keeps them, without
    blank ends (`bead_text`). `bead_text_said` draws its draft's card and
    `Saved` over the text, in the sidebar too. `main_widths`,
    `main_reconnect` and `main_foot` are the main area's frame, the editor's
    and the expanded bead's.
    A file of a repository (`RepoFile` in `StageEdit::repo`, over a stage's
    text or, as `EditAt::FlowFile`, a flow file) is opened by `repo.rs`'s
    `edit_repo_file` at its review, with the yard's text proposed, and
    `save_repo_file_in` saves it as one commit over the commit it was read
    at (`Client::save_depot_file`), whose answer `repo_saved_words` says. A
    refusal sets `RepoFile::refused`, which offers `file_repo_bead` beside
    another try; a call with no answer, and a line read at another commit
    (`repo_line_read`), have `read_repo_again` read the file, which finds it
    saved, moves `read_at` on or holds the save (`RepoFile::moved`). Restore prior text… opens that
    review over the text the file stood as before its last save. `StageSaved` is the line a save leaves. No mail and no card: a
    crew member's proposal is still a card, in Decide.
  - `src/window/state.rs`: what the window keeps beside the model: where a
    yard stood when it was left, what waits in the yards it follows, and
    what the switch and the settings are asking or doing.
  - `src/window/typing.rs`: typing into the pane an open Screen shows
    (`toggle_typing`, `TypeInPane` on `secondary-shift-k`, an application
    action): `unlock_then` with `unlock::type_reason`, or the name typed back
    in the head (`ask_name`, `ScreenOpen::naming`), then `begin_typing`, where
    the Screen is the same (`ScreenOpen::same`) and still tells the program it
    told at the press (`typeable`). While `ScreenOpen::typing` is some the
    window's keys are the pane's: `Footplate::pane_focus` has the focus, the
    root's context is `keys::TYPING_CONTEXT`, which binds nothing, an
    interceptor of all keystrokes takes the named keys and those with Ctrl or
    Alt (`key_typed`, by the plain rule `taken`, whose names are the yard's),
    and text comes by the input handler `PaneText`, whose text in progress is
    drawn at the cursor. `send_typed` sends what waits (`Waiting`) by
    `Client::type_session`: one call out at a time, `BETWEEN` apart, a paste
    alone, with the marks (`mark`, the yard's `RowMark`, held to
    `src/fixtures/type-rows.json`) of the rows that had stood `SHOWN_BEFORE`
    as the first key was pressed (`Seen`, noted by `sync_typing` at a frame's
    start). `stopped` is the head's words for each answer, kept in
    `ScreenOpen::said`. `end_typing` is the one ending; whatever lets the
    stream go, shuts the Screen or takes the focus calls it or is seen by
    `sync_typing`. What is typed has no `Debug` and goes in no log.
  - `src/window/ui.rs`: the small pieces the window draws with: glyphs (the
    rail's icons and the menu's by `line_glyph`, in one line of `RAIL_LINE`), the
    band of its top (`ui::band`), a code or key to type elsewhere
    (`ui::mono_words`), `ui::kit_link` and `ui::keys_hint` around
    gpui-kit's `Link`, the shared
    `Choice` `SelectItem`, `ChoiceList` delegate and `Picker` wrapper around
    gpui-kit's `Select` (`SelectState<ChoiceList>`, searchable past ten items,
    used by every Select in the window: group Edit, Routing links, Voice,
    Microphone and Build's depot picker), `ui::input` around gpui-kit's
    `Input` over `InputState` (used by every plain and masked one-line field
    in the window, with `set_input_value`, `set_input_placeholder` and
    `set_input_masked` for async and window-less updates), `ui::textarea`
    around gpui-kit's `Textarea` over `TextareaState` (used by Routing's
    wrapping condition field, the stage file and prompt editor, Feedback's
    message and the composer `line`, with `set_textarea_value` for async and
    window-less updates). Long single-line strings end in gpui-pre's own
    `truncate()` ellipsis at their drawn width (with `min_w_0` and
    `overflow_hidden`), with no char budget.
  - `src/window/waiting.rs`: the parked beads' moves: the block that offers the moves
    the yard serves it (`Waiting`'s actions, one button each, with the line
    for their note), and what the moves do: pick, note, make (`MoveBead`),
    with a refusal and an unanswered call said on the card. The pick and the
    rows are the model's (`src/model.rs`); a card's note is kept under ask 0,
    which no ask has. The moves block is the Lines bead detail's, and
    Decide's only where the moves fold or the flow is broken, for a
    bead in the rows of that section (`waiting_card` answers for both, so the keys
    and the note are one), and on a yard from before the call the one
    stage-help line stands in its place (`Model::stage_help`).
  - `src/window/welcome.rs`: what a computer with no yard opens on, a
    question a screen (`At`: the account, the form that makes one, the code
    mailed for it, where the yard runs, the ways to one that exists), with no
    rail and no list until a conversation opens.
    `first_screen` is the one place that says whether one stands (`First`: a
    question, the first run from its agents on, or a yard waited for):
    `src/window.rs`'s `render` leaves the rail and the list out by it and
    draws `first_pane`. `Footplate::welcome` (a `Welcome`) is where they
    stand, and `sync_welcome` gives them the keys at each frame's start.
    `start_sign_up` asks the edge once for an account (`api::sign_up_start`, held
    to the edge's own rules by `sign_up_form`; an edge from before the code gets
    the form there and mails a link, `Welcome::mailed`), `end_sign_up` sends the
    mailed code with a password (`api::sign_up_end`) and `sign_up_ended` takes
    in the answer and signs in; while an answer is uncertain, `SignUp::attempt`
    keeps the same code and password for a retry and its sign-in. `start_refused`
    and `end_refused` say what each answer means. The sign-up underway is
    `Welcome::sign_up` (a `SignUp`), in memory alone, forgotten by
    `forget_sign_up`.
    `Footplate::account` is the account signed in to there, in memory alone,
    at `Means::edge`; `account_at` gives it for that edge's address and no
    other, and `yards.rs`'s `sign_in` then adds a hosted yard with it through
    `take_in`, the half both ways share. Its device is paired on Connect too
    (`Welcome::pairs`). A stopped yard, one at an address and Windows have
    `yards.rs`'s `away` instead.
  - `src/window/words.rs`: the window's words for its rows (what its heads
    and counts say) and the colours that say what waits and for whom.
  - `src/window/yard.rs`: the Yard view's own: `YardEntry` (Providers,
    Harnesses, Agent groups, Routing, Agents & you, Connection, Telemetry, Start at
    login), the listing
    rule (`listed` over `Facts`: an entry where one of its rows is drawn for
    the window, each by its row's condition, the operator's four where the
    yard answers and serves Providers, `providers_offered`, Agents & you and
    Connection for every window, the yard away or not, Telemetry where the
    yard answers and `telemetry_offered`, Start at login where
    `Footplate::login_offered`: a yard of this machine, `SwitchFor::Near`,
    whose yardr has not said its system has no service manager, the yard away
    or not), Agents & you's count line
    (`agents_you_count`: the style, and the Shell cards switch where its row
    is drawn), Telemetry's (`telemetry_count`: `off` or `on`) and Start at
    login's (`start_at_login_count`: `off` or `on`), the entry shown (`shown`: the picked one, else the
    first listed) and a step among those listed (`step`), all plain functions
    tested with no screen; `yard_open` (a model, or a yard away, and no first
    run), `yard_entries`, `yard_entry`; the head of the open yard
    (`Footplate::yard_head` over the plain `yard_head`: its dot, its name,
    how it is reached and, for a window not the operator's, that it is not);
    `yard_view`, the list column and pane `src/window.rs`'s `render` stands
    for the view; and the pages moved from the settings, each thing on
    them a band (`Thing`, drawn by `thing_band` on `agents.rs`'s
    `band_shell`, its name in a column the page shares, `page_names`, its
    help line under the pointer on the name, what an act came to under its
    face): Agents & you's
    (`agents_you_page`: the operator's style and the line about them, read
    and saved through the yardr of the yard's home by `yards.rs`'s
    `read_operator` and `save_operator`, asked as the entry comes to show by
    `sync_operator` at each frame's start, or a yard at an address's
    read-only sentence, with `shellcards.rs`'s bands under them, whose
    sentences stay in view as the switches' consent), and
    Connection's
    (`connection_page`: `view_setting` and `run_setting`, the web view and
    the run base of the open yard, each an `address_thing` band;
    `submit_view`, `submit_run`,
    `usual_view` and `usual_run` stay `chrome.rs`'s), and Telemetry's
    (`telemetry_page`: `telemetry_setting`, the switch's band with the
    consent words in view under it, and while on the install id's and
    the next request's, with `telemetry_turn`, `telemetry_copy`,
    `telemetry_retry` and `telemetry_page_url`; `sync_telemetry` asks
    `view_probe` as the entry comes to show, for the read-only sentence's
    Open; `telemetry_reset` stays `yards.rs`'s), and Start at login's
    (`start_at_login_page`: `yards.rs`'s `login_card`, its one band, the
    switch at its end, its help line `login_help` under the pointer and the
    faint `switch_note` under it; `set_login` stays `yards.rs`'s).
  - `src/window/yards.rs`: the yards' views: the menu at the yard's chip
    (`switcher`, whose elements `switch_items` lists and whose rows, the ones
    the arrows stop at and Enter opens, are `SwitchRow`: Config, each yard,
    Add; `switching` is the row the keys are on and `open_switch_row` opens
    one; the window of the one yard the environment names has Config alone), each
    yard's card (no setting of the yard: start at login is the Yard view's,
    whose `login_card` and `set_login` stand here) and its ⋯ menu
    (`yard_card_entries`, a kit `PopupMenu` through `agents.rs`'s
    `open_menu_spec` and `kit_hang`, kept in `providers_menu` as
    `yard <name>`, and framed by `menu_frame_through`, since a press outside
    it goes on to the settings around it), pairing and
    signing in, and the away screen with the reconnecting strip; and the
    yard row's notices, a hook delivery's with `Read whole` for the
    operator's window alone, which draws `asks.rs`'s `outside_block`.
    While the yard is reconnected to, what was up stays up, whichever it is:
    `keeps_view` (the render's arms, the Pages sheet and the Lines view ask
    it) and `reconnect_head`, the line at the top of a view with no list
    column; no view gives way to another until the yard is read again or
    given up on.
- `src/ansi.rs`: a session pane's ANSI parsed to styled lines, which
  `src/window/screen.rs` draws. Pane bytes are untrusted, so vte parses
  them and keeps only the text and its SGR styling (`Style::sgr`, which
  `src/grid.rs` reads with too).
- `src/grid.rs`: a followed pane's cells, which the frames of the yard's
  screen stream change (`Grid::full`, `Grid::frame`) and `Grid::screen` gives
  as `src/ansi.rs`'s lines. It knows what herdr writes in a frame and no more
  of a terminal: the cursor's place and whether it shows, a clear, SGR and
  text, each cell as wide as `unicode-width` says. As untrusted, so its size
  and a cell's text are bounded. It draws as far as any frame reached, never
  the blank rest of the 400 by 120 the yard streams, and gets no smaller
  until it is made anew. Its tests hold it to herdr's own read of the same
  screens (`src/fixtures/pane-*`).
- `src/model.rs`: what the window shows, without the window (rows, the open
  conversation, unread); never calls the yard, it answers an `Effect` the
  window performs. The open conversation is the open row where it is one, or
  the yardmaster's while Build is open and the window has the room for the
  column beside it (`Model::thread`, `beside`, `set_room`): one conversation
  shown in either place, so its mail is read, marked read and written to as
  the open row's is. None of it is seen or marked read while the window says
  something stands in its place (`Model::set_covered`, told at each frame by
  `Footplate::sync_covered` from `Footplate::row_covered` in
  `src/window/chrome.rs`, where a new cover is added). It is laid out as
  `MailRows` from its
  letters alone (`Model::mail_rows`, asked again only when `Model::mail_key`
  says a mail was put in), and each mail's `Entry` is made when its row is in
  view (`Model::entry`), since it depends on the crew's state, the beads and
  the time, which change with no mail. The person's queue is read in two
  widths (`Width`, which `Effect::Asks` carries): the open asks alone, which
  the state, every event's reread and the return timer make, and the whole
  queue, whose decided history is seeded by one read in the background after
  a yard's first state (`Model::seed`, which both Up arms in
  `src/window/chrome.rs` append) and read again where it shows (an opened
  "Decided") and by the person's own writes. The history stands as the last
  whole read left it, through a yard lost and found (`Model::resumed`), and
  is judged by a stamp of its own (`Read::Decided`): a whole read takes
  seconds, and an open read made after it answers first. A yard found again
  keeps what the person had: the conversations and beads read before stand
  while they are read again (`stale_mail` and `stale_beads`; mail that came
  meanwhile is marked read once that read shows it), with the picks, the
  folds and each list the yard failed to read back (`keep_unread`), and the
  window moves no scroll where the open row is the same. The rules of a
  stage file's section are plain functions here too: where a flow's stage
  files come from and whether they edit in place (`StageSource`),
  whether a file moved under an editor (`line_stage_file_moved`), the line diff the review shows
  (`line_diff`, `line_diff_rows`), where a prompt's file is read, by
  stage and crew member across the depots' lines (`prompt_uses`: one file
  by `source` and `found`, a depot's own file in its depot alone), and
  whether the window offers an Edit on a prompt (`prompt_editable`: a card
  can carry it, or it is a depot's own role file, `prompt_is_role_file`) with
  the bead a role file's change is filed as (`role_file_title`,
  `role_file_body`). So are
  the rules of Build's track: which
  stages fold into one stop from each stage's `next` and outcomes, and only
  once the pane has no room for them (`build_runs`, `build_stops`), what it
  draws of the outcomes (`build_routes`), and what stands under a disc
  (`build_who`, `build_fold_words`, `build_meta`). Build's changes are one
  list of the model's (`Change`, kept through a yard lost and found and
  nowhere else): each is to one thing (`ChangeKey`: a group's `cmd`, a
  flow, which stands as one change with what was done to it in `edits`, its
  stages with their moves, the roles set and whether it is a type's first; a
  stage's text; and what a ready stage brings beside it: a new group and a
  route card, which `build_remove_stage` and `undo` take back with it, and
  which find their flow by its name, of whatever bead type
  (`line_flow_named`)), names its depot and holds the text the line
  had (`over`) and the one proposed; `propose` puts the newest and replaces
  one to the same key (held by `build_cmd_held`),
  `undo` takes back the newest step not mailed, `filed` marks what a Save's mail was
  of, and `line_read` settles what was mailed by one comparison,
  `line_cmd_now`: landed (the change goes), moved (it stands as words until `forget`) or
  still waiting (it stays marked). The track's flow with the stages added to
  it is `build_flow` (`build_flow_added` lays them in, `build_add_stage` adds
  one, `build_link` its moves), and `follow_flows` lays them over each read of the
  line. A flow is saved, not filed: `flow_review` is what the review draws and
  the `FlowSave` it sends, whose flow is `line_flow_json`, with every stage's
  role record as it was read (`api::StageRole`, which keeps what it does not
  know in `more`: a record left out is one the yard removes), and `flow_saved`
  takes the answer in. A type's first flow is `draft_flow`, whose save carries
  every text, since the yard takes none over. The mails are for the rest:
  `line_cmd_mail` (a command of several words is `line_cmd_general_mail`,
  one `G:` line a word), a new group's and a route's, each made for a change by
  `build_change_mail` and joined by `build_save_mail`; `build_cards` draws
  the card of each from the line in the yard's own words (`BuildCard`), for
  the view Save opens. So are the rules of
  a stranger's text the operator reads: a body's lines and text through
  `letters` (`message`), where it folds (`fold`), and which card or
  delivery is asked for when (`Model::held_wanted`, once for each `held`
  count of a card the open row shows, and `Model::toggle_payloads`, on a
  press alone), each for the operator's window alone and both stopped for
  good by a yard's `no such method`. A code card's sign-in code is kept in
  the model while its card is on screen and no longer (`Model::login_code`,
  `Code`, whose `Debug` never prints it): `Model::code_wanted` asks for it
  with the row's opening, one `Effect::LoginCode` for each open ask that
  carries `shows_code`, once for each opening and whatever the window runs
  as, `login_code_read` stands the yard's answer or its refusal's line on
  the card, and `codes_held` lets go of every code but the open row's open
  cards' (when another row opens, in `reselect` with each change of the
  open asks, and with the yard left); `Model::resumed` carries none over a
  yard lost and found, which asks again under the count of reads
  (`code_generation`) that stands for no answer of the model that is gone.
  So is the Providers read
  (`Effect::Providers`, `Model::providers`, `providers_offered`,
  `providers_needing`): the yard runs its agents to answer, for up to 20
  seconds, so `Model::ask_providers` is asked by nothing but the window's
  becoming the operator's, the yard's being read whole (both `Update::Up`
  arms of `src/window/chrome.rs`, beside `seed`) and the view's opening, all
  through `Model::ask_agents` (but at a yard that keeps lists of models, whose
  answer runs nothing: `Model::providers_changed` asks it again on the events
  that move who runs on which account, once and once more), which asks the
  Agents view's other two reads
  with it: `Groups` and `Routes` (`Effect::Groups`, `Effect::Routes`,
  `Model::groups`, `routes`, each with its notice, unserved flag and
  generation in one `Listed` holder), which the yard answers from its store,
  so they are read again on the events that change them
  (`Model::groups_changed`: `group_set`, `group_removed`, `group_renamed`,
  `route_added`, `route_set`, `route_removed`, and for the routes alone,
  whose `now` moves with them, `limits_read` and `source_read` as well, a
  group's set reading both; one read at once, one more
  when it is back if events came meanwhile) and `Model::resumed` carries them
  over a yard lost and found as it does the providers;
  an answer of an older ask than the newest is dropped by its generation,
  and `Model::resumed` carries the last read over a yard lost and found.
  That read is `Effect::ProvidersKept` (`skip_models`, which runs nothing)
  until `Model::providers_kept` finds that the yard keeps no lists of models
  (`Model::keeps_lists`) and asks `Effect::Providers`, which no yard that
  keeps them is ever sent. Such a yard is asked for one list at a time
  (`Model::ask_model_list`, `Effect::ModelList`, each kind and name with a
  generation of its own in `list_reads`); `Model::place_list` is what stands
  for a name, and `Model::models_said` what a kind lists for all who run it,
  for the view and for what needs the person.
  `ask_providers` asks the status with it (`Effect::ProviderStatus`,
  `Model::provider_status`, with a generation, notice and unserved flag of
  its own): the yard answers that from its store, so it is read again on the
  events `limits_read`, `group_set`, `group_removed`, `login_led` and
  `session_harness_error` of the reason `not_logged_in`
  (`Model::status_changed`): one read at once, then one more when it is back
  if events came meanwhile. `providers_needing` returns a `Need` for each
  cause that needs the person, in the order a lost sign-in, a used-up window
  (`window_used_up`, held against the time it is asked at), then a kind
  whose agent lists no models, which stands once, as signed out, for a kind
  that is both; a paused group is none (the person paused it, and the view
  reads it from `ProviderStatus::paused`); the dots on the yard's chip and on
  Config in its menu, the
  "Providers" entry's dot, the pane's "N need you" and its tinted rows are
  all that one list.
- `src/api.rs`: the yard's socket API (calls, event stream, their JSON), by
  socket (unix alone) or at an address over TCP+TLS; HTTP hand-written, no
  client library. `Client::user_open_asks` reads the open asks alone and
  reads `UserAsks` instead on the yard's whole words `no such method
  UserOpenAsks`, nothing kept of the yard being old.
  `Client::identity_held_payloads` and `Client::hook_payload` are the
  operator's two reads of what a stranger sent (`HookPayload` is a base64
  string of the body's bytes). `Client::screen_stream` opens the stream
  of a session's screen (`ScreenLines`), on the code of the events' (`Lines`,
  which is either), plain or sealed, asked once and never again by itself.
  `Client::login_code` is the read of a code
  card's sign-in code (`OpenAsk::shows_code`), which the yard holds in
  memory: nothing of its answer is quoted in an error. `Client::providers`
  is the operator's read of
  the yard's harness kinds, with who runs each, the provider each of those
  burns, the maker of each provider word and the models its agent lists
  (`Providers`); `Client::providers_kept` is the same with the lists of models
  as the yard keeps them (`ModelList`, `ModelRow`), and `Client::model_list`
  with the one list of a kind that a `ListFor` has. `Client::provider_status` is the operator's read of what
  the yard's store holds of them, which runs nothing and is cheap: each
  provider's plan and usage windows with when the daemon told them, which
  source reads each kind's limits, the groups paused and the kinds signed
  out (`ProviderStatus`). `Client::groups` and `Client::routes` are the operator's reads of every
  group of the yard (its runner, the config keys the Agents view reads, its
  limit, a manual group's members: `Group`) and of every route (`Route`: its
  filters, its first group and the others after it, `RouteLink`, where the
  name `WAIT` ends the chain; `Route::links` yields the chain, and a route
  with no depot is a yard default; `now`, a `LinkNow` for each link up to
  the one that takes, cannot be judged or waits, its state a string, empty
  from a yard before it), both of the store and cheap.
  `Client::provider_step` asks the yard for the card of a harness kind's
  step (`install` or `sign_in`, never `use`) and answers its bead and ask
  (`ProviderCard`). `Client::put_group_settings` changes a group at once
  with no card (`PutGroupSettings`: keys set and unset, its limit, each
  over what was read, `weighed` where more than a limit or an effort moves)
  and answers it as it was and is (`GroupChange`); the Agent groups switch
  sends its limit alone. `Client::put_crew_settings` plans a change of what a
  crew member runs on (no `expect`: nothing is saved) or saves it over that
  plan (`CrewChange`, whose `expect` is the answer as the yard wrote it).
  `Client::ready_stages` is the operator's read of
  the reusable stages of every line the yard knows, of one type, each with
  its stage file and its line's group (`ReadyStage`). `Client::put_depot_flow`
  saves a line's flow, its stages' texts or both in one call (`FlowSave`, each
  over the digest it was read at) and answers the flow as it stands.
  `Client::file_bead`
  files a task for the person in the depot a project names (`FileBead`) and
  answers the bead: the window files a depot's own role file's new text with
  it. `Client::reword_bead` changes a bead's text over the one it was read
  with (`RewordBead`). `Client::put_blob`
  gives a file of up to `BLOB_PART_BYTES` (384 KiB) whole with `PutBlob`, and
  a larger one in parts with `PutBlobPart`, so that each call fits the 1 MiB
  a call through the edge is bounded to: in order, each from where the last
  answer said the yard holds the file to, resent once from the count in the
  words of a part refused for starting past it, and the file whole where the
  yard says `no such method PutBlobPart`. The edge's 413 for a call past 1
  MiB reads as a refusal with the code `too_large` (`Error::too_large`,
  `edge_too_large`), which `src/window/rail.rs` puts in the words of
  `model::over_edge` for the attachment it marks. `Client::reply_mail`
  answers one letter by its seq, with no recipient and no `on`.
  `Client::mail` takes the
  `on` line a window says of what it showed (`model::on_line` joins its
  parts: the view's name, then depot, flow, stage and bead, empty ones left
  out) and sends it as `Mail`'s `on`; a yard from before the argument
  refuses it by name (`no_mail_on`) and is sent the same call once more
  without it, so the mail goes either way. `mail_peer` and notes carry none.
- `src/session.rs`: follows one yard on a thread: login, initial state
  (the queue open alone), stream, retry.
- `src/e2e.rs`: the channel between a paired device and its yard, as bytes
  only: the Noise_IK handshake a sealed pairing and a yard's opening run
  (by snow, no Noise construction of its own), and a session's sealed
  records, each carrying its sequence and index with the session tag, a
  direction, its call's id and, on a first record, the outer path and
  stream marker as associated data, opened against their own call with a
  sliding replay window. Which calls are sealed is `src/api.rs`'s; the
  key a yard is pinned by is kept in `src/yard.rs`.
- `src/pake.rs`: a pairing code that is typed or read aloud, redeemed
  through a PAKE, as bytes only: the device's half of SPAKE2 in RFC 9382's
  P-256 suite, which the yard pins, run by pakery (no PAKE arithmetic of its
  own), as three states (start, finish, verify) so that the device's key is
  sealed and the answer opened only on a run whose yard has shown that it
  holds the code; the code's cleaning as the yard does it, the password's
  scalar, and what is sealed under the run's key. The yard's half stands
  beside it for the stand-in yard of the tests' alone. Its three posts are
  `src/api.rs`'s (`pair_hosted_pake`), and which pairings run it is
  `src/window/yards.rs`'s: a typed code at a hosted yard of the account's
  own, never a member's (the edge hands out a member's code, so no PAKE
  on it seals that device) and never a direct yard's.
- `src/voice.rs`: the voice session's rules, as plain functions and one small
  book, tested on any system: the request the spoken sentences stand for (every
  request since the last delegation, in order, noise tags and greetings cut),
  which answer the voice is given to speak and under which delegation's id,
  the queue its speech waits in and
  drops (the server's padding let go, a holdoff that counts what it throws
  away) and holds: the stream arrives at the pace of the clock, so without a
  hold the queue ahead of the speaker is empty by design and a chunk a tick
  late is silence in the middle of a word, at the start of every stretch and
  at every stall. A stretch therefore waits for `MARGIN` of audio to stand
  queued (or that much of the speaker's own time to go with some queued) and
  waits again whenever the queue runs short or is dropped; `MARGIN` is 300 ms,
  mckean's pick after hearing Android's 200 ms on his phone. Its doc says what
  smaller holds showed on a seeded link played through `Render`
  (`tests::measure_the_margin` prints the table), and a queue made with no
  margin plays at once, which the older tests stand on. The queue counts what
  the session's audio did, which the
  session writes to the log twice, once when it stands (the format asked and
  the one resolved, the margin) and once when it ends (chunks and their gaps,
  the pace as audio against the clock, the times the speaker ran out inside
  speech, what the hold cost): numbers and the module's own words, never the
  provider's text. What `session.started` says the audio came out as is read
  by `parse` (`Resolved`) and checked before `Update::Started`, which is what
  the window opens the devices on: a session whose audio is not PCM at 24 kHz
  is refused in words and closed so that it does not bill, and one that says
  nothing, or leaves a field out, plays as asked. The module also holds the
  instructions and the state words, the voices GPT-Live offers
  (`VOICES`, which the Voice settings' picker lists and a session is started
  in, from OpenAI's reference), and the events of OpenAI's GPT-Live, which
  this is the one module to speak (no provider trait, and no setting to
  choose another provider). Below the rules, the live socket itself: a
  hand-written WebSocket over `src/api.rs`'s TLS (its upgrade's accept key is
  the one SHA-1 in the tree, `sha1_smol`), and the session's one thread in the
  `FollowControl` manner, which owns the microphone's frames in and the
  speaker's queue out; the devices that plug into those ends are
  `src/audio.rs`'s, and the window's one composer button (voice, send or
  stop, by what the box holds and whether a session stands), which starts
  and ends the session, and the speaking of the open conversation's
  answers to it, are in `src/window/bead.rs`. The caption, the meter, the
  idle rule and the gap that ends the person's utterance are plain
  functions here too, and the thread tells that gap by a `Clock` it is
  handed (`gated_start_by`), which a test holds, so that no load can bring
  the gap on between two of its steps. `stand_in` serves `src/fake.rs`'s
  `Live` on a loopback WebSocket, for the tests and the voice shot.
- `src/yard.rs`: picks which yard opens (socket or address, token files,
  hosted sessions); tokens live beside the settings, never in them.
- `src/settings.rs`: what the window keeps between runs, one JSON file in the
  platform config dir (`%APPDATA%\footplate` on Windows).

Text and drawing helpers:

- `src/draft.rs`: what is written and not sent yet, per conversation; neither
  calls nor draws.
- `src/save.rs`: a picture or a mail's file saved to a file, as plain functions tested with a
  temp folder: the Downloads folder (`XDG_DOWNLOAD_DIR`, else `~/Downloads`),
  the name it goes under (the file's own, held to the yard's rule for names
  that `src/draft.rs` keeps and, on Windows, to what that system keeps a file
  under: no device's name, `:` or `< > " | ? *`, else its hash and format),
  which of a mail's files the system may be asked to open (`OPENED`, `opens`,
  `holds`), and the write, which creates each file or fails, so that no file is
  overwritten and no link followed, and numbers a taken name (`name (2).png`:
  a file, a folder or a link to one stands there). The folder is
  `Means::downloads`; under test it is none, so a test never writes the
  person's own Downloads, and one that saves points it at a temp folder.
- `src/select.rs`: a message's text with mouse selection, one at a time.
- `src/markdown.rs`: the light Markdown messages draw with (code, one-level
  lists, headings to h3, tables, quotes, rules, bold/italic, named links);
  the rest stays as written.
- `src/theme.rs`: the light and dark palettes, and the two mixes of them
  Build draws with (`Palette::curve`, `Palette::picked`); and gpui-kit's
  theme built from a palette in code (`kit_theme`, at the rem of the text
  size), which `kit_follow` switches the kit to as the window is drawn,
  where the look, the desktop's under Auto, or the text size changed. It is
  for the kit's components alone; footplate's views draw with the palette.

Platform surface:

- `src/notify.rs`: OS notifications; rules as plain functions (what is told
  of, and whether a burst sounds), then macOS's notification center and
  Linux's `notify-send`.
- `src/tray.rs`: the Mac menu-bar item and the Linux tray item, with the
  yards menu.
- `src/dock.rs`: the number on the macOS Dock icon.
- `src/taskbar.rs`: the Linux desktop entry and window icon; an entry that
  shows in the menu (the archive's `assets/linux/footplate.desktop`, copied
  there) is the person's, and stays.
- `src/shown.rs`: whether the window shows, on Linux, where gpui tells of
  neither a minimized window nor a hidden one (macOS asks AppKit, in
  `src/main.rs`): the rule is a plain function of the compositor, the X
  server's word and the age of the window's last frame, tested on any system.
  Under X11 the word is `_NET_WM_STATE_HIDDEN`, read on a connection of its
  own that is kept; under Wayland the compositor says nothing, so it is the
  frames a standing voice session has the window stamp (`Means::frame`),
  and a window that others cover wholly sends none, so it counts as hidden.
- `src/sway.rs`: the window kept in sway's (or i3's) scratchpad where
  closing would else quit (`settings::Closing::Keep`, decided by
  `Settings::closing` over `settings::System` and whether a tray draws the
  item, `tray::Tray::drawn`, asked of the StatusNotifierWatcher): the i3
  IPC's frames, where footplate's window stands in GET_TREE's answer (by
  its process under sway, by its X11 window under i3), the commands and
  their answers as plain functions, and `stow` and `show` over the socket
  `SWAYSOCK` or `I3SOCK` names, tested against a stand-in. The window's
  close handler (`src/window.rs`) stows it and keeps what `stow` answered
  in `Footplate::stowed`; `chrome.rs`'s `forward` shows it again.
- `src/unlock.rs`: the system's unlock in front of a weighty approval
  (the Mac's LocalAuthentication, Linux's polkit with the action in
  `assets/linux/`), with the reasons as plain functions (an ask's
  approval or giving, a stage file's change, a line's, a file's in a repository, a prompt's);
  where no unlock is offered, the card takes the ask's number typed
  back instead (`Approval::TypeBack`), and a stage file's, a flow's or a
  prompt's review the stage's, the flow's, or the group's or crew member's
  name.
- `src/titlebar.rs`: the window's title bar options per platform, and on
  macOS, where the content reaches up into it, the drag and double-click on
  the window's top strip, which gpui has no call for there.
- `src/webview.rs`: a kept page drawn in the system's web view, held to
  the page cage (design footplate-yk75, sections 3.2 to 3.4 and 3.6). The
  rules are plain functions tested on any system: the cage as a `Cage` the
  caller passes (`Cage::PAGE`: yardr's `scriptedPolicy` and
  `scriptedHeaders` with `no-store`, `SCRIPTED_HEADERS`, pinned word for
  word by a test; the content rule list's JSON, `PAGE_RULES`; the
  navigation rule `navigation(url, first_load)`: the first load of
  `PAGE_URL` loads, an `https:`, `http:` or `mailto:` address is handed to
  the caller to ask the person about, the rest refused), the scheme's
  `answer` (the document at `yardr-page://page/`, anything else 404),
  `ask_ready` (an asked address takes a press after `ASK_HOLD`), and
  `PROVED_WEBKIT` with `web_view_allowed(macos, webkit)`, an exact match of
  both; `PROVED_WEBVIEW2` (158.0.4370.61) with `webview2_allowed(runtime)`,
  an exact match of the WebView2 runtime's full version, and `proved_runtime_line`;
  and WebView2's pieces (`browser_arguments`: the dead proxy, WebRTC's UDP
  only through it, no background network; `user_data_folder`, and `stale_folders`, the
  `process-<pid>` folders of runs gone that a run's first view removes, its
  own removed on `BrowserProcessExited`; `header_block`, `reason`, `pixels`, `script_text`). Behind
  `cfg(target_os = "macos")`, `WebView`: a `WKWebView` made as
  a subview of a raw AppKit handle at a `Rect` in window points (`place`,
  `hide`), with the nine belts (the headers on a real `NSHTTPURLResponse`
  from the `Scheme` handler; no script message handler or user script; a
  non-persistent store per view; the rule list compiled before the one load;
  the dead proxy, a loopback port bound and never answered, set through
  Network's `nw_proxy_config` looked up with dlsym on macOS 14 and later;
  the `Delegate`'s navigation rule, no new window, capture denied, no open
  panel, no fullscreen, no download), what it tells (`Event`, with when,
  `told`), and `this_mac`, the macOS version and the WebKit framework's
  `CFBundleVersion`. It names no gpui type. Kept by its caller, never in a
  global: the Pages pane holds it (`pages.rs`), and `keys_back` and
  `events` are what it asks of it besides `place` and `hide`. A debug build adds what the
  proof needs (`evaluate`, `hover_at`, `click_at`, `snapshot`,
  `window_number`, `proxy`). Behind `cfg(windows)`, the same `WebView`
  over WebView2 (webview2-com, its loader linked statically, so no DLL
  ships): a controller over the window's `HWND` made in an InPrivate profile
  of its own, `yardr-page` registered as a scheme and every request answered
  by `answer` through `WebResourceRequested`, web messages, host objects,
  dev tools, menus, accelerators, autofill and reputation checks off,
  `NavigationStarting` by the navigation rule (`WebView2Navigation` lets
  `NavigationCompleted` restore `PAGE_URL` once after a cancelled navigation
  fails, up to `MAX_PAGE_RESTORES` times per view for user navigations and
  `MAX_SCRIPT_RESTORES` separately for scripts, since WebView2
  158 can leave a blank page), frames' navigations, new
  windows, downloads, external schemes and screen capture refused,
  permissions denied, the dead proxy one loopback port for the process;
  `this_runtime` reads the runtime's version (None where there is none).
- `src/wpe.rs`: what a Linux system has for drawing a kept page (design
  footplate-fpfs): the system's WPE WebKit, opened at run time by `dlopen`
  through libc (`libWPEWebKit-2.0.so.1`; nothing linked or bundled, and a
  system without it starts as before), read once a run by `here` on a
  thread `main` starts: its version, whether WPEPlatform is there, `ID` of
  `/etc/os-release`, whether `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` is
  set, whether a variable turns WebKit's remote inspector on
  (`INSPECTOR_VARIABLES`, `inspector_on`), and `build_hash`, a SHA-256 over the files that carry the cage as the
  loader resolved them (`hashed_paths`: WebKit, its processes and injected
  bundle, libsoup, libgio, and the `bwrap` and `xdg-dbus-proxy` WebKit was
  built to start, `built_path`; the processes are in the folder it was built
  to start them from, `built_folder`, else in `wpe-webkit-2.0` beside the
  library, where the bundle always is), none where a file cannot be read; the log
  keeps a line of it (`found_line`). `wpe_allowed` matches a hash against a
  list given (`PROVED_WPE`: `ProvedWpe`, a build, its packages' `label`, the
  bead and the link's two residue counts, which `proved_wpe_line` prints)
  and the passes this machine's own proof kept (`Kept`, the same with the
  proof it passed, `proof_hash`: the fixture, the
  proof's and the cage's code (`PROOF_CODE`) and the version, and the day) under the proof that runs now.
  The kept passes are `KEPT_FILE` (`proved-wpe`) in the log's folder
  (`state_folder`), one `kept_line` each, `kept_parse` taking a line whole or
  not at all, written by `keep` to a file beside it and moved over it. A
  build on neither is proved by `proof_here`, which `prove_if_unproved`
  starts on `main`'s thread after `here` (or logs the kept pass), once a run
  on a thread of its own: `proof_read` reads what the proof needs (the kernel's user-namespace
  switches, its packet sockets by asking for one (`packet_gone`: a family the
  kernel does not know, with the running kernel's modules gone, is a restart
  to make)),
  `proof_blocked` says the first that is missing (`Blocked`, its `words`),
  else `footplate --page-proof --keep <folder>` (`PAGE_PROOF`) runs as a
  child by `run_child` with `PROOF_DEADLINE`, `proof_ended` reads how it
  ended (its last `PROOF_WHY` line where it did not pass), and a pass counts
  only once the file, read again, lets this process's hash draw; the log
  keeps a line of it, and no failure is kept. `window/pages.rs`'s
  `linux_held` and `proving_held`
  turn what was read into the pane's sentence (`Held`'s Linux rows). The
  rules are plain functions tested on any system; the reads are behind
  `cfg(target_os = "linux")`. It also holds the page thread (`page`, design
  sections 3.2, 3.3 and 3.5): one thread for every WPE call of the process
  (WebKit takes the first thread that calls it for its main one), with a
  `GMainContext` of its own pushed as its default and a 16 MiB stack, which
  takes orders on an `async_channel` (woken by `g_main_context_wakeup`) and
  dispatches GLib between them. GLib, GObject, Gio, libsoup, WPE and WebKit
  are reached through `dlsym` on that one handle, in a table of their C
  functions (`Api`). Four GObject types of footplate's own subclass
  `WPEDisplay`, `WPEView`, `WPEToplevel` and `WPEInputMethodContext` through
  `g_type_register_static`,
  over `#[repr(C)]` copies of the 2.54 class structs, refused where GObject's
  size of a parent's class differs (the instance takes the parent's size as
  GObject says it, since WebKit's is past its header's); the display answers
  `connect`, `create_view`, `get_keymap`, `get_clipboard` and
  `create_input_method_context` (the subclass, which sets no
  `filter_key_event`, so WPE filters no key with it; its `committed` signal is
  how text reaches the page, `commit`, and its `preedit-*` signals with
  `get_preedit_string` the text in progress, `preedit`, `preedit_signals`;
  `set_cursor_area` tells the pane the caret), the view `render_buffer` and
  `set_cursor_from_name`. The display's `WPEClipboard` is watched
  (`notify::change-count`): a change reaches the system's clipboard as
  `Event::Copied` only where the copy rule (`CopyWatch`, armed by a copy key
  of `clip_key` forwarded, for `COPY_HOLD`) carries it, and a paste key's
  `Input::Clipboard` fills it (`fill`). A
  `PageView` (the pane's handle) opens a page under a `Cage` and holds an
  id; dropping it closes the view. In go a size, a frame drawn, shown or
  not, and `Input` (`Ask`), which `post` makes WPE's events of (the press
  count WPE's own, a release's none), the view's focus or a commit; out
  come `Event`s: a `Frame` (the SHM buffer copied once by
  `packed` into B, G, R, A bytes, the buffer released at once and said
  rendered only when the pane says it drew the frame), an asked address, the
  cursor's name, `Stopped` (`web-process-terminated`) and `Failed`. Each
  view carries section 3.5's belts: the `yardr-page` scheme answered by
  `webview::answer`, no script, handler or extension directory, an
  ephemeral network session, `PAGE_RULES` compiled into
  `$XDG_RUNTIME_DIR/footplate/content-rules` (`rules_folder`) before the
  page loads, the dead proxy (`proxy_uri`, a loopback port bound and never
  accepted on), `decide-policy` by `decide` over `webview::navigation`, no
  `create`, permissions denied, the file chooser cancelled, fullscreen
  refused, WebRTC and media off, downloads cancelled, WebKit's context menu
  answered with none; no view opens where
  WebKit's sandbox is turned off or its remote inspector on. WebKit aborts the process where its
  sandbox cannot start, so `footplate --page-check` (`PAGE_CHECK`,
  `page::check`, answered first in `src/main.rs`) paints an empty document
  under the cage and exits 0 at its first frame, and a run starts it as a
  child once (`check_failed`, which `pages.rs`'s `engine_here` asks only
  where a page would otherwise draw, and which `check_fault` reads: a
  `CheckFault`, the sandbox, a missing library by its name, or stopped)
  through `run_child`: a program, its
  flags and a deadline, in a process group of its own, answered as a
  `ChildRun` (exit status, signal, whether it timed out, its last lines),
  which the proof run on this machine takes as well. A debug build's
  `footplate --page-draw <html> <png> <scale>` runs that check, then draws
  the file at 1280 by 800 and writes the last frame as a PNG, and every
  build's `footplate --page-layout` (`PAGE_LAYOUT`, `page::layout`) asks the
  installed library whether the copied structs fit, with no compiler and no
  headers: a subclass of each WPE type has a `recorder` in every slot, and
  WPE's public function for each slot of `SLOTS` (every one footplate fills,
  which a test reads the source for) must reach the copy's, once and with the
  arguments given (`slot_held`, over the `Call`s noted), and GLib's structs
  and the class sizes are read back from GLib (`Layout`, `struct_held`). Those
  rules and `layout_ended`, which reads how the child ended, are plain
  functions. `page::probe` is what the proof asks of a view:
  `evaluate`, posted pointer events (`pointer`), the dead proxy's listener
  and the downloads' counts, in every build and answered only in a process
  the proof marked (`set_proving`), so a window's page thread evaluates no
  script and posts no input of its own; and, a debug build's alone,
  `Breaks`, belts the proof takes off. The input's rules are plain
  functions: `Input`, the `MODIFIER_*` and `BUTTON_*` of `WPEEvent.h`,
  `keysym` (gpui's key name and character to an XKB keysym by `NAMED_KEYS`)
  and `scroll` (gpui's pixels and lines to WPE's deltas).
- `src/view_cage.rs` is the Mac Lines view launcher and proof. Before the window,
  `--view-proof` starts the host and `--view-cage` its Seatbelt trampoline.
  The host waits for the status pipe and checks the child's sandbox before
  giving it the request. `scripts/test-view-cage-mac.py` drives both profiles
  with `scripts/view-cage-mac.c` and the GPU profile with Signalbox.
- `src/plugins.rs` checks the signed catalog (its signature by
  `src/release.rs`), `FPLVIEW1` envelope, platform, checksum and paths, and
  stages a Lines view before replacing its package. Launching is separate
  from installing. On Linux `Plugin::launch` calls `Plugin::command` to
  check the package again and unpack it for this launch. `linux::command`
  builds the bubblewrap arguments from the manifest, stage and device
  names. Only the worker runs `linux::check`'s namespace probe. The pane
  and Settings read its cached result through `supported`. The watchdog's
  `View` holds the stage until it reaps the child.
  On Apple silicon `Plugin::launch` takes the view's
  lease, checks the signed payload again and verifies the sealed tree and
  bundle before `view_cage::launch`. The watchdog owns the cage through
  child exit and cache cleanup. The lease outlives both.
- `src/view_install.rs` installs a Mac view once in its own read-only directory
  beside the envelope, swapping on update. It shares quarantine, sealing
  and code checks with the install proof (footplate-g4cn).
  `--view-install` uses `plugins` and adds a `SecStaticCodeCheckValidity`
  check against the view's
  code requirement (`requirement`). It expands once, read-only, into a
  directory of the view's own, or on each launch. It quarantines or not, and
  starts the view through `view_cage::launch`. It times each step from the
  download to the first frame read whole. `scripts/proof-view-install-mac.sh`
  runs its four arms and the Metal cache cold and warm.
  On Linux the same flag takes a local package or URL. It uses
  `plugins::proof_install` to store and launch with the supplied key.
  `scripts/proof-view-linux.sh` signs `scripts/view-cage-linux.c` for
  both profiles, checks a Signalbox frame, the missing-bubblewrap refusal
  (debug builds only) and stage cleanup. It saves that frame, whose pixels
  `--frame <path>` (Linux only) writes, as `signalbox.png` and fails one of
  one colour (the row "Signalbox picture"), and names the Vulkan devices
  the GPU cage offers (the row "Vulkan devices in the cage").
  `scripts/test-view-linux.sh` drives the script with stand-ins in the gate.
- `src/cage_proof.rs` (debug builds on a Mac and Windows, every Linux
  build): the page cage's proof, on a Mac and Windows
  run by `scripts/test-page-cage.sh` through `FOOTPLATE_PAGE_CAGE` from
  `src/main.rs`: `src/fixtures/page-cage.html` (grown from yd-hqz1's
  script-test.html) drawn in `WebView` in a plain gpui window at a
  `canvas`'s bounds, its script rows read, its link rows driven (a script's
  click, a click handler, a mouse click posted, two addresses a quarter
  second apart), and every lookup (the mDNS group, under a random `.local`
  label: no `sudo`; on Windows LLMNR's groups too, and a row's host joined
  to the label by a dash, `Listeners::joint`, which Windows' resolver puts
  on the mDNS group where it sends three labels to the DNS server alone; a
  Windows run whose groups are all deaf goes on and fails by name,
  `no_control`), connection (a TCP listener per row, and the dead
  proxy's port, with the `CONNECT` line each sent) and datagram (the STUN
  row's UDP listener) counted, each listener checked to hear first. It
  passes on every row held and every count zero but the two accepted
  residues (`Residue`: the STUN datagrams and a link's activation's
  connections, recorded and no gate) and prints the line for
  `PROVED_WEBKIT` or `PROVED_WEBVIEW2` with both counts (`Engine` is which).
  On Windows `script_links` runs each pair in `LINK_PAIRS` in a fresh
  `WebView::link_pair` before the real clicks. The proof alone fills a
  different timer in the fixture for the first restore. All views share
  the listeners and proxy and contribute their events and message counts;
  it shoots the window, or the web view's own picture where the screen
  cannot be shot (on Windows, always that picture). The `windows` job of
  `.github/workflows/windows.yml` runs it where a run asks (`page_cage`),
  keeping its output, and never fails on it. The rows, the residues, the
  resolver's answer (`no_such_name`), the proxy's lines (`proxied_target`)
  and the verdict (`Seen`, `Verdict`) are shared by every engine; on Linux
  (`Engine::Wpe`) a STUN datagram gates and a link's residue is two counts,
  at the link rows' listeners and at the dead proxy, which the line for
  `PROVED_WPE` carries. `src/cage_proof/linux.rs` is Linux's run, `footplate
  --page-proof [--keep <folder>] [<shot>]` (`run_from`, `proof_args`), which
  `scripts/test-page-cage-linux.sh` starts and so does `wpe::proof_here`,
  answered in `src/main.rs` before any thread: `HOME`, `XDG_DOWNLOAD_DIR` and
  the rest in a temporary folder, `src/netns.rs`'s namespace and sink, a
  resolver on `127.0.0.1:53` counting every lookup, each control heard, the
  layout check (`layout_check`: `footplate --page-layout` as a child, whose
  failing line or signal fails the proof), then
  `wpe::page`'s view with no window, its rows by `probe`'s `evaluate` and its
  links by posted pointer events, the packages' versions (`packages`) and,
  where named, the PNG of its last frame. A pass with `--keep` is kept there
  (`wpe::keep`); any other end prints `wpe::PROOF_WHY` and the verdict's first
  failing line (`Verdict::why`) or the error last. A debug build's
  `FOOTPLATE_PAGE_CAGE_BREAK` takes belts off
  (`proxy`, `route`, `drop`, `layout`, `download-policy`, `download`) to show
  it fail.
  `.github/workflows/linux.yml`'s `page-cage` job runs the script in a
  container of the image a run names (`page_cage`, Arch's for x86_64).
- `src/netns.rs` (Linux builds, and tests): the namespace the Linux
  proof runs in (`enter`: user, network and mount, `lo` up, `resolv.conf`
  naming `127.0.0.1`, `nsswitch.conf`'s `hosts:` made `HOSTS_LINE`, `files
  dns`, by `nsswitch`, the system's resolvers' sockets hidden) and its sink
  (`Sink`: `lo` the default route of both families and a packet socket on it,
  which counts each outgoing packet by where it was bound, `packet_target`,
  but the kernel's chatter, `left_out`, and what is bound to the namespace's
  `own` addresses, and never answers; `finish` ends it with the counts and
  how many packets the socket lost, any of which fails the proof), with the
  control address the sink must count (`CONTROL`).
- `src/log.rs`: what footplate says on stderr, kept as well in a file in the
  platform's log directory, with the time, where an app started by the
  Finder or launchd has no stderr to find it on; the path rules as plain
  functions, then the file and its cap.
- `src/audio.rs`: the film's speaker (`film`, at the device's own rate) and
  the voice session's microphone and speaker, mono PCM16 at
  24 kHz in and out whatever the devices speak, and nothing of any provider.
  The rules are plain functions tested with no device, calling the callbacks
  as a device does (the resampler, `Capture` for the microphone's, `Render`
  for the speaker's, the names a person tells the devices by, and `pick`,
  which of the microphones the host lists a kept id opens: the default where
  it names none); the devices are cpal's behind `cfg(any(macos, linux))`,
  opened on their own default format, and elsewhere `open` says there is no
  audio. The microphone `open` takes is the id the settings keep
  (`Input::id`, the host's own: the UID on a Mac), and `inputs` is the one
  listing of them, which the Voice settings' picker reads through
  `Means::inputs` and which opens no device, since ALSA opens one to read its
  format. CoreAudio is bound through objc2 and needs no C library; Linux's
  ALSA backend is the one C library this adds: `libasound2-dev` (with
  `pkg-config`) to build, and `libasound.so.2` at run time. A Mac's consent
  to the microphone is read apart from the devices, since an app without it
  is given silence and no error: `Consent` is AVFoundation's authorization
  status for audio (through objc2-av-foundation, behind `cfg(macos)`),
  `allowed` turns a refusal into words, and `open` asks the system and waits
  for its answer when consent has not been determined, before opening the
  microphone, then reads it again after (`consenting`).

Setup, release and tests:

- `src/feedback.rs`: what the Feedback form sends, and where: one survey
  answer to yardr's PostHog (EU) with the project's write key, carrying the
  message, the version, the OS and the email where given, from an id made for
  that send; the key and the survey's id are two plain constants, and with
  either empty there is no project, so no button. It sends by
  `api::post_json`, the post to a site that is no yard.
- `src/film.rs`: a film decoded by the system's `ffmpeg` and `ffprobe`, found
  at each Play (`Tools::here`, none on Windows) and run as children, never
  through a shell; nothing is linked or bundled. The rules are plain functions:
  the arguments (`probe_args`, `picture_args`, `sound_args`, each held to a
  local file that is an MP4), what the probe says (`read_probe`, a `Film`), the
  size it is decoded to (`fitted`, never up). `Player` holds the film's
  temporary file, a child for the picture (BGRA frames through a queue of
  `WAITING`), one for the sound (into `audio.rs`'s `film` speaker) and which
  frame is due: the sound leads, or a clock where there is none. `turn` gives
  the due frame and when to ask again, `go_to` starts both children again at
  another place, and a drop kills and waits for them. `standin` is the tests'
  ffmpeg, a shell script, so the gate needs none.
- `src/fetch.rs`: finds the yardr on this machine (`Machine`: the yard's
  `<home>/binary`, `~/.local/bin`, the PATH, the login shell), moves the copy
  an older footplate kept, and runs yardr's installer from yardr.dev; fetches
  `yardr doctor`-named programs by checksum; and asks the yardr its version,
  for the About card.
- `src/release.rs`: yardr's release key, and the check of a minisign
  signature against it, which `src/plugins.rs` holds a view's catalog to.
  Only debug builds can use a demo key. The words of a refusal are the
  caller's.
- `src/update.rs`: whether a newer footplate is out: the version yardr.dev's
  `latest.json` names, held to a release's form (`named`, `newer`), when to
  ask again (`due`), and what a check reaches outside with (`Checks`, in
  `Means::updates`, whose `by_itself` a debug build has off, so that no test
  and no shot asks the site). It downloads nothing.
- `src/setup.rs`: the first run as yardr's commands, with no window (args in,
  JSON out, PATH from doctor's data, never through a shell); the two that
  wait on the person, a harness's login (`Login`) and the yard's connect to
  its edge (`EdgeConnect`), each a child whose words come out of a channel
  and which ends when it is dropped; the agents in the order the
  first run lists them (`Doctor::here`, `missing`); and whom a new yard's
  operator is called after a login name (`operator_name`).
- `src/shot.rs` (debug builds only): scripted states against a fake yard for
  screenshots, named by `FOOTPLATE_SHOT`; the voice state stands a session
  against a fake `Live` as well, with no microphone or speaker opened.
- `src/fake.rs`: a yard for tests (socket or TCP, scripted JSON, tokens and
  pairing, plain, sealed or by a typed code's PAKE; no TLS) with `Router` in
  front of it as the edge, which keeps what crosses the pairing path and
  can rewrite it and answers a call body past 1 MiB 413 as the router does
  (`Yard::answer_parts` scripts a file's parts), a stand-in for PostHog's
  capture (`Posthog`), and, for
  tests and the voice shot, one for OpenAI's Live socket (`Live`: the
  server's side of a voice session as events in and out, held to the
  reference, not to the module that uses it, and able to resolve the audio
  otherwise than it was asked). `Yard::start()` is the
  socket's on unix and the TCP one's on Windows. A test's scripted `Line`
  answer is the yard's flows, stage files and prompts: where no answer to
  `PutDepotFlow` (`flow_write`) or `PutPrompt` is scripted the yard writes
  to them (`weighed`, the digest it was read at, a depot's first save that
  renames its flows and moves their digests, a number of the depot's own that
  gives way, a prompt no card can carry, the prior text shifted or the prior file named,
  a warning of an empty `## Ask`), so that the
  next read shows what was written; a test of a yard from before
  `PutPrompt` scripts its refusal as `no such method`.
  `Yard::repository` gives a depot the commits and files `DepotFile` reads
  and saves in; a depot given none has no such call. A save there compares
  the scripted flows with the files anew (`compare`), and a `PutDepotFlow` with
  neither a flow nor a text goes back (`go_back`).
  `Yard::screen` scripts the stream of a session's screen (`screen_frame`
  makes a line of it, `screen_says` sends one more, `cut_screens` drops those
  open), `Yard::refuse_screen` its refusal; one scripted neither way is a
  yard from before it.
  `Yard::code` scripts a code card's sign-in code, and `Yard::lose_code` the
  yard's refusal where it holds none;
  `Yard::hold` scripts a mapping card's held
  messages for the person it asks alone, and `Yard::deliver` and
  `Yard::prune` a hook event's stored body, base64 as Go writes bytes, or
  its being gone; a call nothing was scripted for says `no such method`, as
  the listener says to a caller that is not the operator.
- `src/fixtures/`: `shot-page.png`, the terminal screens, yardr's rows with
  their marks (`type-rows.json`, copied from its repository) and
  `page-cage.html`, the page cage proof's fixture.

## Where to start

- A new socket call: the call in `src/api.rs` with its row in
  `docs/yards.md`'s "It reads" or "It writes" (a test in `src/api.rs` asks for
  it, and for a call that only reads to be in `READS`, which is what a
  timeout on it says: a call not there may have run), its answers in
  `src/fake.rs`, the state it needs in `src/model.rs` (an `Effect` for what
  the window must do), its call site in `src/window/chrome.rs` (an arm of
  `Footplate::run_in`), the drawing in `src/window.rs` or a file of
  `src/window/`.
- A new view or pane: state in `src/model.rs`, drawing in `src/window.rs`
  or a file of `src/window/`; window chrome in `src/window/chrome.rs`. A
  pane's top row is under the macOS
  title bar's strip (`src/titlebar.rs`): a press on it drags the window, so
  a control there still clicks, and a text field or a drag of its own does
  not belong in the strip. What stands at the rail's edge begins with
  the strip's band (`ui::band`), so that nothing is under the traffic
  lights: the list's head is the band, and a pane that starts there (the
  settings' sheet) stands under an empty one.
- A first-run step: the command in `src/setup.rs`, the screen in
  `src/window/firstrun.rs`. A question before there is a yard: an `At` in
  `src/window/welcome.rs`, with its way back in `leave_question`.
- A setting: `src/settings.rs`, then where it takes effect.
- A voice rule: a plain function or a `Book` method in `src/voice.rs` with
  its test, and what the stand-in must say for it in `Live` (`src/fake.rs`).
  GPT-Live's events stay in that module; what is outside speaks of speech
  started, a request, an answer to speak and stop.
- Platform surface (badge, tray, notifications, Linux icon, whether the
  window shows, the Mac's unlock, title bar, log, voice's microphone and
  speaker): `src/dock.rs`, `src/tray.rs`, `src/notify.rs`,
  `src/taskbar.rs`, `src/shown.rs`, `src/unlock.rs`,
  `src/titlebar.rs`, `src/log.rs`, `src/audio.rs`; rules
  stay plain functions, system calls stay behind `cfg`. A test never writes
  the person's own log: `api::say` keeps in the file its test's thread was
  given (`tests::keep_in`), or none.
- Screenshots: states in `src/shot.rs`, taken by `scripts/shot-linux.sh`
  (capped at 4 CPUs and `CARGO_BUILD_JOBS=4`, overridden with `SHOT_CPUS`,
  so other builds can run beside it; `SHOT_IMAGE` names another Debian image
  than `debian:13`, such as `debian:sid`, whose WPE WebKit has WPEPlatform,
  started with bubblewrap and the docker profile it needs, in a build volume
  of its own); the states are named in `docs/building.md`. The X11 window's icon, which sway has no place for,
  is shot by `scripts/shot-x11.sh` (Xvfb and icewm's taskbar).
- Releases: `scripts/release.sh` builds and lists each archive, stopping at
  a yardr in one or at one over 25 MiB, which the site's host refuses as a
  file (`Cargo.toml`'s release profile strips the symbols to stay under it),
  `scripts/bundle-mac.sh` bundles, `scripts/release-stage`
  drives the yard's release flow. The Windows zip is not built there: the
  `release` job of `.github/workflows/windows.yml` builds it, and
  `scripts/release.sh` takes the zip of the run for `HEAD` with `gh`. A new
  file in the Linux archive is packed in `scripts/release.sh`, listed in
  `scripts/test-release.sh`, and added to yardr.dev's `scripts/sync-release`
  (another repository), which refuses a member it does not know; one in the
  Windows zip is zipped in the workflow, checked in `scripts/release.sh` and
  `scripts/test-release.sh`, and added to `sync-release` the same way.
  The AUR follows a release by itself: `.github/workflows/aur.yml` runs on
  its tag, bumps `packaging/arch/footplate-bin` to what yardr.dev's
  `latest.json` names and pushes both packages, committing nothing back
  here.
- Mac Lines view proof: `scripts/proof-view-mac.py` bundles Signalbox as
  `Render.app` and measures a test-key `.fpview`. Between those steps a
  person can run `scripts/sign-view-mac.sh`, which shares
  `scripts/codesign-retry.sh` and `scripts/notarize.sh` with the release.
  The commands are in `docs/building.md`, as is the install proof,
  `scripts/proof-view-install-mac.sh`.
- View builds: `.yardr/flows/type/view.flow` and `scripts/view-stage`
  build a named source commit for Apple silicon and Linux x86-64 in Docker.
  After signing and notarizing the Mac app, `pack --unsigned --linux` leaves
  both ZIPs and one catalog for mckean to sign on his laptop. Verify checks
  the signature and calls `finish` before checking the unpacked app.
  See `docs/building.md`, "Cutting a view with the yard".
- A bead's branch to a person's own machine and back: `scripts/hand-out`
  makes `yard/<bead>` at the base where the depot has none, moves one that
  nobody committed on (its head an ancestor of the base, and not the base) up
  to the base as it is then, in its worktree where git has it checked out and
  by its ref where not, once the remote has been looked at, pushes it to
  `HAND_REMOTE` (default `origin`) never forced, and notes the head and the
  commands that fetch and fast-forward it; `scripts/hand-back` fetches it again
  and takes it as a fast-forward only, in the branch's worktree where git has
  it checked out and by its ref where not, and fails on a head that is not one, on a dirty
  worktree and on a remote without the branch. Each is the cmd of an exec
  group and ends in the flow's `done` or `failed`, or holds the bead where it
  names neither, as `scripts/release-stage` does. `scripts/test-hand.sh`
  runs them against a bare remote and a stand-in yardr. The flow that uses
  them is `.yardr/flows/type/hand.flow` (type `hand`, its stage files in
  `.yardr/flows/type/hand/`; the card at `hand` answers done, to hand-back, or
  shelve, back to backlog, so that the next hand-out starts a branch with no
  commits of the person's from the base as it is then); the groups and routes
  are the yard's, not this repository's.
- A bead worked by a person on their own machine: `.yardr/flows/by-hand.flow`
  is a named flow a bead takes by a pin (`yardr bead update <id> --meta
  flow=by-hand`), its stage files in `.yardr/flows/by-hand/`. Its `work` is
  taken over MCP (`take_this_work`) and its `fetch` is yardr's
  `contrib/byhand/take-branch`; the groups and routes are the yard's.

## Conventions

- Rust modules open with `//!` comments describing their role. `///`
  comments are common on public types, fields and functions, and on private
  behavior that needs explanation; small helpers, trait methods and tests
  are not all documented. Comments explain why, in plain words; the code
  says what.
- Logic lives in plain functions tested on any system; what needs the
  OS sits behind `cfg(target_os)` in the same file. Keep that split:
  a new system call arrives with its rule beside it, tested.
- Errors are enums with person-facing `Display` (`api::Error`,
  `fetch::Refusal`); a refusal's message is shown, never parsed.
  `io::Error` passes through where the caller reports it.
- Names are plain nouns and verbs (`State`, `Drafts`, `wanted`,
  `keep`); files are one module each, `snake_case.rs`.
- Tests live in-file (`mod tests`), run with no yard, no network and
  no screen: the client against `src/fake.rs`, the window on gpui's
  test platform. Fixtures live in `src/fixtures/`. Shell tests are
  `scripts/test-*.sh`, run directly. The gate itself runs `scripts/test-gate.sh`,
  `scripts/test-view-stage.sh` and `scripts/test-shots.sh` (every
  `scripts/test-shot-*.sh`, side by side) on a full run, and the last two also
  for changes that skip cargo: the one for the view flow or its scripts, the
  other for the shot scripts, their `linux-container.sh` or their tests.
  Ignored tests needing the net or a real yardr say so where they are
  defined. A test probes no port of its machine that it did not open
  itself: the usual web view and sandbox origin are not asked in a test
  (`rail::reaches`), since the person's own may answer there, and Windows
  refuses a connection to a closed port only after two seconds, on the
  test's own thread. A view a test needs it
  stands up (`view_up`). One that is down it stands up as well
  (`view_down`): a listener that lets every connection go with no answer,
  which holds its port until `view_serve` has it answer there, since a
  port let go is free to any other test that asks for one. gpui-pre clears a
  frame's debug bounds on every frame (`Frame::clear`), so `!drawn` holds as
  soon as an element stops being drawn.
- Windows is remote only: it has no yard of its own, so the unix socket,
  file modes, symlinks, the shell stand-in for yardr and the Linux
  desktop's taskbar sit behind `cfg(unix)` (or the OS), and so do the tests
  that need them. A call that exists on unix alone arrives with its `cfg`
  and, where Windows would reach it, an arm that says so. A test that
  starts `Yard::start()` needs no gate: on Windows that yard is the TCP one
  and `client()` reaches either. A window test opens that yard as "this
  machine's" with `env_on` (the tests of `src/window.rs`), which keeps the
  socket where the yard has one and, where it has none, lists the yard at
  its address under the same name; `listed` does the same for the other
  yards of a list, and `Yard::at_listener()` is what a test asks to expect
  the one kind or the other. One that names the socket (`socket()` written
  out, `start_at`, a yard stopped and started again at its path), asserts
  what only the socket does (its request text, `is_remote()`), or checks
  what the window offers on one system alone, is `#[cfg(unix)]`, with the
  reason in a comment above the gate.
- Gate: `.yardr/test` (`cargo fmt --check`, `clippy -D warnings` on all
  targets of the debug profile and on the lib and bins of the release one,
  where what only debug builds and tests use is dead,
  `scripts/check-windows.sh`, `cargo test`, `cargo build`). When nothing
  compiled changed since `$YARDR_BASE` (else `origin/main`): nothing under
  `src/`, `assets/`, `vendor/gpui-pre-apple/` or `.cargo/`, none of
  `build.rs`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`,
  `.yardr/test`, `scripts/test-gate.sh` or `scripts/check-windows.sh`, no
  file named in `src/` or `build.rs` (a `*.md` file, or one under
  `.yardr/flows/` or `.yardr/roles/`, counts as named in `src/` only with
  `../` before it, as an include writes it: fixtures there hold such names as
  plain strings), and no deleted file, it prints a skip line and exits 0
  without seeding, running cargo or writing the cache (a missing base, git
  failure or empty diff runs in full). A pass ends by
  cleaning footplate out of the worktree's `target` (build again before you
  run a binary there), and the warm cache keeps the dependencies only.
  Landing runs the base copy of that script, not yours. It runs on a Mac;
  `check-windows.sh` is a `cargo check` for Windows, tests included, so a
  compile error there fails the gate, though nothing is linked, no test runs
  there and no warning is shown.
  `.github/workflows/windows.yml` runs `cargo build` and `cargo test` on
  Windows, and builds the release's Windows zip there;
  `.github/workflows/linux.yml` runs the two on Debian 13. Neither
  runs on a push: `docs/building.md` has the command that starts one and
  `.yardr/depot.md` says when a run is due.

## Do not touch

- Build output ignored by `.gitignore`: generated files, not source to edit.
- `Cargo.lock`: committed; cargo owns it, never hand-edit.
- `assets/*.png` and the `assets/footplate*.svg` they are rendered from:
  masters (see `docs/building.md` "The icon", `scripts/bundle-mac.sh`); new
  marks come from yardr's style guide, yardr-design.
- The `eyes` rule in `.yardr/depot.md` still applies: a change that
  shows reads the yardr design system first.
- A change that shows is read against docs/look.md's "How controls behave".
