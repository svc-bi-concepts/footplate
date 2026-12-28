# footplate

A native chat window onto a yardr yard (Rust, gpui). Product behaviour:
`README.md` is the front door (what it is, installing) and `docs/` the manual:
`docs/yards.md` (what it talks to, setting a yard up, starting it),
`docs/window.md` (the window, the settings, notifications), `docs/look.md`
(the palette, type scale, spacing and row and card patterns),
`docs/windows.md` (Windows) and `docs/building.md` (building, releasing, the
icon, the code). Design notes: `docs/design/`. The yard's side of the protocol
(`docs/api.md`, `docs/setup.md`, `docs/doctor.md`) lives in the yardr
repository, not here. `.yardr/depot.md` holds the yard's rules for builders.

Before changing what the window shows, and when reviewing such a change, read
`.claude/skills/footplate-screen/SKILL.md`.

## Layout

Top level: `src/` the program, `vendor/gpui-pre-apple/` the pinned Apple
renderer with BGRA surface support (see `vendor/README.md`), `build.rs` (the
Windows stack size and the Mac Lines Mach helper), `rust-toolchain.toml` (Rust
1.100.1, which gpui-pre needs), `scripts/` release, screenshot, hand-out/back
and shell-test helpers, `assets/` icons, the Linux polkit action and the Linux
desktop entry, `docs/` the manual, `docs/design/` the decision notes,
`.yardr/` the yard's gate and, in `security_paths`, the paths whose change
always has the security review, and `.github/` the Windows jobs (build and
test, which the gate does not try, and the release's Windows zip), the Linux
job (build and test, which the gate does not try either, or the Linux page
cage proof where a run asks) and the AUR's (`aur.yml`), `packaging/arch/` the
Arch packages (`footplate-bin` from a release, `footplate-git` from the newest
commit; its `README.md` says how they are bumped and published), `spikes/`
throwaway programs that try a provider or a dependency before the product
takes it, each its own cargo package and its own workspace, so that neither
the gate nor a release sees it: `spikes/voice-harness/` is the GPT-Live voice
session of `docs/design/2026-10-31-footplate-vqze-voice.md`, run by a person
with a key (its `RUN.md` has the command); it is deleted when `src/voice.rs`
and `src/audio.rs` take what it proved. `spikes/mac-frames/` is the Mac Lines
frame transport proof (footplate-607m). Its `RUN.md` describes the local gpui
patch, Signalbox checkout and measurements.

The window, its state and the yard:

- `src/main.rs`: opens the one window, owns the app lifecycle; draws nothing.
  It puts gpui-kit in (`theme::kit_init`), gives the application the kit's
  icons (`AppAssets`: `gpui_kit::assets::Assets`, which embeds only the kit's
  default set, behind `ExtraIcons`, the few footplate draws outside it;
  `every_icon_the_sources_name_loads` walks `src/` for each `IconName::` and
  fails on one that loads nothing), binds the keys, sets the first menus, and
  opens the window through the kit's `Root` (`gpui_kit::open_window`), over
  the `Footplate` view, where `place.rs` says. `--version` is answered before
  any of it, on Windows once it has attached to the prompt's console (a
  release has none of its own); the Windows build's smoke test runs it.
- `src/window.rs`: draws the window from the model; no protocol. It holds the
  `Footplate` view, its actions and key bindings (`bind_keys`), and its
  `Render`: first the `sync_*` steps, which bring what outlives a frame (the
  kit's fields, menus and dialogs, the conversation's list, a page's web view,
  the system's menus) in step with the model, then the one match that picks
  the place the window shows, which `layout.rs` draws. A field that is drawn
  no longer gives the window its keys, so that no key is lost. Window tests
  are at its foot and in `src/window/tests/`, a file for each part of the
  window. The rest is in `src/window/`. What every view is drawn with stands
  in `ui.rs`, `metrics.rs`, `words.rs` and `motion.rs`, and what every key and
  command goes through in `keys.rs`, `commands.rs`, `acts.rs` and `layer.rs`:
  - `src/window/access.rs`: People & Access, the Yard view's pages of who may
    reach the yard and what its agents may call: Teammates (`talk_teammates`,
    every user of `Users` joined to `Teammates` by name, `model::roster`),
    Grants (`talk_grants`) and Pair a Phone (`talk_pairing`: `pairing_form`,
    then `pairing_open`; `edge.rs`'s page stands in its place while the yard
    has no edge). `Footplate::show_people`
    is the one door to them,
    for a menu, a notification and a card's link: a page stands over the open
    row and leaves it as it was (`Model::show_people`, `people_pane`), and
    `sync_people` has it read again as it comes to show. What a grant allows,
    to whom, and the command that takes it back stand in every row, and no
    word of a column is cut: where the pane has no room the `columns` go under
    one another. A list that was never read and failed says why, not that it
    is empty (`Model::grants_unread`, `in_its_place`). An open pairing marks
    the rail's tile and the group's head (`phone_pairing`). What the buttons
    do is `asks.rs`'s, the Invite form `invite.rs`'s.
  - `src/window/acts.rs`: what each command of `commands.rs` does and whether
    it can now, said once for its key, its menu item and the window's own menu
    (`perform`, `can`). The root hears a command only while it can run
    (`listen`), which is what dims its item; the ones heard with the window
    behind another or its yard away are `EVERYWHERE`. `take_back` is ⌘Z: in
    the Yard view its last change of a group or a route, and everywhere else,
    People & Access with it, a standing toast's Undo, Build's last write where
    Build shows, or the last answer opened again. `undo_stands` names for the
    Edit menu what it would reverse, which that answer is not. A command of
    what is in view asks `layer.rs` whether something stands over it
    (`covered`, `card_in_view`). `sync_app_menus` tells the system the
    window's title and a Mac its menus, each only when it changed.
  - `src/window/add_yard.rs`: what is asked for a yard, as the kit's `Dialog`
    over the window (`yard_dialog`): adding one, and pairing this device with
    one of the list or signing in to it. `Adding` says which, and a `YardForm`
    its fields and its button; another name for a yard is typed in its own row
    of the settings (`in_dialog`). `open_add_yard` is every Add Yard…: the
    File menu's, the switcher's, the settings' and the away screen's; where
    the environment names the one yard it opens Settings' Yards, which says
    so. The ways to add one stand over the fields (`ways`; Windows has no yard
    of its own): a name and an address stay from one way to another, a code
    and a password never do, nor outlive the dialog (`leave_adding`).
    `ask_yard` is the one door to it, and `sync_adding` keeps the keys in it
    whatever opens under it and gives them back once it has shut. While a
    pairing or a sign-in is on its way, whatever else would ask for or change
    a yard brings its dialog back (`asking_again`, over
    `Footplate::yard_asking`). A press outside shuts nothing. What a pairing,
    a sign-in or a yard's removal came to is said where the person is by then:
    at the fields, in Settings' Yards, on the away screen or in the toast
    (`yard_came_to`). What the fields send is `yards.rs`'s.
  - `src/window/agents.rs`: the rail's Yard tile and the view it opens (the
    Agents view of the code, whose names and selectors keep the word), and the
    pieces its pages and the window's floats share. The view stands in the
    settings' place, the yard away or not (`agents_shown`, `toggle_agents`),
    as a list column (`agents_list`, with Routing's stages under their entry,
    `stage_row`) and the chosen entry's pane (`talk_agents`, `pane_body`,
    `pane_frame`); its entries are `yard.rs`'s. Tab walks the rows of a page
    and then the entries (`step_agents`, `walked_names`). A page that is left
    drops what its last act left, but an Edit panel or a route's with a change
    in it, or its save under way, waits for its page to be back (`leave_page`;
    `group_panel_shown` and `route_panel_shown` say whether it is in view).
    There it has the keys, and no row is walked to (`arrive_at`). It goes by
    itself, with a notice, where the yard has its group or route no more
    (`drop_lost_panels`, `let_group_edit_go`), and by no press while Go to… or
    a sheet stands over it (`over_panel`).

    A page is a table: `page_group` and `page_row` in a `RowState`, its
    columns' widths by `share_out`. One press walks to a row (`press_row`),
    and two open the edit of a group or a route.

    "Agent Groups" (`groups_page`) is a row for each group an agent runs in
    (`agent_group`: runner `herdr`, `AGENT_RUNNER`) that `Model::groups`
    holds, in the store's order, then a Crew section from `providers::crew`. A
    switch pauses or resumes its group at once (`pull_group`,
    `Effect::PutGroupLimit`: the limit alone over the one read, unweighed) and
    stands as pulled until the yard answers; a refusal or a lost answer puts
    it back and says why at the switch (`group_pulled`, `why_panel`), and
    reads the groups again where the call may have run (`model::answer_lost`).
    Edit… (`edit_panel`, a `GroupDraft` with the kit's controls in
    `GroupFields`) sends the changed keys alone (`group_edit`,
    `Client::put_group_settings`), held to what was read and weighed past an
    effort or a limit; its one undo (`undo_group_save`) goes once a Groups
    read differs (`drop_stale_undo`). `effort_levels` is a table of each
    harness kind's levels as yardr's harness files list them, which the yard
    does not send.

    "Routing" (`talk_routing`) is one of two pages. That of a depot is
    `routing.rs`'s. `routing_page` is one stage's yard-wide routes: those of
    `Model::routes` with no depot, whatever group they name (`routed`,
    `by_stage`, in the order of `stage_order`). A route is a row whose links
    say what the yard would do with a bead now (`route_band`, `link_mark`,
    `link_state` over the route's `now`, unread from a yard before it), and
    the head says who takes a plain task, and whether everyone's or the
    operator's alone (`plain_task`). A group named by a template
    (`by_template`) is each depot's own, of which the yard says nothing here.
    Its edits are `route_edit.rs`'s.

    The floats: a ⋯ (`dots_control`) and a right press (`menu_on_right_press`)
    open the same kit `PopupMenu` from one list of `MenuEntry`
    (`open_menu_spec`, `sync_menus`, `menu_at_layer`); `confirm_popover` asks
    before what cannot be undone (its act is off while the `Question` is
    `held`, and the question stands), `why_panel` says what did not go,
    `edit_shell` frames an edit. Each hangs from its control's bounds of the
    last frame (`PanelSpots`) by `kit_hang` and the ones beside it, inside the
    window and, but for the rail's usage panel, under a Mac's traffic lights.
    `sync_dialogs` stands About, Feedback and what is asked for a yard
    (`add_yard.rs`) as the kit's `Dialog`. What an entry says and counts, and
    how its rows stand in a width, are plain functions of the reads.
  - `src/window/app_menu.rs`: the window's own menu, on the systems with no
    menu bar: a button at the rail's top (F10), and under it the rows a Mac
    has in its bar, from the same table. A pick gives the keys back to what
    had them and then calls `perform`.
  - `src/window/arrivals.rs`: Lines: its list (`list_timetable`), and what
    stands beside it: All Yards (`talk_all_yards`, `Selected::AllYards`: the
    beads under way of every yard the window follows, read from the models it
    holds, or why it has none, `yard_beads`; a press opens the bead in its own
    yard, `open_in_yard` in `elsewhere.rs`; it stands with several yards alone,
    `Model::set_several`, and stays open as a yard is switched,
    `keep_all_yards`), All Depots with its panel of tracks (`talk_arrivals`,
    the code's Overview), the Arrivals board (`departures_board`), a depot
    (`talk_flow`), a flow (`talk_flow_list`: the head's List and Board
    segmented and Edit Line, which opens Build, the first two views, and
    Build's head, `build_line`), and the beads that travel with no flow
    (`talk_no_line`). `depots_head` has the list's + (`depots_plus` in
    `depots.rs`), and a depot's page New Line… in its head (`more_line_button`
    in `build/newline.rs`). What All Depots shows is the filter's
    (`model::OverviewFilter`, `sync_lines_picker`). The List's stage groups
    fold under a press (`Model::stage_folded`), the completed ones folded at
    first (`Model::expanded_landings`); both are carried through a yard left
    and found, and never written to disk. The open depot and its flows stand
    on one ground (`depot_group`): the flows `Model::tree_flows` gives a row
    of their own, then Quiet Lines (`quiet_flows_row`), the fold of those with
    no bead, which the keys pass while it is shut (`Model::flow_stops`). A
    press on a bead of a flow opens the sidebar (`inspector.rs`).
  - `src/window/ask.rs`: the words and keys of an ask's card: its heads and
    counts (`section_head`, and `fold_head`, which folds its rows), its acts,
    and the texts a run holds (`run_texts`: each of `run.files` under its
    name).
  - `src/window/assign.rs`: Assign…, for beads that travel with no flow: the
    form (`AssignForm`, the kit's `Dialog`, stood by `sync_dialogs`, its keys
    and lists by `sync_assign`) that puts them on a line of a depot. A row of
    `talk_no_line` opens it for its bead, and that page's head and All Depots'
    foot for all of them (`assign_button`, `assigns_beads`). `Onto` is where the
    form as it stands would put them: a line of the depot (`line_for` picks the
    one of their type first), a new one (made by `newline.rs`'s `make_line`), or
    on a yard at an address a depot to be made. New Depot… has `depots/form.rs`'s
    dialog stand over this one, and `assign_depot_made` goes on with the depot.
    `put` writes it off the window's thread, each bead read right before
    (`Yardr::bead_now`, `give_bead`, `put_bead_at`), with the type
    `model::assign_type` says it needs, and stops at the first refusal, over
    which the form stands with the beads that are left. There is no Undo: yardr
    takes no bead out of a depot. A yard at an address has
    `model::AssignAsked`'s words in the yardmaster's line.
  - `src/window/asks.rs`: an ask's card and what it does. `decision_card_in`
    draws the card in one order wherever it stands: in Decide's pane, in a
    conversation, under a mail of Yard Notices or on its bead's page
    (`InlineCard`, `inline_decision_card`; `inline_scroll` says what scrolls
    it there). In all but the first each card has fields and keys of its own
    (`Model::inline_cards`, `sync_inline_fields`), F6 walks from one to the
    next (`step_inline`), and a card stands on while its bead or its mail is
    read again (`Model::card_reading`). A decided one is `talk_decided`'s. The
    same file has the decided history (a page at a time, a row for more), and
    what the buttons of `access.rs`'s pages do (`remove_teammate`,
    `open_phone_pairing`, `close_phone_pairing`).

    What the cards do (answer, note, approve, give, decline, put aside) is one
    write at a time: `Model::sending` says it is with the yard (`Out`) or that
    its call got no answer (`Unsure`, the yard may have taken it), by ask and
    with the `Write` it is, so the card says so, in no word of failure, and
    takes no second write of any kind. `write_failed_in` starts that wait or
    says the yard's refusal, on the card and, where that is not in view, in
    the toast; `Model::settle_writes` ends it from each whole queue read
    (`settled_in`) and `Model::settle_notes` from each bead read, since a note
    leaves the ask open. A give's value is kept in the secret field and
    `secret_typed` alone (`give_kept`), never in the line, and leaving the
    card forgets it. So does the ask as it wants another name or source than
    the value was typed for (`Footplate::secret_wants`), which its card says
    (`VALUE_CHANGED`), and as it takes none any more by another's doing
    (`secret_open`), which the toast says (`VALUE_GONE`). The rest of a value
    that was being typed then goes nowhere until it pauses (`cut_secret`,
    `typing_on`). So does one whose field is gone between two letters, on the
    card of an ask that was put aside and is open again (`reads_only` until
    the queue is read; `VALUE_BROKEN`), since those letters would act on the
    card, and the value be given without them; and
    where such a card goes nothing else has the keys, so that no value stands
    in a mail (`src/window/tests/open_again.rs`). Under a sheet none comes back to
    the field (`takes_value_back`, `VALUE_UNSEEN`). While its unlock is asked
    for, the field is for the last value, the one that is typed anew then, and
    the others are kept (`secret_at`).

    What is typed stays with the ask it was typed on, whatever opens, answers
    or refuses meanwhile: the open card's words in the line, the others' in
    `Footplate::ask_words`, an inline card's in its own field (`ask_turned` in
    `chrome.rs`, `keep_inline_words`, `InlineCard::has_words`). The words of a
    Put Aside, and of a refused or unsure write, come back to their ask, in its
    yard by the name that has now (`words_back`, over `written_in` in
    `yards.rs`), the latter until the yard is known to have taken them
    (`taken_in`, `words_gone`). Where the ask was dealt with elsewhere as they
    were typed, a toast says that they are kept with it and leads there
    (`words_left`, quiet about a write of this window's own that is not
    settled, `Model::unsettled`). The toast says so later (`kept_words_said`,
    one ask at a time) of an ask that `settled` finds dealt with another way
    (`Model::take_elsewhere`), and of the ones that were on the screen as their
    yard was left or opened anew (`asks_on_screen`), but not of one put aside
    from here (`put_aside_here`). Those of a yard that does not show wait in
    `Footplate::typed_on`, by its name, until it shows and the notice it had is
    gone (`sync_typed_on`). A decided card has a field for them once another
    pick stands or some are there (`words_want_pick`, `Model::unchanged`), and
    one that takes none shows them under "Not sent"; its boxes stand as the
    answer does (`Model::ticks`).

    A decline begun is the model's to keep (`Model::declines`;
    `Footplate::declining` is the open card's), so no view ends it. While it
    waits for its words nothing else of the card goes, and the ask's card in a
    letter or on a page has only the way back to it (`inline_declining`). What
    a system unlock lets by is weighed again as it is passed, whichever card
    or yard is open: it goes nowhere where the ask is being declined, has
    another write out or is open no more (`turned_from`), or was put aside
    since the press (`put_aside_since`). A decline that is begun, and any
    write of the ask but a note, ends an unlock of it whose prompt stands
    (`let_unlock_go`, over `Footplate::unlocks`): the prompt is closed
    (`unlock::Prompt::close`), its late answer is nobody's even once the
    decline was left, and the card approves by a press of its own at once. An
    ask has one prompt at a time, for the last press (`unlock_then`, over
    `unlocks_of`), and a prompt goes as well (`drop_changed_unlocks`, at each
    frame and as one is passed) once its ask says another thing than it was
    asked for, or something else of what comes of it (`seen::Weighed`: the
    card says so, or the toast where that is not in view, `shows_card`, and a
    secret's value is back in its field unless it was for another name), once
    another option, none or other words stand on its card (`answer_on`, which
    tells that from a card that is not known yet) or a file was put on it,
    once another value is typed in a secret's field or Esc leaves it, once an
    ask that was open at the press is open no more, or one that was put aside
    is dealt with (the toast says so, `ASK_GONE`, and not which of the two it
    was, since an event's read brings no history), and with a yard that is
    followed no more or was opened anew (`unlock_cut_off`; one taken from the
    list has words of its own, `forget_unlocks`). Nothing is sent then.
    `Footplate::test_prompt` lets a test hold that prompt
    (`src/window/tests/declines.rs`, `read_first.rs`, `unlock_ends.rs`).

    A press never answers the card that opened under it. A card that opened by
    itself, as the yard took the one before it, takes no answer for
    `Means::card_hold`, nor while a sentence is still typed, and the key that
    is down does nothing until it is let go (`card_turns`, `card_held`,
    `typing_on`, `hold_key` in `go_to.rs`). A card the person opened answers
    at once (`card_opened`), but one opened in the place of its own list,
    whose double click would answer it. A run is approved by its key, its
    button and its number's field alike only once its command was read, and
    shows it first until then: `seen.rs` has that one rule for every place a
    card stands in.

    What a card weighs is drawn by `consequence_line`, and so is a grant's in
    `access.rs`. A run ask's block is its command, its help line and each file
    it carries behind one tap. The commands the yard runs after its own
    (`follows`) stand in `follows_block`; the approval or pick sends how many
    it drew at the press (`follows_drawn`) as `shown`. A mapping card's held
    messages (`IdentityHeldPayloads`) and the hook deliveries its pick
    released (`HookPayload`) stand in `outside_block`: a stranger's words, for
    the operator's window alone, drawn verbatim and never as Markdown, headed
    as outside text, folded past 12 lines, with `outside_lines` for a read
    that is on its way, gone or refused. A code card (an open ask with
    `shows_code`, a harness's device sign-in) draws `code_lines` from
    `Model::login_code` as the frame is built and keeps the code nowhere else;
    `Copy` reads it again when pressed.
  - `src/window/bead.rs`: one bead's views and the conversation. `talk_bead`
    draws a bead beside a row, in `inspector.rs`'s sidebar, or as a page of
    its own where it was opened from elsewhere than a flow or Work: its title
    (`bead_title`), its asks (`bead_asks`), its body and its notes, newest
    first (`bead_body`). The page has the way back to where it was opened from
    (`Model::bead_opened_from`, over the model's `bead_opener`). It and the
    bead that `inspector.rs` draws whole answer their open asks where they
    stand and have `waiting.rs`'s moves. The sidebar has neither, and an ask
    opens in Decide, as a secret, an identity and a sign-in code do from the
    page too (`model::inline_option_ask`). `expanded_body` is what a card in
    Decide says of its bead.

    `talk_conversation` draws a conversation in a `Thread`: the pane, or the
    yardmaster's column beside Build, the same conversation with the same
    composer (`composer_words`, `rail_on`). Its mail is gpui's `list`
    (`Footplate::mail`, a `ListState`), whose items are the line above the
    oldest mail and then the conversation's rows (`MailRows`), made by
    `mail_item` for the rows in view alone, so that what a frame costs does
    not grow with the mail the window holds (footplate-0v97). The yard row's
    notices stay a div with a `ScrollHandle` (`Footplate::conversation`).

    The person's own letter grows from the composer into its place as it is
    sent (`rise`, on `Entry::rising`). `crew_line`, at the end of the last row,
    says `Working` with the seconds since footplate first saw it, or that the
    member is blocked (`Model::crew_line`; `sync_crew_line` in `chrome.rs`
    keeps the view at the foot for it), and ends with what the member did last
    (`Footplate::crew_act`, a `CrewAct` of `state.rs`, asked by `ask_crew_act`,
    `Client::session_action`). Reply, in `letter_actions` and the letter's
    menu, stands where `Footplate::answerable` says: it names the letter in the
    conversation's draft (`draft::Answering`), `answering_line` draws it over
    the box, and `send` posts to `Target::Reply` (`ReplyMail`), never files
    alone. What did not go comes back with its letter (`unsent`), but not from
    a yard from before the call (`Model::reply_unserved`).

    The composer has one button (`composer_button`: voice, send or stop); the
    voice session it starts is here too (`toggle_voice`, `voice_told`), its
    rules in `src/voice.rs`. A picture opens full size (`image_layer`) with a
    Save, which its right press offers as well (`open_picture_menu`);
    `save_picture` and `save_file` (the bytes asked of the yard by
    `Client::blob`) write through `src/save.rs`, off the window's thread. An
    MP4's row has Play (`open_file`: the same save, then `Means::open` on the
    copy, kept by hash in `Footplate::copies` as a `rail.rs` `SavedCopy`, and only
    under a name `save::is_mp4` takes). A
    page's or a file's row has Save in every state of the web view. A mail's
    files (`mail_file`) ask nothing of the web view, since it serves them only
    to a browser signed in as the person: Open there is `open_file` too, for a
    type and a name `save::opens` takes together and bytes `save::holds` finds
    to be of that type; any other has Save alone. A mail's pictures are
    `picture_tile`'s, equal squares in one wrapping row; a note's and an ask's
    are `picture`'s.
  - `src/window/build.rs`: Build, a flow's pane under Edit Line
    (`Model::flow_view`, `FlowView`, `set_flow_view`; Exit Edit Mode and Esc
    lead back to the List as it stood, `build_return`): the depot's line as a
    vertical track of round stages, read through `Line` as the context drawer reads it
    (`Model::read_build_line`, and `Model::reread_line` after a write and on
    each event of a flow, for the depot `line_depot` names). What is said of
    the outcomes and who works a stage are the model's plain functions
    (`build_routes`, `build_works`), the measures `metrics.rs`'s; this file
    draws them and holds what a press does. `flow_build` is the view: the
    track, which scrolls by itself (`build_vertical`, `build_stage_row`,
    `build_scroll`), and beside it the picked stage's panel (`build_panel`,
    its facts by `build_facts`), or that as a page in the track's place where
    the pane has not the room (`build_page`), with the texts it reads folded at
    eight lines (`build_read`). What stands open as Build opens is
    `sync_build_opening`'s: what was picked, else the first stage with a bead
    at work. Ask Yardmaster (`toggle_build_chat`, alt-y) opens the
    yardmaster's conversation as a column, or in Crew with what was open in the
    draft where a column has no room (`build_takes_context`). An Edit on a
    stage file or a prompt opens `stagefile.rs`'s editor in a sheet
    (`build_sheet`, `build_prompt_sheet`, in `build_layer`), and what a stage
    file's save left stands under its read here too (`build_restore`,
    `repo_restore`;
    `build_panel_is_of` says whether the open panel has it). The sheet of an
    editor with no place of its own left, a crew member's prompt among them,
    is drawn over any flow (`editor_unplaced`, asked by `build_editor_stands`
    in `layer.rs` too).

    The line stays in view while it is read again, and nothing is written from
    it until that read is there (`line_held`, `line_stale`); a read that
    failed says so over it with Try Again (`line_failed_row`). What is open
    stays with what was typed in it while the line is read, and goes only with
    its stage or its flow (`build_forms_follow`). `yardr flow set` puts a
    whole flow over whatever stands, so `flow_now` reads the flow right before
    each write and its Undo, and one that changed since is not written over.

    How the operator changes a flow is `flow_changes`'s. Where the yard
    takes one whole (v0.26.0, known by `LineFlow::digest`,
    `line_draft::saves_whole`) its stages, roles and texts wait as a draft for
    one save (`LineChanges::Draft`, `build/draft.rs`), on any machine and
    wherever the flow comes from. What stands below is for a yard from before
    it, and for what no flow says: who works a stage, a script's command, a
    depot's new line, a line's name and its delete, which go by
    `line_changes`. On
    this machine it is written at once, by the switch's yardr, with no mail and
    no card (`LineChanges::Here`, `build_writes`, `station_cli`). A yard at an
    address takes no such write: the same forms put `model::LineAsked`'s words
    in the yardmaster's line, unsent (`LineChanges::Asked`, `ask_for_line`),
    and their button says so (`line_act`), but for how a group runs, which
    `runs.rs` writes there too;
    the save of a stage file or a prompt is `stagefile.rs`'s, with its review
    and its gate. `build_set_flow` puts a flow (`setup::Yardr::set_flow`),
    reads the line again and keeps the one undo (`Footplate::build_undo`),
    which the toast
    and ⌘Z offer until the line no longer stands as that write left it
    (`drop_stale_build_undo`, `undo_holds`); the Undo of a rename takes the
    panel back to the old name (`build_pick_back`). × (`build_delete_button`)
    sends incoming moves through done or the first exit (`without_stage`) and
    leaves the file, the route and the group; where a stage cannot go it says
    why (`build_delete_held`).

    A text of the panel is also given by a Markdown file, chosen or dropped
    (`build/fromfile.rs`), and a group with no prompt its first one
    (`build/prompt.rs`), both through `stagefile.rs`'s editor.

    The five forms are files of their own. Each stays as it was typed, its
    fields off, until the yard answers, and a refusal is said in it, or in the
    toast where it shows no longer or half of the change was made
    (`write_station`, `station_answered` in `add.rs`). Out of view, in another
    flow or another place, each waits, through a look at the List too, and has no key
    (`station_form_shown`,
    `build_rename_shown`, `build_cmd_shown`, `new_line_form`). The panel has
    one form at a time, and so one Save: one with nothing typed in it shuts
    for another, and one with something typed keeps its place and has the keys
    (`build_form_waits`, `build_form_typed`, `build_worker_alone`), as does
    one that is with the yard, since no form opens then (`line_held`).
    - `src/window/build/add.rs`: the "+" between two stages: the form that has
      the panel's place (`BuildPlus`, `build_naming`), the ready-made stages (`ReadyStages`) and what an Add
      writes (`Addition::apply`): the group, one route for each depot that has
      none for the stage, and the flow last, stopping at the first refusal and
      naming what stays. It reads the flow before the first of these, and
      again before `set_flow` where one was made. Its undo restores the flow
      before it removes the routes this Add made (`AddedStation::route_ids`);
      the group stays. The Group list is `worker_choices` (agents, people,
      commands, each with its note, `worker_choice`), and New Group… beside it
      asks for a group in rows that are filled in (`WorkerFields`, its name by
      `free_name`, its agents by `new_agents.rs`). Another group's arguments
      are never taken over: they may hold tokens and must never reach `group
      add` on the command line.
    - `src/window/build/draft.rs`: the changes of a line that wait for one
      save, over `src/line_draft.rs`: the row under the line's name
      (`draft_row`), the sheet over Build (`LineSheet`, a `SheetFor`; it has
      `Layer::LineSource`'s place among the layers) and what a Save writes
      (`LineSave`): on this machine a new stage's group and routes first, taken
      back at a refusal, then `Client::put_depot_flow`, then a renamed stage's
      routes. For a yard at an address the yardmaster is asked for the groups
      and routes once the line stands. The drafts are the model's
      (`Model::draft`), laid over each read of the line (`lay_drafts`), so what
      every view reads of a flow has them on it, and `flow_as_read` is the
      yard's own. A save with no answer is settled by the next read.
    - `src/window/build/repo.rs`: how the yard's flow stands to the depot's
      repository, over `src/line_repo.rs`: the row that says so
      (`repo_gap_line`), Apply's list of files, each opened in
      `stagefile.rs`'s editor with the yard's text proposed, or the bead in its
      place, and the ways back (`GoBack`), in `draft.rs`'s sheet.
    - `src/window/build/role.rs`: the Role, At once and Pace of a stage
      (`BuildRole`, kept by `sync_role`), each a `Step` of the draft; its rules
      for some beads are counted and kept.
    - `src/window/build/command.rs`: a script stage's command changed from
      its panel (`BuildCmd`, held by `model::build_cmd_held`). Save writes
      the group's `cmd` (`setup::Yardr::set_command`, since
      `PutGroupSettings` takes none) once the depot's `Line`, read again,
      still names the command the editor stands over (`write`), and its undo
      (`model::CommandRestore`, `build_undo_cmd`) writes the old one back
      under the same check.
    - `src/window/build/fromfile.rs`: From File… and a drop on the panel.
      `FileFor` says which text a file is for (the stage's instructions, or
      with a group its prompt), `read_markdown` takes or refuses it (kind,
      size, UTF-8, control characters, blank), and `take_files` opens the
      editor at its review (`propose_stage_file`, `propose_prompt` in
      `stagefile.rs`; a repository's file is read first, `RepoOpening`'s
      `proposed`). A refusal stands at its text (`build_file_said`).
    - `src/window/build/prompt.rs`: a group's first prompt (`adds_prompts`),
      which `PutPrompt` refuses. The editor over none is
      `StageEdit::adds_prompt`, and its Save, past the gate, is
      `add_prompt_in`: the line is read again, `setup::Yardr::add_prompt`
      writes the file in the yard's home as the yard names its own and points
      the group at it. Its undo (`model::PromptRestore`, `build_undo_prompt`)
      unsets it while the group still names that file.
    - `src/window/build/newline.rs`: a new line for a depot (`BuildNewLine`),
      in the track's place, on the page of a depot with no flow (`talk_flow`)
      or, where no depot has one, in All Depots' (`talk_arrivals`, both
      over `first_line_button`), or over the lines of a depot that has some
      (`more_line_button`), held to the row it was opened over. The ways in
      are New Line…, the last row of Build's flow picker (`sync_flow_picker`),
      a command of the File menu (`new_line_depot`) and the button of those
      pages, and a depot with no flow in the depot picker
      (`build_depot_choices`); none while another write is out
      (`offers_new_line`). A bead type in it (`Wanted::kind`) points those
      beads alone at the new flow, beside the depot's own. What it covers
      waits under it and is not in view (`station_form_shown`,
      `build_rename_shown`, `build_editor_stands`). `make_line` reads
      `Yardr::flows` again (`flow set` replaces a flow of the name), writes
      `model::smallest_flow_json` or `Yardr::store_flow`'s copy with its stage
      files, and points the depot last (`Yardr::point_depot`); a refusal takes
      the flow back out. For a yard at an address the flows are the ones its
      depots follow (`followed_flows`), and one that takes a flow whole
      makes the line itself where the depot, or the bead type, has none
      (`far_line`, `make_far_line`, in one `PutDepotFlow` under the name
      `given` says; no undo). Its undo (`model::LineRestore`, whose `previous` is
      `Yardr::depot_pointer`; `unmake_line`) points the depot back and removes
      the flow, but not one that reads otherwise than it was made
      (`LineRestore::text`; one that was not read then has no Undo), and
      `Model::open_line` opens either flow, or the page the form stood on,
      once the flows are read again (`open_line_in`), unless the person went
      elsewhere meanwhile (`stands_still`, over a `Stood`: the yard's own
      event may have moved the row, which is no going elsewhere, and
      `Footplate::overview_opened` tells it from the person's own).
    - `src/window/build/delete.rs`: a depot's line taken away and brought back
      (`build_delete_line`, `undo_delete_line`), by the ⋯ of its card and its
      head (`line_dots`, over `line_menu`, whose key `line_menu_key` makes), a
      right press on the card (`line_pressed`) and the File menu
      (`line_to_delete`). What holds it is `model::line_delete_held`, asked as
      it is pressed and again of the flows read right before the write
      (`delete_line`), since yardr takes a depot's own line from under its
      beads. A flow that others follow (`model::line_shared`) is not removed.
      Its undo (`model::LineGone`, `bring_line_back`) sets the flow from the
      text it had and points the depot back; yardr leaves the stage files on
      disk.
    - `src/window/build/rename.rs`: a stage renamed from the panel's heading
      (`BuildRename`, held at the field by `Model::build_rename_held`): the
      flow, its stage file and its routes (`Renaming::apply`, which reads all
      three anew and writes nothing where the flow or a route changed), and
      the way back (`unrename`, refused by `moved_since` where a route it
      moved was changed or removed). Discuss is here too
      (`build_discuss_stage`): it opens the yardmaster's line with the stage's
      file named and the lines selected in it quoted.

      The line itself is renamed by the same `BuildRename`, whose pick names no
      stage then (`BuildPick::line`, `is_line`), in Build's head (`build_name`),
      from a line's menu and the File menu (`line_to_rename`,
      `build_rename_line_in`). yardr has no such command, so `rename_line`
      writes the flow under the new name with its stage files, points every
      depot there and removes the old one last, and puts all back at a refusal;
      a linked yard's intake on the old name refuses it first, which yardr does
      not check. Its undo (`model::LineNamed`) is the same rename back. The
      yard tells of it before the write has answered: `Model::follow_rename`
      has the open flow go on under its new name, and `build_line_follows` the
      panel's pick.
    - `src/window/build/runs.rs`: how the group of an agents' stage runs, its
      harness, model and limit (`RunsEdit`, a part of `WorkerEdit`, so that
      they share a Save's answer, Cancel and Esc; `runs_changed`). What is
      `Picked` stands over the group as it is read. Save and Undo are one
      `Yardr::set_group` of the changed keys (`plan`), held to the group read
      right before (`write`), and for a yard at an address one
      `PutGroupSettings` (`By::Yard`, `put`), which takes no harness, so that
      it is no list there; `also_works` names the group's other stages. A
      group with arguments keeps its harness (`harnesses`), since `group set`
      would start the other one with them. Its undo is `model::GroupRestore`.
    - `src/window/build/worker.rs`: who works a stage that is there
      (`WorkerEdit`, over the `WorkerFields` Add's form has; `sync_worker`
      keeps it while its stage is out of view, and drops it with another stage
      picked). Save checks the route plan again (`plan`), sets the depot's
      routes by ID and adds depot overrides for defaults, never a default
      itself, and rolls back in reverse order at a refusal. Its undo
      (`restore`) puts the first groups back and removes the overrides it
      added; a new group stays.
  - `src/window/chrome.rs`: the shell the views stand in, and what answers the
    yard and the person. The shell: the rail (`rail`, one tile lit at most,
    `lit`), the list column (`column_of`, `list_body`, `row_shell`, the shell
    of every list row; `list_building` is the yardmaster's conversation in its
    place while Build is open), the settings (`talk_settings`, a section list
    and its pane), the drawers and the toast. A row opened from elsewhere is
    brought in view (`select`, `row_in_view`; `show_row`, for one asked for
    from outside the view that is up, a notification or the search box, first
    leaves what would cover it), and one that is pressed leaves
    the list where it stands (`row_pressed`). `read_failed` is what stands
    where a read failed, with Try Again, and `fault_line` a refusal at what it
    is of.

    The yard: `told` takes in what it says; `Footplate::run_in` performs the
    `Effect`s the model asks for, each a call by the yard's client, its answer
    to that yard's model wherever that yard is by then. `leave_yard` holds the
    open yard aside with where it stood and what was typed for it (comments on
    its pages in `kept_page_drafts` and a changed editor in `kept_edits` among
    it), and shuts what is of it alone (a session's screen, a picture, the
    drawers); `arrive` shows the next one as it was left. A yard opened anew
    (`reopen_anew`: signed in to or paired again, or tried again) is read into
    a new model, which takes over what was chosen on its cards and the writes
    that got no answer alone (`kept_picks`, beside `kept_words`;
    `Model::take_over`; `src/window/tests/opened_anew.rs`). What is kept by a
    yard's name goes with it in `rename_yard` and `forget_yard`.
    `change` and `change_in` apply a change of the model to the view;
    `sync_mail` tells the conversation's list what its rows are (a splice of
    what changed, or a reset for another conversation), and `keep_place`,
    `reach_top` and `jump` move it. A view that stands in the list is counted
    in what the list measures: rows are measured as they come into view and a
    view and more beyond it (`MAIL_OVERDRAW`), so a place is exact over the
    ground the view has covered.

    `sync_room` tells the model at each frame whether the window has room for
    the column beside Build (`Model::set_room`, `Model::beside`), and keeps
    where the context drawer stands (`Footplate::context_room`). Where that is
    a page the pane is not drawn, so the window has the keys of its line or
    card meanwhile (`sync_page_keys`). `Model::thread` is the conversation the
    window shows, the open row's or that column's: everything that reads,
    marks read, types in or sends to "the open conversation" goes through it
    (`line_row` is the row the line's draft belongs to).

    Esc is one table, `leave_step` over a `LeaveState`: one press leaves one
    thing that is in view (a yard's new name before the settings it is typed
    in, `LeaveStep::YardRename`; an edit's review for its text,
    `LeaveStep::Review`; Build for the flow's list, `LeaveStep::LineEdit`, with
    the forms begun in it kept), and never drops the text typed in an editor, which is
    Cancel's to drop. A toast (`notice_toast`) keeps clear of what a
    person acts on: a row of buttons is drawn through `clear_of_toast`, and a
    foot that stays in view is wrapped in `foot_clear`. Where there is room it
    is lifted over a command to approve and over the link at its card's head as
    well (`past_toast`, `toast_place`), the command first. A fault waits for Esc
    or Close; a success goes after its `ToastTimer`, and its act (`NoticeAct`)
    is done by `perform_notice_act`. The yard log's own notices are
    `YardNotice`. Whatever opens over the settings calls `drop_removals`, so
    that no Remove… is asked under it. What a start did not start is
    `switch_troubles`, said in the status row, or over the window while the
    yard reconnects, until it is started again or the yard answers
    (`troubles_healed`, which leaves what Start at Login's services were
    refused). Stop (`stop_yard`) opens the Yard view (`go_to_stop`, which
    notes in `stop_from` what stood open) and asks yardr first, and its
    question comes only where the person is still at the view's Stop by then,
    or has done nothing since (`ask_at_stop`, `stays_at_stop`): else nothing
    is stopped, and `StopLetGo` is the line under Stop that says so until it
    was seen (`sync_stop_let_go`).
  - `src/window/commands.rs`: the window's commands in one table, `TABLE`:
    each one's title, its place in the menus, its key and which systems show
    it. The Mac's menu bar and Dock menu (`menu_bar`, `gpui_menus`, `dock`),
    the window's own menu, the shortcuts sheet (`everywhere`) and a control's
    tooltip (`tip`) are read off it, so nothing else states a command's title
    or key but the views' own keys in `keys.rs`. A command stands there once
    its act does; a bound action that no list of keys names is in `UNLISTED`,
    with why.
  - `src/window/context.rs`: the context drawer: a stage's (the beads at it,
    its instructions, the serving group and the group's prompt, opened from a
    pressed station by `open_station`, on the beads where there are any) or a
    crew member's (the role, the prime, opened from the conversation head's
    Context button). It stands beside the list and the pane, in the list's
    room, or as a page of its own, by `metrics::context_room`, and never over
    the pane it explains. It reads the depot's line through `Line`
    (`Model::open_context`), as Build does, but for the Beads tab, which is
    the board's (`board_stage`, `station_beads` in `arrivals.rs`) and stands
    for every window. Its Instructions, Prompt and Role tabs
    draw `stagefile.rs`'s editor in the text's place, its Group tab
    `line.rs`'s Served-by picker, and its foot Copy Path and Edit… with what
    an edit does (`edit_note`). `context_shows` says whether the drawer has
    what is edited in view: on its tab, with its stage, group or member still
    in the line. `open_crew_context` reads the line of the depot whose editor
    stands over the member's prompt, and else the first depot's, since the
    crew's prompts read the same from any. A crew drawer's Prime tab is not
    the line's: it lists the yard's `Prime` answer for its member
    (`Model::prime_read_for`), asked for when the drawer opens, on the socket
    alone (a yard at an address says the prime is read on the yard's machine,
    and is not asked), so it stands with the line unread or refused.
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
    idle since it was made.
  - `src/window/decide.rs`: Decide's column and pane. The column
    (`decide_column`) has a row for each ask and parked bead, under Waiting
    for You, Will Take Their Default, Ran Out, Parked and Done, and a group
    stands only while it holds something. The rows and their order are the model's:
    `Model::decide_cards` orders beads by their newest ask and each bead's
    asks in yard order, then parked beads newest first. An open ask that names
    a default is no wait (`model::waits_on_person`): it stands soonest first
    after the waits, has no lamp and counts in no badge;
    `Model::taken_by_default` is what the yard took of them. A general card
    (`Run.general`) is good for an hour from its `since` (`model::run_ends`);
    `Model::run_outs` takes which ran out, at each read of the queue and by the
    window's own timer (`schedule_run_outs`), since the yard sends no event.
    One that ran out waits on nobody either, approves nothing and has Ask Again
    (`ask_again`, a decline in fixed words) where Approve stood. A row's dot is
    unread, kept per yard in the settings (`is_new`, `seen_with`).

    The pane (`talk_decide`) draws only the picked card, from its top
    (`open_band`; `asks.rs` draws the card itself), or with none open an empty
    state: only a question that waits opens by itself (`Model::first_wait`),
    and ↓ opens the column's first card (`Model::stepped_card`). Where asks wait
    in other yards that state names them and leads on (`nothing_open`, over
    `elsewhere.rs`). A card taller than the
    pane keeps its answer row pinned at the foot, with why the yard refused it
    (`decide_foot`, `pinned_foot`, `pinned_refusal`, `recheck_foot`), but
    where that would leave the card less than four lines to be read in
    (`foot_crowds`): its own row is brought into view as it is needed then
    (`show_answer_row`, `card_foot_in_view`), as the moves of a bead's page
    are (`recheck_page`). The line that is typed on a card stays in view, on
    one that stands in place too (`keep_caret`): it is followed as the keys
    move the caret, not the pointer, and where something but the person's own
    scrolling pushed it out (`Caret::leads_to`). Nothing that arrives moves a
    conversation while the card in it that has the keys, or has them back from
    what stands over it (`inline_held`), is in view (`card_holds` in
    `asks.rs`), since a field that is not drawn takes no letter; where its
    mail is read again, or the window is lower, the card is looked for again
    (`keep_card`; `src/window/tests/held.rs`). A run's row, pinned or its own,
    leads to a command that was not read instead of approving, and so does the
    key (`seen.rs`). `open_card` and `DecideCard::selected` keep each ask of a
    bead distinct. Under an ask's card stand what the work is and what
    happened to it (`band_activity`). A parked card has its line only once a
    note is asked for (`i`) or needed (`noting_move`); its moves are
    `waiting.rs`'s. The Put Aside and Answered lists have a key context of
    their own (`decide_history_list`), since the last waiting card may still
    be selected under them; a row there opens `Selected::Decided`. A card the
    yard took (`Model::taken`) offers Change… (`Model::open_change`), or on a
    closed bead `model::DEFAULT_STANDS`; a refused pick on an ask with a
    default reads it again (`Model::write_refused`).
  - `src/window/new_agents.rs`: how the agents of a group that is to be made
    run (`NewAgents`): harness, model, # Agents, permissions and prompt, as
    rows that Build's forms and the Agent Groups page's dialog share (`rows`,
    `At` says whose they are), begun at a group's that is there or the first
    harness that is ready, and read as what `group add` is told (`Wanted`,
    `options`). The permissions are the harness's own, by `yardr harness show`
    (`Footplate::read_permissions`, `setup::permissions`: the unattended one
    first), since `group add` adds none by itself and a group with none stops
    at every prompt; a yard at an address is not asked.
  - `src/window/new_group.rs`: New Group… of the Agent Groups page, as the
    kit's `Dialog` (`GroupForm`, stood by `sync_dialogs` in `agents.rs`, its
    keys by `sync_new_group`): a name over `new_agents.rs`'s rows. It is made
    by `depot_cli`, the switch's yardr as the operator, so for a yard of this
    machine alone (`makes_groups`); a yard at an address has Ask Yardmaster…
    in its place, with `model::GROUP_WANTED` in the line. A name a group has
    is refused before `group add`, which would put the new one in its place
    whole (`make_group`); what yardr refuses stands in the form, or in the
    toast once it was shut (`group_made`).
  - `src/window/depot.rs`: the settings of the depot open in Lines, read and
    never written, as a panel beside its page (`depot_drawer`, `toggle_depot`,
    Alt+D). What it is registered as is `setup::Yardr::depot_now`'s, so for
    the operator of a yard of this machine alone; where its lines come from is
    the board's. The panel's own keys are in `depot_keys`.
  - `src/window/depots.rs`: the Yard view's Depots page (`Footplate::depots`,
    a `Depots`): for a yard of this machine a row for each depot as `yardr
    depot list` has it, with the flow the yard tells of it. Every command goes
    through `depot_cli`, the switch's yardr as the operator, and through
    `on_yardr`, off the window's thread, its answer dropped where another yard
    was opened since. `sync_depots` reads the list as the page comes to show
    and once each time `Model::depots_told` moves on (the yard's `depot_*`
    events, and a yard found again); a write of the window's own has it read
    again (`reread_depots`). Remove… asks by `confirm_popover`; a refusal
    stands at the row (`depot_failed`), or in the toast where the page is not
    in view. One save can come back (`DepotUndo`, by the toast or ⌘Z), until
    the list no longer reads as it left the depot (`drop_stale_depot_undo`). A
    yard at an address serves no call that changes a depot: `far_depots` lists
    what `Flows` tells, and Ask Yardmaster… puts `model::DEPOT_WANTED` in its
    line, for the person to send. Lines has the same Add Depot… and the same
    ask, at the head of its list (`depots_plus`, `lines_listed`): the form
    stands over Lines, and `depot_added` opens the new depot there, unless the
    person went elsewhere meanwhile.
    - `src/window/depots/form.rs`: what is asked for a depot, as the kit's
      `Dialog` (`DepotForm`, stood by `sync_dialogs` in `agents.rs`, its keys
      by `sync_depot_form`): a folder, a clone or an edit (`Way`). What it
      writes are plain functions over a `Yardr`, run off the window's thread:
      `make` (the list is read right before, since `depot add` replaces a
      depot of the name whole; then `init_depot` where a harness is picked,
      whose failure leaves the depot standing and is said), `save` (nothing
      over a depot that is no longer as it was read; the record, then the
      pointer) and `put_back`. Shutting it recalls nothing that is on its way.
  - `src/window/edge.rs`: "Use It From Your Phone" (`talk_phone`), setup's last
    step, and what Pair a Phone (`Selected::Pairing`) shows in place of
    `access.rs`'s `talk_pairing` while `Model::phone_steps`: that is set where
    `Model::edge_offered` (a phone can be paired,
    the last `yardr edge status`, which `yards.rs` reads with the switch, said
    the yard is not connected, and the yard has no address of its own), and
    stays once the yard is connected until the row is opened again. Its parts
    (`part`, `finished` once done) are the account, the connect, the app with
    the stores' QRs (`STORES`), the pairing and start at login (`set_login`);
    what was done there beyond what the yard says is `Footplate::phone` (a
    `PhoneSteps`), forgotten with the page by `sync_phone`. Not Now, Done and
    Esc go to the yardmaster (`leave_phone`). `connect_edge` starts
    `setup::EdgeConnect`, held in `Footplate::edge_connect` (an
    `EdgeConnecting`) and dropped, which ends the yardr that waits, by Stop,
    Esc, `sync_phone` once the page is gone, and `switch_reset`;
    `edge_said` takes what it says and opens the page the yard is approved on.
  - `src/window/elsewhere.rs`: what stands in another yard. The asks that wait
    for the person there: `waits_elsewhere` counts them from the models the
    window holds, asking no yard, in the order of the list from the open yard
    on and round, without one that is not reached; `waits_words` says them in
    Decide's empty pane, and `next_waiting` (`NextWaiting`, ⌘J) goes there. And
    the bead that this yard sent to another: `FlowBead::is_away` tells it by its
    worker, `Model::away_words` names the yard from the `peer` of its group
    ("At another yard" where the groups are not read), and every row and head
    that names who works a bead goes through `Model::worked_by` or `who_words`
    in `words.rs`. `away_block` stands at the head of `inspector.rs`'s bead and
    of `bead.rs`'s page: when that yard was heard from, the way (`way`,
    `trail`) and Open There (`open_there`, alt-t), where that yard is in the
    list and has said what it calls the bead (`away_to`). What it draws is a
    `Stay`, read by `sync_away` with `setup::Yardr::bead_out` (`yardr bead
    show`), so for the operator of a yard of this machine alone: as the bead
    comes to show, as `Model::yards_told` moves on (the yard's `peer_*` events)
    and each minute. `open_in_yard` is the one way to a bead of another yard,
    the switcher's search's too.
  - `src/window/feedback.rs`: the Feedback form as the kit's `Dialog` (stood
    by `sync_dialogs` in `agents.rs`, the keys kept in it by `sync_feedback`),
    opened from the menus and the settings; what it sends is
    `src/feedback.rs`'s.
  - `src/window/find_yard.rs`: the switcher's search and order, for a list of
    `SEARCH_FROM` yards or more (`Finder`, with a key context of its own, where
    every letter is the field's and Tab steps the orders; `stand_finder` as the
    list opens, `sync_finder` lets it go with it). What a yard is found and
    ordered by (`Facts`) is read from the models the window holds, open or
    `held` (`model_of`: `Model::beads_told`, `working`, `last_heard`), and
    nothing is asked of a yard. `machines` says where each yard is, by its
    address and by the word its name ends in, since no call tells it.
    `Footplate::switching` is the place in the rows that show, and a row found
    by a bead opens on it (`open_found`). The rows are made as the list opens,
    at each letter and with another order, and stand still meanwhile. The order
    is `Settings::yard_order`; a yard's `cmd+1` to `cmd+9` go by the settings'
    list whatever it is. The rules are plain functions, tested with no screen.
  - `src/window/firstrun.rs`: the first run, "Set Up a Yard Here", which fills
    the window one step at a time (`Step`, `steps`: a machine that needs no
    terminal line has no such step); the step of what the machine needs asks
    which agent the person has (`which`, over doctor's `known_as`), and the
    last leads on to `edge.rs`'s page where the yard has no edge. Each step is a command of the yardr on
    this machine, made through `src/setup.rs`. Finish Later leaves it, and the
    away screen's Continue Setup goes on with it (`set_up_here`,
    `continues_setup` in `chrome.rs`). It also holds `Means`: every door from
    the window to the system (the browser, the clock, the web view, voice, the
    tray, the title strip, motion, where the window opens, `SystemAct`), which
    a test's window has shut or a stand-in behind. A new call to the system
    goes through it.
  - `src/window/go_to.rs`: Go to…: one field over the window, and under it
    every place there is to go (`places_to_go`: the rail's places, the asks,
    the crew, the lines' flows, the other yards, the Yard view's pages and the
    settings' sections), as they were when it opened. What is typed narrows
    and orders them (`matching`, `rank`: plain functions). A row does what a
    press elsewhere does and nothing of its own (`go_to`): an ask's opens its
    card and answers nothing. The sheet shuts when what it stood over is left
    (`sync_go_to`), gives the keys back to what had them, and opens over
    nothing that asks for an answer (`can` in `acts.rs`). `hold_key` is here:
    a key that did its work is dead until it is let go (`key_released`), since
    a system repeats a held key and the next one would answer what opened
    under it.
  - `src/window/group_prompt.rs`: a group's prompt edited from the Agent
    Groups page: Edit Prompt… in a row's ⋯ menu (`edit_group_prompt`), or in
    the group's Edit panel, which keeps what was changed in it and stands
    again after (`edit_panel_prompt`). `stagefile.rs`'s editor stands in a
    sheet over the pane (`group_prompt_sheet`), with Discuss
    (`prompt_discuss_words`), and the yardmaster's conversation in the list's
    place (`group_prompt_column`), as it does beside Build, with its cards
    answered there (`group_prompt_talks`, over which `talk_covered` in
    `chrome.rs` says that no sheet covers it); mail from it carries
    `group_prompt_on`. A prompt is read through a depot's `Line`:
    `prompt_depots` lists the depots whose routes name the group, and
    `sync_group_prompt`, at each frame's start, has the model read one after
    another (`Model::open_assist`; `close_assist` gives the line back to Build
    and the drawer), opens the editor over the first that names the prompt,
    and lets go once the editor has shut. With text typed it waits for its
    page to be back instead. While it stands every letter is text, but where a
    card beside it has the keys, and Esc shuts it only with nothing typed.
    `group_prompt_opened` says whether an editor is the one opened here,
    whatever page is open.
  - `src/window/home.rs`: Work, a sheet over the open row
    (`Footplate::home_open`, `Sheet::Work`): the beads that are worked, that
    wait for a seat and that landed in the last 24 hours, across the depots
    (`home_page`), from the yard's `Flows`. A row opens the sidebar. The
    compact rows (`compact_bead_row`, `bead_identity`, `bead_lines`) and the
    track (`work_track`) are shared with the drawers. The sample yard of the
    Work and Lines shots is here too (`sample_flows`, debug builds only).
  - `src/window/inspector.rs`: a bead beside the page it was opened from, and
    over the whole pane: a toolbar and a head that stay in view, and three
    tabs, Description, Activity and Details, each with a scroll of its own.
    The sidebar's width is dragged and kept (`Settings::bead_width`);
    `open_line_bead` opens a bead whole from a stage's drawer and
    `return_to_line` goes back with the drawer and the scroll as they were.
    The keys (`inspector_keys`, listed in `keys::BEAD_KEYS`) are no bindings:
    the window hears them first, under no layer but Work, and on a Mac not
    while a field has the focus, where they type a letter.
  - `src/window/invite.rs`: the Teammates page's Invite form (`n` or the
    head's Invite…), floating from its button by `agents.rs`'s `kit_hang`
    (`Footplate::invite`, an `InviteDraft`, over the `invite_name` and
    `invite_email` fields): name, address, role and a member's crew-talk, then
    the invite card's own sentences, which `InviteTeammate` with `preview`
    answers once the form stands still for `PREVIEW_PAUSE` (`preview_invite`,
    `send_preview`; an older answer is dropped by its count), or the card's
    refusal. Review… (`review_invite`) files the card and opens it in Decide
    once the queue holds it (`Model::invite_filed`, `invite_card_in`), as a
    Providers step's card is opened.
  - `src/window/keys.rs`: the contexts the window's key bindings answer in
    (`KEYS_CONTEXT` is the shortcuts sheet's, with Esc and `?` alone); `key`,
    which builds a `KeyBinding` whose keys may say `secondary` (re-exported by
    `src/window.rs` for `src/main.rs`); `extra`, the keys of the menus'
    commands, which are bound first; `spell`, the one place a key is spelled
    for a person, by system; and `rows`, each view's own keys for the
    shortcuts sheet. The bindings are held to a ledger
    (`src/window/tests/ledger.rs`): a key a person has is not taken away, and
    a painted page keeps its own from one bound everywhere (`NoAction` in
    `PAGE_WEB_CONTEXT`).
  - `src/window/layer.rs`: what stands over the panes, or in their place, and
    has the keys, in one table (`Layer`, `layers_standing`), the nearest to
    the person first, as Esc leaves them. A key answers what is in view and
    nothing under it, so what stands over anything is asked here
    (`layer_over`, `stands`). `acts_rest` has the root's acts rest under a
    layer they are not of, ahead of the window's listeners (a card beside
    Build or a group's prompt keeps its keys while its conversation has the
    focus, `talk_answers`); `layer_context` is the one context a layer's keys
    answer in, but for such a card's; and a field that kept the focus under
    Keyboard Shortcuts, the usage panel or the question before a stop takes no
    key (`field_rests`, asked of every key first by `hold_fields`). A drawer
    beside a pane and the toast are no layers.
  - `src/window/layout.rs`: what stands in the window, a function for each
    place (`main_place`, `settings_place`, `yard_place`, `pages_place`,
    `away_place`, `first_run_place`, `stop_place`), each giving its elements
    from left to right with the rail first, but for the first run, which fills
    the window; `key_context`, the context the keys answer in: that of a card
    beside a group's prompt which has them, else the layer's own (`layer.rs`),
    else by the place and where the focus is, the first arm that holds;
    `keys_held`, which stands for a field that is not drawn for a while and
    comes back, so that what is typed meanwhile is no card's key; and
    `layers`, what stands over the place, the later over the earlier. The
    dialogs stand in a layer of the kit's.
  - `src/window/line.rs`: what the drawer files by mail. The
    Served-by picker (`line_served`) names the stage's rule, its scope and
    filters first, and each group with what works it (`serve_label`); a pick
    only marks (`Footplate::line_served_marks`), and Send mails the route card
    of a depot's own rule, the set-aside of a yard-wide one, or a route card
    for a stage no rule serves (`file_served_pick`, with
    `model::line_route_mail` and its neighbours composing each).
    `file_line_mail` sends it; the hand-off and the yardmaster's answer stand
    as `LineFiled` (`line_filed_row`, `filed_said`, `line_hears`). No approval
    is drawn here: every approval is Decide's. Each filing carries the `on`
    line of the drawer (`context_on` in `context.rs`). The debug build's shot
    posing of Build and of the drawer's stage file review is here too
    (`shot_line_window`, `shot_line_edit`, `shot_build_changes`).
  - `src/window/mend.rs`: what is put right by a button where the window names
    the command for it (`Mend`): a crew member started, the web view started, the
    browser let in to it,
    a grant taken back, mail to a linked yard let through. On this machine
    `setup::Yardr::mend` runs that command as the operator; a yard at an
    address has its yardmaster asked, or the command alone where it cannot be.
    `Mend::of` reads the model's command, so a new one there gets its button
    here.
  - `src/window/metrics.rs`: the window's measures: fixed sizes in pixels,
    sizes the words set in rems, and the plain functions that say what a width
    holds: whether the list stands (`list_shown`), where a context drawer does
    (`context_room`), a table on one line (`ledger_fits`), a flow's head
    (`flow_head_fits`), a letter's acts beside its words
    (`letter_trail_fits`), the width of Build's track beside the panel, or that
    there is no room for both (`build_rail`), and the yardmaster's column
    (`build_column`, `build_column_fits`, `build_pane`, `build_floor`). A view that gives way in a narrow window asks one of these.
    What the conversation's list measures beyond its view is `MAIL_OVERDRAW`
    and `MAIL_NEAR_TOP`. The window's floor is `WINDOW_MIN` by `WINDOW_MIN_H`,
    and each place must hold at it.
  - `src/window/motion.rs`: what enters with motion: a popover, a sheet, a
    drawer (`spec`, `enter`). Nothing moves on leaving, nothing a person does
    waits for it, and with the system's word for less motion a float is there
    on its first frame. `watch_front` follows the window to the front and
    behind another, for the colours of `theme::Front`.
  - `src/window/pages.rs`: the Pages sheet (`Footplate::pages`, a `Pages`;
    `pages_shown`, `toggle_pages`), one of four sheets, with Work, the
    settings and the Yard view (`sheet_open`, `shut_sheets`): the list of `Client::pages`
    newest first (`newest_first`), and the page shown beside it, read by
    `Client::page` as the window's user, so that a page not theirs reads as
    missing. A page's `versions` are its notes with files and its `comments`
    its notes with none; the note box sends `AddNote` (`send_comment`), or
    `CommentPage` where a slide or frame of the shown file (`BlobRef::anchors`)
    is chosen in "Comment on" (the kit Select kept by `sync_comment_on`, whose
    choice is of one page's one version, and whose open list,
    `Pages::choosing`, is a layer over a native page; a comment's place is
    `BeadNote::on`, said by `on_words`). What is typed in the box is the shown
    page's own (`sync_page_draft`; `page_drafts` is all of them, for a yard
    that is left). While it stands
    the yard's events read the list and the page again (`pages_hear`, at most
    once in `READ_INTERVAL`), and the page being read stays shown.

    What draws a kept page here is `Engine` (`engine_here`, asked through
    `Means::web`): a Mac on `webview::PROVED_WEBKIT` or Windows on
    `webview::PROVED_WEBVIEW2` (`windows_engine`), a native view; Linux by
    `linux_held` over `src/wpe.rs`'s read and `proving_held` over
    `wpe::proof_here`, painted by `painted.rs`; else `Held`, whose words the
    pane says. Where one draws, `page_drawn` has the head with the versions
    (`head_versions`), the page (`page_web`), and the foot (`page_foot`: the
    comments and the version's files folded, the note box). The view is a
    `Drawn` in `Pages::web`, keyed by the page, its version note and the file
    hash (`ViewKey`), so equal bytes in another version still start a fresh
    view and a dropped view's events are not heard. `sync_page_view` keeps it
    in step at each frame: it takes away a page that is not shown, reads the
    bytes, places the view, and hides a native one under any layer
    (`page_layer`), since it stands over all gpui draws. An address the page
    asked to open waits in the head until `webview::ask_ready`; `open_asked`
    is the one call that opens it. Any press gpui sees gives the keys back
    (`page_keys_back`), and a page that stopped is drawn again by
    `reload_page`.

    Elsewhere the versions stand as rows (`page_versions`), and a page opens
    in the browser only where `open_gate` lets it: the web view's `/health`
    `view.as` (`api::Address::view_as`, asked by `ask_view_as`) is the
    window's own user; else Open is disabled with the line that says why
    (`held_back`, `no_fallback`). The rules are plain functions tested with no
    screen.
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
  - `src/window/panel.rs`: the reading pane's column, day breaks and rows
    (`reading_column`, `day_break`, `reading_row`), and the panel's heads,
    tracks and cards.
  - `src/window/place.rs`: where the window opens: at a size that fits the
    display at first (`opening`), then in the frame it was left in
    (`restore`), which a `Keeper` writes to the settings once the window has
    stood still. The rules are plain functions over the displays' rectangles;
    `here` hands them this machine's.
  - `src/window/plugin_settings.rs`: Settings → Plugins (`Manager`): what is
    installed, what the catalog or a file offers, and the acts on each,
    through `src/plugins.rs`. It refreshes the rail after a change.
  - `src/window/providers.rs`: the Yard view's Providers page: a row for each
    provider that a group or crew member burns (`blocks`), its name and plan,
    its usage windows, its harnesses, who burns it, its ⋯ and its switch
    (`ledger_row`), with what needs the person whole under it (`cause_row`)
    and the step that mends it, Try Again for an agent that listed no models;
    then the kinds not in use that the yard can bring in (`offer_words`) and
    one line for those it cannot (`idle_line`). `ledger_layout` says whether a
    row stands on one line or stacks. A need no provider's row shows is a row
    of its own.
    `usage_cell` has a block for each login of a provider that has several
    (`login_named`), and under its windows how old they are once they are
    (`is_old`, `old_line`).

    What a row's acts reach is `band_acts` (`BandActs`), which the drawing,
    the menu and the keys share. The switch turns a kind off or on at once,
    with no card (`pull_provider`, `ProviderStep::{Off, On}`), stands as
    pulled until the yard answers, and says a refusal by `why_panel`; Remove
    sign-in asks first (`confirm_remove`) and is weighed. Install and Sign In
    file a card (`step_control`, `Model::provider_step`), which opens in
    Decide (`step_card_in` in `chrome.rs`). `provider_label` is the one place
    a provider word is shown, by its maker. The rows, words and lamps are
    plain functions of the reads, tested with no screen.
  - `src/window/rail.rs`: the images a mail names, the web view's probes
    (`Probe`, `reaches`, `acts_as`), and what leaves the window: the calls
    that post a draft or a note (`post`, `post_note`). `post` carries the `on`
    line of the composer it was written in (`Footplate::rail_on`, in
    `bead.rs`: `Crew`, or where the conversation is the column beside Build
    `build_on`, and beside a group's prompt `group_prompt_on`), and the
    voice's spoken request carries none.
  - `src/window/renderer.rs`: a Lines view's worker, its bounded lines-v1 pipe
    and its frame checks. `src/window/line_view.rs` shares Lines' depot and
    flow selection, projects the data for a view and draws the pane and its
    hit targets. On the Mac, `src/view_surface.rs` and `src/view_surface.c`
    own the one-name bootstrap handoff and the optional three-slot IOSurface
    ring. Each frame returns its slot on last CoreVideo release, including
    gpui's scene and Metal command. The `lines-flow` shot serves a bead for
    each wagon. See `docs/line-views.md`.
  - `src/window/route_edit.rs`: Routing's edits, each written at once by
    `PutRoute` with `weighed` (no card, no unlock: the panel is the gate).
    Edit Links… and New Route… float `route_panel` (a `RouteDraft` of
    `LinkDraft`s, with New Route…'s `RouteFilters`), and Delete Route… asks by
    `confirm_popover`, naming the route by what it takes (`delete_question`).
    Save sends `route_call`'s `set` held to the chain read or `add`, Delete
    `delete_call`'s `rm`. A refusal stays at the panel's foot, or for a delete
    or an undo at the route's row (`route_fault`), or in a line of its own
    where the route has no row (`route_failed_line`). The answer stands in the
    model (`Model::route_put_read`), and one undo is kept
    (`Footplate::agents_route_saved`), which ⌘Z makes once by `undo_call` and
    which a Routes read that differs drops (`drop_stale_route_undo`). One
    panel stands at a time: with a change in it, another route's Edit Links…
    and New Route… lead back to it (`waiting_route_shown`). It goes by itself
    as a group's does (`let_route_edit_go`). The chain read and written
    (`chain_of`, `route_of`), the calls and the undo are plain functions,
    tested with no screen; the shot poses are `shot_route_edit`.
  - `src/window/routing.rs`: Routing by depot, line and stage, which writes
    nothing. `RoutingAt` is what is picked in the list under the entry
    (`routing_rows`), a yard-wide stage or a depot; `routing_words` and
    `depot_words` are the counts, one wording for the entry and the heads. A
    depot's page (`depot_page`) is a table for each of its lines
    (`depot_lines`), a row for each stage (`depot_stage`, a `StageRow` whose
    key is `<type>/<stage>`). What serves a stage is `Served`, read from the
    depot's `Line` by route id and never matched here: the order, the links
    and what they would do now are `Routes`', and where `Line` has not
    answered `Served::Unread` gives no verdict. The model reads that `Line`
    for the depot that shows alone, since it carries every prompt
    (`Model::read_routing_line`, asked by `sync_routing` where
    `routing_line_wanted`; an event that may have changed it counts
    `routing_moved` on, and `routes_alone` lets go of the texts).
    `routing_state` says why there are no rows, each state its own way. A
    press on a stage opens it in Lines (`open_routed_stage`), and
    `FromRouting` is the way back (`back_to_routing`), by the button in the
    drawer's head (`routing_back`) or Esc (`LeaveStep::ToRouting`). The depot
    and the stage walked to stand as another yard is shown
    (`leave_yards_page`).
  - `src/window/screen.rs`: one session's screen in the window's main area
    (`screen_pane`, which `src/window.rs`'s `render` stands in the place of
    whatever pane was there, beside the list that stood with it), drawn like
    the terminal (monospace, dark in both looks, the styling as printed).
    Opened by `open_screen`, shut by `shut_screen` (the close button, Esc in
    `leave`), which gives the focus back, and by whatever chooses another row
    or view (`shut_sheets`, `sheet_changed` and the steps of a list set
    `screen_open` to none). `covered` is `sheet_open` or an open screen: what
    asks whether the row's pane is in view asks it (whether the row's mail is
    marked read asks `row_covered`). The yard's stream is asked for first
    (`ask_screen_next`, `Client::screen_stream`): a thread reads it (`follow`) into
    a bounded channel, `Live` holds it and ends it when dropped, `src/grid.rs`
    keeps its cells, and `Pace` says when its lines come too late, where
    another is asked for. Where the stream does not open the pane is read by
    `SessionScreen`, which `src/ansi.rs` parses, and again `READ_AGAIN` later,
    by the wait `ScreenOpen` holds, so that shutting the screen ends it. `Ask`
    is how it is asked for next and `Standing` what the head says of it
    (`LIVE`, `READ`, `NOT_UPDATING`, `ENDED`). A window that cannot be seen
    holds no stream and makes no read (`screen_out_of_view`, `screen_in_view`).
    The open and every
    Refresh (`read_screen`) stand the lines at the pane's bottom, where the
    agent's input line is (`screen_scroll`); the open stands them at the left
    edge too. What comes after keeps the reader's place. A screen wider than the
    pane scrolls sideways: the
    lines are a `flex_none` item of a flex scroll, so gpui measures their
    width.
  - `src/window/search.rs`: the search box (`Footplate::search`, a `Search`;
    `SearchYard` on `secondary-shift-f`, since `secondary-k` is `go_to.rs`'s,
    an application action, and the rail's `search_tile`): the kit's `Command`
    in its `Dialog`, drawn by `search_dialog` through `agents.rs`'s
    `sync_dialogs`, its rows and lines told to it by `sync_search` at each
    frame. The yard is asked by `Client::search` `SEARCH_PAUSE` after the words
    last changed (`search_typed`, `send_search`), or at once by Enter
    (`search_enter`, which opens the first row of that answer); an `Ask` names
    the box and its count, so that an older answer, or one to a box shut since,
    is dropped (`search_answered`). `Depth` is how far it looks, by the last
    row (`Row::Further`). `open_found` shuts the box and the sheets and opens a
    row's place, where `Model::has_place` says this window has one.
    `search_again` asks once more when the yard is back. The kit's `Cancel` and
    `Confirm` are taken by `capture_action`, ahead of the Command's own. A box
    that is shut leaves what it held to its dialog's builder (`leave_search`),
    which draws it while it fades and drops it with the last frame, as the
    About card and the Feedback form do (`agents.rs`'s `leave_dialog`,
    `state.rs`'s `Left`; the view has a `Weak` to it, `dialog_left`). What is
    typed goes in no log. The rows, the lines and the words marked in a name
    are plain functions (`groups`, `found_lines`, `marks`), tested with no
    screen.
  - `src/window/seen.rs`: whether what a run card's approval runs was read,
    one rule for Decide, a conversation, a bead's page and Yard Notices. A
    command is read once its own first line, not what its block says over it,
    and after that its end were in view, each in two frames one after the
    other (`Read::takes`), with nothing over them: no sheet or menu
    (`hides_panes` in `acts.rs`), no pinned foot, no toast (`sight`), which
    stands clear of a command where there is room (`toast_place` in
    `chrome.rs`). One frame is not enough, since a window that was resized, or
    whose text was, paints one at the old place before its list stands where
    it belongs. `measured` counts it as the block is painted and not as it is
    laid out, since the list lays its rows out twice in the frame in which F6
    leads to a card. What was read is kept by card and words
    (`Footplate::commands_read`, `card_key`, `approval_text`): read in one
    place it is approved in every other, and with other words it is read again
    (`command_turned`). `command_unread` puts Show Command in Approve's place,
    `recheck_commands` draws again where that turns, and `show_unread` is what
    every approval asks first: it leads to the start and then by pages
    (`command_step`), takes a toast away from the command's column, and says
    whether it did. As Show Command turns to Approve, by a page or by the
    wheel, the card's approval alone waits for a moment of its own
    (`command_turned`, `approval_waits`): a message, a decline or a page key
    was not meant for it. `approve_act` in `ask.rs` draws both in one room,
    since a row that wrapped as the one turned to the other would put the
    pinned foot over the end that was in view a frame ago. `Weighed` is what a
    prompt of the system's unlock was asked for.
  - `src/window/shellcards.rs`: the yard's switches under the Yard view's
    Agents & You (`yard_switches_group`): Shell cards, General cards and
    Upgrade notices, a row for each of `model::YARD_SWITCHES` (`YardSwitch`:
    its key, name and sentence, the values that mean on and off, the yard's
    default, and whether on asks first), for the operator's window alone and
    not while the yard is away (`yard_switches_shown`), standing as
    `Model::switch_offered` says. A key the yard did not tell
    (`Model::switch_told`) stands at its default on a yard of this machine; on
    a far yard it has no row, but for Shell cards, whose row is read-only then.
    Off goes at once by `Client::set_switch` with no `weighed`, and so does
    Upgrade notices' on; on of the other two opens `confirm_popover`
    (`Footplate::yard_switch_confirm`, the key), and only its Turn On sends
    `SetSwitch` with `weighed`. A refusal is `Model::switch_said` under the
    row, a yard from before the call `model::yard_switch_refusal`'s words.
  - `src/window/shortcuts.rs`: the Keyboard Shortcuts sheet (`keys_layer`):
    the keys of the view that shows, from `keys.rs`, beside the ones that
    answer everywhere, from `commands.rs`, with the key hints' switch at its
    foot.
  - `src/window/stagefile.rs`: a stage file or a prompt edited in place: one
    editor (`stage_editor`), drawn in the context drawer's tabs
    (`stage_file_editor`, `prompt_editor`) and in the sheets of Build and the
    Agent Groups page (`file_sheet`, `prompt_sheet`). `EditAt` says what
    it is over (a stage file, a flow's own file, a prompt, or a depot's own
    role file) and what
    differs with it: the button's word, the name the gate takes back, whether
    there is a gate. One stands at a time (`Footplate::stage_edit`, a
    `StageEdit`), and an Edit elsewhere never drops text typed in it. With
    text typed it is kept with its yard where another is opened (`edit_of`
    finds it in either place), and a save answered meanwhile is told of in
    that yard's toast (`save_answered_away`). The same role file at another
    commit is the same editor. One whose flow is gone from the line goes on to
    the flow of the same bead type (`stage_editor_follows`); one with no place
    left, its flow, group, crew member or depot being gone (`editor_unplaced`,
    `depot_gone`), is held as moved, and Build draws it. The editor has two
    steps (`StageStep`): the text, then Review…, with the change line by line
    (`model::line_diff`, drawn by `change_box`), what the save weighs, and the
    button that saves.

    A stage file is drafted with the yardmaster from Build's sheet: Ask
    Yardmaster (`ask_stage_draft`) puts `model::stage_draft_words` in its line,
    unsent, with the text in a fenced block whose word names the stage. A mail
    of the yardmaster's with such a block (`model::stage_drafts`) has Review
    Change… under it (`stage_drafts_of` in `bead.rs`), and `open_stage_draft`
    opens its flow in Build. `sync_stage_proposal`, at each frame, waits for the
    line and a repository's file, then puts the text in the editor at its
    review; one typed there that the conversation does not hold
    (`Model::holds_draft`) is not replaced.

    A save (`confirm_stage_edit`) passes the weighty gate: the system's unlock
    (`Footplate::unlock_then`) or, where there is none, the stage's, the
    flow's, the group's or the crew member's name typed back. Then it writes
    `PutStageFile` or `PutPrompt`, `weighed`, over the digest that was read. A
    text that moved since holds the save (`stage_edit_moved`), and a
    file's waits while the line is read again (`stage_save_waits`), since
    where it is written goes by the flow as it is now; a refusal or no
    answer leaves the text typed, with why, and no mail goes in its place.
    After it the line is read again and one line says what was done
    (`StageSaved`, drawn by `stage_file_saved` while no editor stands over the
    file): a stage file has Restore Prior Text…, the same review over the text
    before; a prompt names the file its old text is kept in (`prompt_saved`).
    Where neither the editor nor that line is in view the toast says what came
    of it (`save_unseen`, `answered_words`), and `save_unsaid` takes a
    refusal's down as the save is tried again or is seen to have gone. A stage
    file's line names Restore Prior Text… (`saved_line`), which the toast does
    not (`saved_words`). A crew member's proposal is still a card, in Decide.

    A role file (`EditAt::RoleFile`, by `model::prompt_is_role_file`) is the
    repository's, which the yard does not write to: File Bead files a bead in
    that depot with the new text, for a builder to commit
    (`file_role_file_in`), with no gate, since nothing changes until that
    commit lands.

    A prompt is one file wherever it is read, so its editor says over the
    field, and again in the review, every stage and crew member that reads it
    (`reach_view`, over `model::prompt_uses`). `read_reach` asks for the
    `Line` of each other depot once, as the editor opens, and the editor keeps
    them (`PromptReach`), since the model's one `line` is the open depot's.

    Where a flow's stage files come from is said once, under its name in Build
    (`flow_source_line`, over `model::line_source`), with Edit Flow File… for a
    git depot's own flow (`edit_flow_file`, alt-f). Where there is more to say
    the words open it (`source_trigger`, `toggle_line_source`, alt-s;
    `Layer::LineSource`): the file and the revision (`source_panel`), or, for a
    store flow in front of a repository's file, how the two differ stage by
    stage (`compare_source`), where Use This Text… (`adopt_stage`)
    puts that text in the editor, whose review and gate it passes as any.

    A file of such a flow (`StageSource::Repo`) is the repository's: its Edit
    (`edit_repo_file`) reads it through `Client::depot_file` at the tip of the
    base first (`Footplate::repo_opening`), and the editor opens on that with
    a `RepoFile`, but not where the person left its place meanwhile
    (`opens_in_view`). The save is `Client::save_depot_file` over the commit
    it was read at (`save_repo_file_in`), a commit of its own; one with no
    answer is settled by the file (`read_repo_again`, wherever the editor is
    kept), and `repo_line_read` has the file read again after a line read at
    another commit. A refusal, and a yard with no such call, offer the bead
    (`file_repo_bead`). What a save replaced is `StageSaved::prior` (a
    `RepoPrior`), which Restore Prior Text… puts back over the commit that
    save made (`restore_repo_file`); a file that was not there has none. A
    directory depot's files are named in their folder
    (`model::directory_file_words`) and have no Edit.

    What stands with a stage file in the drawer and in Build is
    `stage_file_source`: the yard's warning of a broken `## Ask`, where a
    store flow differs from the repository's (`model::line_drift_words`), and
    the controls (Edit or Add Instructions, Restore Prior Text…) or the file to
    edit in a folder.
  - `src/window/state.rs`: what the window keeps beside the model: where a
    yard stood when it was left (`Place`), what waits in the yards it follows
    (`Held`, with what of theirs is still with the yard, `line_filing` and
    `commenting`, and the asks to tell of when it shows again, `typed_on`;
    `Counts`), how the open yard stands and what mends it (`SwitchState`,
    `Status`, `Fix`), and what the switch and the settings are asking
    (`Removal`), doing or let go of (`StopLetGo`).
  - `src/window/triage.rs`: what can be done with a bead from All Yards: its
    row's menu (`triage_row`, `triage_menu`), by a right press, its ⋯ or `.`
    on the walked row (`step_all_yards`), and the one form behind the entries
    with … (`TriageForm`, `stand_triage`, the kit's `Dialog`, stood by
    `sync_dialogs`). An `Item` is a yard's name and a bead, and every call goes
    by that yard's following (`session_of`, `ask_in`), never the open yard's.
    What is offered and what is not, with why, are plain functions
    (`offered`, `held_back`) over how the bead stands (`Standing`) and what the
    yard said as the menu opened (`Said`, read by `read_offer`: `BeadMoves`,
    `OwnBeads`, `Bead`). yardr has no call for a client that lifts a hold,
    requeues or closes another's bead: those are mail to the yardmaster
    (`Ask::mails`), and the window says no more than that it asked
    (`asked_words`, until `triage_heard` or another `Stood`). `make` makes a
    call once; one that got no answer is looked for in the yard and never
    repeated. A bead has one call out at a time (`Triage::out`). The filter of
    All Yards is `Triage::filter`.
  - `src/window/ui.rs`: the pieces every view is drawn with, so that a head, a
    row or a button is one thing: `pane_head`, `group` with `group_row`,
    `setting_row` with `setting_note` (what a control costs or consents to:
    always in view, whole), `empty_state`, `segmented`, `switch`,
    `code_block`, `mono_words` (a code or key to type elsewhere, selectable),
    `status_mark` (a state is a shape as well as a colour),
    `yard_mark` (the one place that draws a yard's colour, and never round),
    and the buttons (`button_filled`, `button_bezel`, `button_plain`,
    `button_danger`, `button_symbol`): a view has one filled button at most,
    the act that answers it, and what destroys is a bezel with red words. A
    tooltip is a `Tip` with its key (`tipped`, `tip_of`); a float stands on
    `floating`'s `Level`; key hints are drawn by `keys_hint` and `keys_row`,
    only where `Footplate::hints` says.

    The fields are the kit's behind one door each: `select` (`Choice`,
    `ChoiceList`, `Picker`; it searches past ten items), `input` and
    `textarea`, with `set_input_value`, `set_textarea_value` and the ones
    beside them for a caller that has no window. Long single-line strings end
    in gpui-pre's own `truncate()` ellipsis at their drawn width (with
    `min_w_0` and `overflow_hidden`), with no char budget. `gallery` draws
    every piece for the `pieces` shot.
  - `src/window/updates.rs`: Settings → Updates (`updates_settings`) and the
    check behind it (`sync_updates`, started by the first frame;
    `check_updates`), and when the gear has its dot (`update_told`) and what
    its tooltip says of it (`gear_tip`).
  - `src/window/usage.rs`: how far the providers are used, at the rail's foot
    in every view (`rail_usage`), from the `ProviderStatus` the Providers page
    reads, so the operator's window alone has it, and from the providers
    themselves (`Limits`), which `sync_usage` has the yard ask once what they
    said has aged (`FRESH_OPEN`, `FRESH_RINGS`; `model::lay_limits` puts the
    newer of the two in place): one group of rings, one
    inside another, as high as a tile (`RAIL_RINGS`), a ring for each of the
    three providers used furthest (`usage_meters`, which also keeps a
    provider's place, all that tells one ring from another) drawn by `ring`
    over `ring_radius` and `ring_arc`. Their tooltip names each by its place
    (`Tip::rows`, `ring_places`). A press floats `usage_panel`
    (`Footplate::usage_open`) with a card for each provider and login
    (`usage_rows`), which all say the same things: logo (`provider_logo`,
    `assets/providers/`), plan, age, whose login it is and who works on it
    (`users_of`), and its windows, their bars drawn as the rings are, and a
    link to the Providers page. Each login has a card, since the yard
    names no account behind it; one whose newer read failed keeps its numbers
    (`ProviderLimits::is_kept`, drawn by `kept_ink`), and
    a provider in use that is not signed in has one with no window. The yard's
    own login is signed in to from its card (`sign_in_of`,
    `sign_in_from_usage`): the yard files the step's card, which `step_card_in`
    opens in Decide while the panel stands, also one that was put aside, for
    which the whole queue is read (`Model::seek_provider_card`). A login the
    yard led that failed is a notice (`Model::sign_in_failed`), and what is said
    of a command that failed is its end (`model::why_failed`). The rows, rings
    and notes are plain functions.
  - `src/window/views.rs`: the rail's views (`View`, `plugin_rail`: the
    enabled Lines views among them), and the round the brackets step
    (`next_stop`), in which Work stands first and the Pages last. What the
    rail has open is one choice for the window and not a yard's
    (`settings::Rail`: the mode, and what stands `Over` it): `leave_yard` and
    `arrive` let it stand, `sync_rail` keeps it at each frame and
    `open_kept_rail` opens it at the start.
  - `src/window/waiting.rs`: a bead's moves, parked or not, where the yard
    serves some (`Model::has_moves`): the block that offers them
    (`moves_block_noting`: one button each in a row that wraps, the picked one
    filled, a long uniform list folded behind Move To…), with the line for
    their note, and what the moves do: pick, note, make (`make_picked_move`,
    `MoveBead`), with a refusal and an unanswered call said under them. The
    note's line stands once it is asked for (`i`, Add a Note), holds words, or
    is what the picked move needs (`noting_move`): a press on a move that
    wants words draws the line and makes nothing (`note_move`). The pick and
    the rows are the model's (`src/model.rs`); a card's note is kept under ask
    0, which no ask has, and with it the move it was written for as the card
    or the page is left (`keep_noted_move`, by `keep_typed` in `chrome.rs`).
    `waiting_keys` goes by whether the one move is picked. The block ends the
    bead's page, and stands on Decide's card only where the moves fold or the
    flow is broken (`waiting_card` answers for both, so the keys and the note
    are one). On a yard from before the call one line stands in its place
    (`stage_help_line`, `Model::stage_help`).
  - `src/window/words.rs`: the window's words for its rows (what its heads and
    counts say), and the colours and shapes that say what waits and for whom
    (`lamp_color`, `lamp_shape`). What is pressed is in Title Case
    (`title_case`), and a line of the window's own begins with a capital
    (`capital`, `begun`), but not what the yard or a program said.
    `src/window/tests/labels.rs` reads the sources for both.
  - `src/window/yard.rs`: the Yard view's own. `YardEntry` names the entries,
    in three groups (`grouped`), and the window lists one where a row of it is
    drawn (`listed` over `Facts`): for the operator, while the yard answers or
    reconnects, Providers, Agent Groups, Routing, Teammates, Grants and
    Depots, and Pair a Phone and Telemetry where it offers
    them; for every window, the
    yard away or not, Agents & You and Connection; and Start at Login for a
    yard of this machine whose system has a service manager. The entry shown
    is the picked one, else the first listed (`shown`). `yard_head` is the
    open yard's head over every list column, which opens the switcher, and
    `yard_lead` its button in a pane's head where no list stands. `yard_view`
    is the view `layout.rs` stands in the window.

    The plain settings pages are here: `agents_you_page` (the operator's style
    and the line about them, read and saved through the yardr of the yard's
    home; a yard at an address has them read-only), `connection_page` (the web
    view and the run base of the open yard, in this machine's settings),
    `telemetry_page` (the switch with its consent in view, and what is sent)
    and `start_at_login_page`. What they read is asked as the entry comes to
    show (`sync_operator`, `sync_telemetry`). An address or the line about the
    operator is kept as its field is left (`yard_field_left`), but not by Esc
    (`escape_yard_field`).
  - `src/window/yards.rs`: the yards' views: the switcher and its rows, how
    the open yard stands (`switch_now`, `status_row`, and `perform_fix`, the
    one place a fix is done wherever its button stands), Settings' Yards, a
    row for each yard with its ⋯ (`yard_card`), whose Remove… asks first
    (`removal`) and says so where anything written for the yard is not sent
    (`holds_unsent` in `chrome.rs`: drafts, words on a card, on a letter's
    too, comments on pages, an editor's text), start at login (`login_card`,
    `set_login`, with what it came to under it where no yard was read,
    `login_said`), what the fields of `add_yard.rs` send (`pair`, `sign_in`)
    and what asks for them again (`pair_again`, `sign_in_again`; `pair_label`
    says Pair Device… until this device has a token), the away screen (`away`:
    why the yard is away, `away_as`, and what may be done, with the act that
    rights it filled, `away_acts`), and the yard row's notices (`talk_yard`),
    a hook delivery's with `Read Whole` for the operator's window alone, which
    draws `asks.rs`'s `outside_block`. `written_in` says what the yard
    followed as a session is called now, for words that come back after it was
    given another name.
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
  conversation, unread, the notice and its one act, `NoticeAct`); never calls
  the yard, it answers an `Effect` the window performs. Whatever the window
  decides from what the yard said is a plain function here, tested with no
  screen.

  The open conversation is the open row where it is one, or the yardmaster's
  while its column stands beside Build, which the person opens and the window
  has the room for (`Model::thread`, `beside`, `set_build_chat`, `set_room`): one conversation shown in either
  place, so its mail is read, marked read and written to as the open row's is.
  None of it is seen or marked read while the window says something stands in
  its place (`Model::set_covered`, told at each frame by
  `Footplate::sync_covered` from `Footplate::row_covered` in
  `src/window/chrome.rs`, where a new cover is added; `cards_covered` beside it
  asks the same for the cards, which a bead's own page does not cover).
  It is laid out as `MailRows` from its letters alone (`Model::mail_rows`,
  asked again only when `Model::mail_key` says a mail was put in), and each
  mail's `Entry` is made when its row is in view (`Model::entry`), since it
  depends on the crew's state, the beads and the time, which change with no
  mail.

  A yard lost and found is `Model::resumed` (`src/window/tests/seams.rs`):
  what the person had open, picked, folded and filtered stands as it stood. The
  row, a card's pick while its ask is the same (`Model::picks`, `carry_picks`;
  one on an ask that only the history can tell of waits for that,
  `picks_unread`), the declines begun (`declines`), a bead's moves and the one
  picked (`carry_moves`), a flow's view, the context drawer and the prompt
  editor (`stand_beside`), and the line they read, which is drawn and not
  written from until it is read again (`carry_line`, `Model::line_now`). The
  pick of a move is the move and not its number (`moves_picked`, a
  `PickedMove`): each read of the bead's moves seats it anew, or lets it go
  where that move is offered no more (`seat_move`). One made on the bead's own
  page (`on_page`) waits, while another row or yard is open, for that page to
  read its moves again (`moves_unread`). A lone move stands picked unless the
  person had another, or none, before them (`picked_move`, over `moves_stood`:
  what stood picked, with its stage). `keep_move` notes that before each read
  of the moves and as a card is left with a note; it is forgotten as the move
  is made, another is picked or the card is left with no note (`forget_move`),
  and not by Esc (`clear_move`).

  A decline begun is one mark, by ask (`declines`): `begin_decline` sets it,
  and it ends as it is left (`leave_decline`), as an option is picked
  (`leave_decline_to_pick`: not on a run, nor while the decline is with the
  yard), or once the history says that the ask was dealt with
  (`drop_dealt_declines`). A late unlock goes by `decline_begun`, and a card
  by the method `declines`: not while it is with the yard, on a secret, or
  where the card only reads. An answer, a decline (of what was put aside too,
  `declined`) and a lost write found taken let go of what was picked on the
  ask (`drop_picks`). A lost write on an ask that was settled another way is
  `elsewhere`, for the window to tell of (`take_elsewhere`).

  The person's queue is read in two widths (`Width`, which `Effect::Asks`
  carries): the open asks alone, which the state, every event's reread and the
  return timer make, and the whole queue, whose decided history is seeded by
  one read in the background after a yard's first state (`Model::seed`, which
  both Up arms in `src/window/chrome.rs` append) and read again where it shows
  and by the person's own writes. The history stands as the last whole read
  left it, and is judged by a stamp of its own (`Read::Decided`): a whole read
  takes seconds, and an open read made after it answers first.

  The open card stays the open one until a row is opened, also where an older
  ask of its bead comes back, or its own ask from the history
  (`Model::open_ask`, `reselect`), and Decide and its yard are come back to on
  it (`stand_on`; over a loss, `resumed`).

  A line's rules: where a flow's stage files come from and whether they edit
  in place (`StageSource`), where a store flow differs from the repository's
  (`line_drift_words`), whether a file moved under an editor
  (`line_stage_file_moved`), the diff a review shows (`line_diff`,
  `line_diff_rows`), where a prompt's file is read across the depots' lines
  (`prompt_uses`: one file by `source` and `found`, a depot's own file in its
  depot alone), and whether a prompt has an Edit (`prompt_editable`: a card
  can carry it, or it is a depot's own role file, `prompt_is_role_file`) with
  the bead a role file's change is filed as (`role_file_title`,
  `role_file_body`). Build's track names the outcomes by `build_routes`.

  A stranger's text the operator reads: a body's lines and text through
  `letters` (`message`), where it folds (`fold`), and which card or delivery
  is asked for when (`Model::held_wanted`, once for each `held` count of a
  card the open row shows, and `Model::toggle_payloads`, on a press alone),
  each for the operator's window alone and both stopped for good by a yard's
  `no such method`.

  A code card's sign-in code is kept in the model while its card is on screen
  and no longer (`Model::login_code`, `Code`, whose `Debug` never prints it).
  `Model::code_wanted` asks for it once with each opening of the row, whatever
  the window runs as; `login_code_read` stands the answer or the refusal's
  line on the card; `codes_held` lets go of every code but the open row's open
  cards'. `Model::resumed` carries none, and asks again under a new count
  (`code_generation`), so that an answer meant for the model before it stands
  for nothing.

  The Yard view's reads are asked together by `Model::ask_agents`: as the
  window becomes the operator's, as the yard is read whole and as the view
  opens. The yard runs its agents to answer `Providers`, for up to 20 seconds,
  so no event but a sign-in that was made asks that one
  (`Model::ask_providers`); a sign-in removed on the Providers page and its Try
  Again do. It answers `ProviderStatus`, `Groups`
  and `Routes` from its store, so those are read again on the events that
  change them (`Model::status_changed`, `Model::groups_changed`): one read at
  once, and one more when it is back if events came meanwhile. An answer older
  than the newest ask is dropped by its generation, and `Model::resumed`
  carries the last read. `providers_needing` is the one list of what needs the
  person, a `Need` for each cause: a lost sign-in, then a used-up window
  (`window_used_up`, held against the time it is asked at), then a kind whose
  agent lists no models. The Yard tile's dot, the entry's and the rows all
  read it; a paused group is none, since the person paused it.
- `src/finished.rs`: what Work's Recently Done lists beside the landings, as
  plain functions: the beads that closed in a final stage but `dropped`, from
  the `closed` events of the last day (`Effect::Closes`,
  `Client::closes_told`, and the stream as it goes) and one `Bead` read each
  (`Effect::FinishedBeads`, `BATCH` for each refresh: a new `Flows` or an
  opening of Work). `Flows` lists no such bead. The model keeps what was read
  and Work lays it over its own copy of the depots (`home.rs`), so Lines'
  landings stay the yard's.
- `src/names.rs`: what a stage and a flow are called where they are only shown:
  one table for each (`STAGES`, `FLOWS`) and one function (`stage`, in its line;
  `flow`), with `alone` for a stage of no known line and `wide` for the
  yard-wide routes. An id with no entry is shown as it is. `ui::named` and
  `arrivals.rs`'s `names_id` put the id under the pointer (`real`). Selectors,
  accessibility names, all of Build, forms, mail and what is copied keep the id.
- `src/waits.rs`: why a bead stands still, from the dispatcher's events
  (`Waits`, the newest word of each bead, at its stage alone), as plain
  functions. `Model::read_waits` has the past ones read once as a yard comes
  up (`Effect::Waits`, `Client::waits_told`), and `words.rs`'s `stands_still`
  is the one place that joins them with what `Flows` says of the group's
  seats. What the yard does not tell is no reason.
- `src/api.rs`: the yard's socket API (calls, event stream, their JSON), by
  socket (unix alone) or at an address over TCP+TLS; HTTP hand-written, no
  client library. `docs/yards.md` has a row for each call: when it is made,
  what it answers and what a yard from before it says. What a caller here must
  know beside that:

  `Client::user_open_asks` reads `UserAsks` instead on the yard's whole words
  `no such method UserOpenAsks`, nothing kept of the yard being old.
  `Client::identity_held_payloads` and `Client::hook_payload` are the
  operator's two reads of what a stranger sent (`HookPayload` is a base64
  string of the body's bytes), and nothing of what `Client::login_code`
  answers is quoted in an error. `Client::providers` has the yard run its
  agents and can take 20 seconds; `provider_status`, `groups` and `routes` are
  answered from its store and cheap. `Client::limits` has the yard ask the
  providers themselves, for up to 30 seconds: once for its own login and once
  for each group named, whose refusal is that group's entry alone. A `Route` with no depot is a yard
  default; `Route::links` yields its chain, where the name `WAIT` ends it, and
  `now` is a `LinkNow` for each link up to the one that takes, cannot be
  judged or waits, empty from a yard before it. `Client::provider_step`
  (`ProviderCard`) files a card for `install` and `sign_in`, and acts at once
  for `off`, `on` and `remove`. `Client::put_group_settings`
  (`PutGroupSettings`) changes a group at once with no card, each key over
  what was read, and answers it as it was and is (`GroupChange`).

  `Client::put_blob` gives a file of up to `BLOB_PART_BYTES` (384 KiB) whole
  with `PutBlob`, and a larger one in parts with `PutBlobPart`, so that each
  call fits the 1 MiB a call through the edge is bounded to: in order, each
  from where the last answer said the yard holds the file to, resent once from
  the count in the words of a part refused for starting past it, and the file
  whole where the yard says `no such method PutBlobPart`. The edge's 413 for a
  call past 1 MiB reads as a refusal with the code `too_large`
  (`Error::too_large`, `edge_too_large`), which `src/window/rail.rs` puts in
  the words of `model::over_edge` for the attachment it marks.
  `Client::reply_mail` answers one letter by its seq, with no recipient and no
  `on`. `Client::mail`
  takes the `on` line a window says of what it showed (`model::on_line` joins
  its parts: the view's name, then depot, flow, stage and bead, empty ones
  left out); a yard from before the argument refuses it by name (`no_mail_on`)
  and is sent the same call once more without it. `mail_peer`, `reply_mail` and notes carry
  none. `Client::screen_stream` opens the stream of a session's screen
  (`ScreenLines`), on the code of the events', asked once and never again by
  itself. `Client::put_crew_settings` plans a change of what a crew member runs
  on (no `expect`: nothing is saved) or saves it over that plan (`CrewChange`,
  whose `expect` is the answer as the yard wrote it).
- `src/session.rs`: follows one yard on a thread: login, initial state (the
  queue open alone), stream, retry, the wait before which ends where the
  person asks for the yard now (`FollowControl::try_now`).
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
  book, tested on any system, and below them the live socket. The book says
  which request the spoken sentences stand for (every request since the last
  delegation, in order, noise tags and greetings cut) and which answer the
  voice is given to speak, under which delegation's id. The queue its speech
  waits in lets the server's padding go and drops by a holdoff that counts
  what it throws away. The stream arrives at the pace of the clock, so with
  nothing held a chunk a tick late is silence in the middle of a word: each
  stretch waits for `MARGIN` (300 ms) of audio to stand queued, or that much
  of the speaker's own time to go with some queued, and waits again whenever
  the queue runs short or is dropped. Its doc says what smaller holds showed
  on a seeded link (`tests::measure_the_margin` prints the table); a queue
  made with no margin plays at once.

  The session writes to the log twice, once when it stands (the format asked
  and the one resolved, the margin) and once when it ends (chunks and their
  gaps, the pace as audio against the clock, the times the speaker ran out
  inside speech, what the hold cost): numbers and the module's own words,
  never the provider's text. What `session.started` says the audio came out as
  is read by `parse` (`Resolved`) and checked before `Update::Started`, on
  which the window opens the devices: a session whose audio is not PCM at 24
  kHz is refused in words and closed so that it does not bill, and one that
  says nothing, or leaves a field out, plays as asked.

  The module has the instructions and the state words, the voices GPT-Live
  offers (`VOICES`, from OpenAI's reference, which the Voice settings' picker
  lists) and the events of OpenAI's GPT-Live, which it alone speaks: no
  provider trait, and no setting to choose another provider. The live socket
  is a hand-written WebSocket over `src/api.rs`'s TLS (its upgrade's accept
  key is the one SHA-1 in the tree, `sha1_smol`) on the session's one thread,
  in the `FollowControl` manner, which owns the microphone's frames in and the
  speaker's queue out. The devices at those ends are `src/audio.rs`'s; the
  composer's button and the speaking of the open conversation's answers are in
  `src/window/bead.rs`. The caption, the meter, the idle rule and the gap that
  ends the person's utterance are plain functions here too, and the thread
  tells that gap by a `Clock` it is handed (`gated_start_by`), which a test
  holds, so that no load can bring the gap on between two of its steps.
  `stand_in` serves `src/fake.rs`'s `Live` on a loopback WebSocket, for the
  tests and the voice shot.
- `src/yard.rs`: picks which yard opens (socket or address, token files,
  hosted sessions); tokens live beside the settings, never in them, and so
  does the voice's key, whose file is looked for and not read
  (`voice_key_stands`) until a session starts.
- `src/settings.rs`: what the window keeps between runs, one JSON file in the
  platform config dir (`%APPDATA%\footplate` on Windows), written whole and
  moved into place at each change (`replace`); the window changes it through
  `Footplate::set` alone. A setting nobody chose is left out of the file, so
  that its default can change.

Text and drawing helpers:

- `src/line_draft.rs`: the changes of a line that wait for one save, as plain
  functions: a `Step` each, laid over the flow as read (`LineDraft::lay`), the
  one call that saves them (`FlowSave`) and the parts a review shows.
- `src/line_repo.rs`: how a flow the yard keeps stands to the depot's
  repository (`repo_gap`), the ways between the two and the files that differ,
  as plain functions.
- `src/draft.rs`: what is written and not sent yet, per conversation; neither
  calls nor draws.
- `src/clipboard.rs` (Mac builds, and tests): the image a Mac's paste brings
  where gpui's clipboard tells only the text beside it, and the PNG made of a
  TIFF, pasted or a copied file's: what is asked for first and what becomes of
  it as plain functions, then the pasteboard and AppKit's conversion. The
  composer's paste asks it after the files (`composer_box_with` in
  `src/window/bead.rs`), and `Footplate::paste_read` holds the image's place in
  the draft while it is read (`Drafts::replace`).
- `src/save.rs`: a picture or a mail's file saved to a file, as plain
  functions tested with a temp folder: the Downloads folder
  (`XDG_DOWNLOAD_DIR`, else `~/Downloads`), the name it goes under (the file's
  own, held to the yard's rule for names that `src/draft.rs` keeps and, on
  Windows, to what that system keeps a file under: no device's name, `:` or
  `< > " | ? *`, else its hash and format), which of a mail's files the system
  may be asked to open (`OPENED`, `opens`, `holds`), and the write, which creates each
  file or fails, so that no file is overwritten and no link followed, and
  numbers a taken name (`name (2).png`: a file, a folder or a link to one
  stands there). The folder is `Means::downloads`; under test it is none, so a
  test never writes the person's own Downloads, and one that saves points it
  at a temp folder.
- `src/select.rs`: a message's text with mouse selection, one at a time; the
  line the window's text stands on (`LEADING`, `LEADING_READ` for what is
  read, `line_of`, the room a mark beside a line is centred in); and
  `Tooltip`, which every tooltip of the window is built through (it is gone
  with a press or a key until the pointer has left, `tips_watch`), since gpui
  lays one out where no line of the window's reaches (a test walks the sources
  for the kit's own).
- `src/markdown.rs`: the light Markdown messages draw with (code, one-level
  lists, headings to h3, tables, quotes, rules, bold/italic, named links);
  the rest stays as written.
- `src/theme.rs`: the light and dark palettes, the type scale (`TYPE_QUESTION`
  to `TYPE_READ`), and the tests that hold every colour to its contrast on
  each ground it stands on. It holds the design system's colours and no other:
  one that is wanted beside them is not added. Its two mixes, `Palette::curve`
  and `Palette::picked`, are Build's. `Palette::now` is what a view is drawn with:
  the look chosen, as this system shows a pointer, and greyed while the window
  stands behind another (`Front`). A style for the pointer takes the place of
  what is under it, so what a row stands on there is `Palette::under_pointer`
  or a `veiled` ground, never `Palette::hover` alone. It has gpui-kit's theme too,
  built from a palette in code (`kit_theme`, at the rem of the text size),
  which `kit_follow` switches the kit to as the window is drawn, where the
  look, the desktop's under Auto, or the text size changed. That is for the
  kit's components alone; footplate's views draw with the palette.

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
- `src/sway.rs`: the window kept in sway's (or i3's) scratchpad where closing
  would else quit (`settings::Closing::Keep`, decided by `Settings::closing`
  over `settings::System` and whether a tray draws the item,
  `tray::Tray::drawn`, asked of the StatusNotifierWatcher): the i3 IPC's
  frames, where footplate's window stands in GET_TREE's answer (by its process
  under sway, by its X11 window under i3), the commands and their answers as
  plain functions, and `stow` and `show` over the socket `SWAYSOCK` or
  `I3SOCK` names, tested against a stand-in. The window's close handler
  and Close Window stow it by `Footplate::stow` (`src/window.rs`), which keeps
  what `stow` answered in `Footplate::stowed`; `chrome.rs`'s `forward` shows
  it again.
- `src/unlock.rs`: the system's unlock in front of a weighty approval (the
  Mac's LocalAuthentication, Linux's polkit with the action in
  `assets/linux/`), with the reasons as plain functions (an ask's approval or
  giving, a stage file's change, a flow file's and a prompt's); where no unlock is offered, the card takes the
  ask's number typed back instead (`Approval::TypeBack`), and a stage file's,
  a flow file's or a prompt's review the stage's, the flow's, or the group's or
  crew member's name. A depot's own role file passes neither: its save files a
  bead. `evaluate` answers a `Prompt`: what the person answered, and `close`,
  which takes it off the screen (the Mac's context invalidated, polkit's check
  cancelled by its id on the connection it was made on), since an agent of
  polkit's takes no second prompt while the first stands.
- `src/titlebar.rs`: the window's title bar options per platform, the height
  of its one top line (`HEIGHT`) and where a Mac's traffic lights stand in it,
  and on macOS, where the content reaches up into it, the drag and
  double-click on the window's top strip, which gpui has no call for there.
- `src/webview.rs`: a kept page drawn in the system's web view, held to the
  page cage (design footplate-yk75, sections 3.2 to 3.4 and 3.6). The rules
  are plain functions tested on any system: the cage as a `Cage` the caller
  passes (`Cage::PAGE`: yardr's `scriptedPolicy` and `scriptedHeaders` with
  `no-store`, `SCRIPTED_HEADERS`, pinned word for word by a test; the content
  rule list's JSON, `PAGE_RULES`; the navigation rule `navigation(url,
  first_load)`: the first load of `PAGE_URL` loads, an `https:`, `http:` or
  `mailto:` address is handed to the caller to ask the person about, the rest
  refused), the scheme's `answer` (the document at `yardr-page://page/`,
  anything else 404), `ask_ready` (an asked address takes a press after
  `ASK_HOLD`), and `PROVED_WEBKIT` with `web_view_allowed(macos, webkit)`, an
  exact match of both; `PROVED_WEBVIEW2` (158.0.4370.61) with
  `webview2_allowed(runtime)`, an exact match of the WebView2 runtime's full
  version, and `proved_runtime_line`; and WebView2's pieces
  (`browser_arguments`: the dead proxy, WebRTC's UDP only through it, no
  background network; `user_data_folder`, and `stale_folders`, the
  `process-<pid>` folders of runs gone that a run's first view removes, its
  own removed on `BrowserProcessExited`; `header_block`, `reason`, `pixels`,
  `script_text`). Behind `cfg(target_os = "macos")`, `WebView`: a `WKWebView`
  made as a subview of a raw AppKit handle at a `Rect` in window points
  (`place`, `hide`), with the nine belts (the headers on a real
  `NSHTTPURLResponse` from the `Scheme` handler; no script message handler or
  user script; a non-persistent store per view; the rule list compiled before
  the one load; the dead proxy, a loopback port bound and never answered, set
  through Network's `nw_proxy_config` looked up with dlsym on macOS 14 and
  later; the `Delegate`'s navigation rule, no new window, capture denied, no
  open panel, no fullscreen, no download), what it tells (`Event`, with when,
  `told`), and `this_mac`, the macOS version and the WebKit framework's
  `CFBundleVersion`. It names no gpui type. Kept by its caller, never in a
  global: the Pages pane holds it (`pages.rs`), and `keys_back` and `events`
  are what it asks of it besides `place` and `hide`. A debug build adds what
  the proof needs (`evaluate`, `hover_at`, `click_at`, `snapshot`,
  `window_number`, `proxy`). Behind `cfg(windows)`, the same `WebView` over
  WebView2 (webview2-com, its loader linked statically, so no DLL ships): a
  controller over the window's `HWND` made in an InPrivate profile of its own,
  `yardr-page` registered as a scheme and every request answered by `answer`
  through `WebResourceRequested`, web messages, host objects, dev tools,
  menus, accelerators, autofill and reputation checks off,
  `NavigationStarting` by the navigation rule (`WebView2Navigation` lets
  `NavigationCompleted` restore `PAGE_URL` once after a cancelled navigation
  fails, up to `MAX_PAGE_RESTORES` times per view for user navigations and
  `MAX_SCRIPT_RESTORES` separately for scripts, since WebView2 158 can leave a
  blank page), frames' navigations, new windows, downloads, external schemes
  and screen capture refused, permissions denied, the dead proxy one loopback
  port for the process; `this_runtime` reads the runtime's version (None where
  there is none).
- `src/wpe.rs`: what a Linux system has for drawing a kept page (design
  footplate-fpfs): the system's WPE WebKit, opened at run time by `dlopen`
  through libc (`libWPEWebKit-2.0.so.1`; nothing linked or bundled, and a
  system without it starts as before). `here` reads it once a run on a thread
  `main` starts: its version, whether WPEPlatform is there, `ID` of
  `/etc/os-release`, whether WebKit's sandbox is turned off by the environment
  or its remote inspector on (`INSPECTOR_VARIABLES`), and `build_hash`, a
  SHA-256 over the files that carry the cage as the loader resolved them
  (`hashed_paths`), none where one cannot be read. The rules are plain
  functions tested on any system; the reads are behind `cfg(target_os =
  "linux")`. `window/pages.rs`'s `linux_held` and `proving_held` turn what was
  read into the pane's sentence.

  A build draws where `wpe_allowed` finds its hash on the compiled list
  (`PROVED_WPE`) or among the passes this machine's own proof kept (`Kept`)
  under the proof that runs now (`proof_hash`). The passes are `KEPT_FILE` in
  the log's folder (`state_folder`), a `kept_line` each. A build on neither is
  proved once a run by `proof_here`, on a thread of its own: `proof_blocked`
  says the first thing the proof needs and lacks, else `footplate --page-proof
  --keep <folder>` runs as a child with `PROOF_DEADLINE`, and a pass counts
  only once the file, read again, lets this process's hash draw. The log keeps
  a line of each end, and no failure is kept.

  It also holds the page thread (`page`, design sections 3.2, 3.3 and 3.5):
  one thread for every WPE call of the process (WebKit takes the first thread
  that calls it for its main one), with a `GMainContext` of its own and a 16
  MiB stack, which takes orders on an `async_channel` and dispatches GLib
  between them. The C functions are reached through `dlsym` in one table
  (`Api`). Four GObject types of footplate's own subclass `WPEDisplay`,
  `WPEView`, `WPEToplevel` and `WPEInputMethodContext` over `#[repr(C)]`
  copies of the 2.54 class structs, refused where GObject's size of a parent's
  class differs. Text reaches the page by the input method's `committed`
  signal alone (it sets no `filter_key_event`). What the page copies reaches
  the system's clipboard only where the copy rule carries it (`CopyWatch`),
  and a paste key's `Input::Clipboard` fills the page's.

  A `PageView` (the pane's handle) opens a page under a `Cage`, and dropping
  it closes the view. In go a size, a frame drawn, shown or not, and `Input`
  (`Ask`); out come `Event`s: a `Frame` (the buffer copied once by `packed`,
  and said rendered only when the pane says it drew it), an asked address, the
  cursor's name, `Stopped` and `Failed`. Each view carries section 3.5's
  belts: the `yardr-page` scheme answered by `webview::answer`, no script,
  handler or extension directory, an ephemeral network session, `PAGE_RULES`
  compiled (`rules_folder`) before the page loads, the dead proxy
  (`proxy_uri`, a loopback port bound and never accepted on), `decide` over
  `webview::navigation`, no new view, permissions denied, the file chooser
  cancelled, no fullscreen, WebRTC, media or context menu, downloads
  cancelled. No view opens where WebKit's sandbox is turned off or its remote
  inspector on.

  WebKit aborts the process where its sandbox cannot start, so `footplate
  --page-check` (`page::check`, answered first in `src/main.rs`) paints an
  empty document under the cage, and a run starts it as a child once
  (`sandbox_failed`), only where a page would otherwise draw. `run_child` runs
  it and the proof: a deadline, a process group of its own, and a `ChildRun`
  for how it ended. A debug build's `footplate --page-draw <html> <png>
  <scale>` writes a file's last frame as a PNG, and `footplate --page-layout`
  prints the sizes and offsets of the copied structs, which
  `scripts/page-layout.c` prints from the installed headers. `page::probe` is
  what the proof asks of a view, answered only in a process the proof marked
  (`set_proving`), so a window's page thread evaluates no script and posts no
  input of its own; `Breaks`, a debug build's alone, are belts the proof takes
  off. The input's rules are plain functions: `keysym` (gpui's key to an XKB
  keysym by `NAMED_KEYS`), `scroll`, and the `MODIFIER_*` and `BUTTON_*` of
  `WPEEvent.h`.
- `src/view_cage.rs` is the Mac Lines view launcher and proof. Before the
  window, `--view-proof` starts the host and `--view-cage` its Seatbelt
  trampoline. The host waits for the status pipe and checks the child's
  sandbox before giving it the request. `scripts/test-view-cage-mac.py` drives
  both profiles with `scripts/view-cage-mac.c` and the GPU profile with
  Signalbox.
- `src/plugins.rs` checks the signed catalog (its signature by
  `src/release.rs`), `FPLVIEW1` envelope, platform,
  checksum and paths, and stages a Lines view before replacing its package. Launching is separate from installing.
  On Linux `Plugin::launch` calls `Plugin::command` to check the package again
  and unpack it for this launch. `linux::command` builds the bubblewrap
  arguments from the manifest, stage and device names. Only the worker runs
  `linux::check`'s namespace probe. The pane and Settings read its cached
  result through `supported`. A change of the installed views waits up to half
  a second for their lock (`LOCK_WAIT`). The watchdog's `View` holds the stage
  until it reaps the child. On Apple silicon `Plugin::launch` takes the view's
  lease, checks the signed payload again and verifies the sealed tree and
  bundle before `view_cage::launch`. The watchdog owns the cage through child
  exit and cache cleanup. The lease outlives both.
- `src/view_install.rs` installs a Mac view once in its own read-only
  directory beside the envelope, swapping on update. It shares quarantine,
  sealing and code checks with the install proof (footplate-g4cn).
  `--view-install` uses `plugins` and adds a `SecStaticCodeCheckValidity`
  check against the view's code requirement (`requirement`). It expands once,
  read-only, into a directory of the view's own, or on each launch. It
  quarantines or not, and starts the view through `view_cage::launch`. It
  times each step from the download to the first frame read whole.
  `scripts/proof-view-install-mac.sh` runs its four arms and the Metal cache
  cold and warm. On Linux the same flag takes a local package or URL. It uses
  `plugins::proof_install` to store and launch with the supplied key.
  `scripts/proof-view-linux.sh` signs `scripts/view-cage-linux.c` for both
  profiles, checks a Signalbox frame, the missing-bubblewrap refusal (debug
  builds only) and stage cleanup. It saves that frame, whose pixels `--frame
  <path>` (Linux only) writes, as `signalbox.png` and fails one of one colour
  (the row "Signalbox picture"), and names the Vulkan devices the GPU cage
  offers (the row "Vulkan devices in the cage"). `scripts/test-view-linux.sh` drives the
  script with stand-ins in the gate.
- `src/cage_proof.rs` (debug builds on a Mac and Windows, every Linux build):
  the page cage's proof. On a Mac and Windows `scripts/test-page-cage.sh` runs
  it through `FOOTPLATE_PAGE_CAGE` from `src/main.rs`:
  `src/fixtures/page-cage.html` drawn in `WebView` in a plain gpui window, its
  script rows read and its link rows driven (a script's click, a click
  handler, a mouse click posted, two addresses a quarter second apart). Every
  lookup, connection and datagram is counted, each listener checked to hear
  first: the mDNS group under a random `.local` label (on Windows LLMNR's
  groups too, and a row's host joined to the label by a dash,
  `Listeners::joint`, which its resolver puts on the group), a TCP listener
  per row, the dead proxy's port with the `CONNECT` line each sent, and the
  STUN row's UDP listener. A Windows run whose groups are all deaf goes on and
  fails by name (`no_control`).

  It passes on every row held and every count zero but the two accepted
  residues (`Residue`: the STUN datagrams and a link's activation's
  connections, recorded and no gate) and prints the line for `PROVED_WEBKIT`
  or `PROVED_WEBVIEW2` with both counts. On Windows `script_links` runs each
  pair in `LINK_PAIRS` in a fresh `WebView::link_pair` before the real clicks.
  It shoots the window, or the web view's own picture where the screen cannot
  be shot (on Windows, always that picture). The `windows` job of
  `.github/workflows/windows.yml` runs it where a run asks (`page_cage`),
  keeping its output, and never fails on it. The rows, the residues, the
  resolver's answer (`no_such_name`), the proxy's lines (`proxied_target`) and
  the verdict (`Seen`, `Verdict`) are shared by every engine; on Linux
  (`Engine::Wpe`) a STUN datagram gates and a link's residue is two counts, at
  the link rows' listeners and at the dead proxy, which the line for
  `PROVED_WPE` carries.

  `src/cage_proof/linux.rs` is Linux's run, `footplate --page-proof [--keep
  <folder>] [<shot>]`, which `scripts/test-page-cage-linux.sh` starts and so
  does `wpe::proof_here`, answered in `src/main.rs` before any thread: `HOME`
  and the rest in a temporary folder, `src/netns.rs`'s namespace and sink, a
  resolver on `127.0.0.1:53` counting every lookup, each control heard, the
  layout check (`layout_check`: `scripts/page-layout.c` compiled by `cc` and
  run against `footplate --page-layout`; no compiler or headers is no pass),
  then `wpe::page`'s view with no window, its rows by `probe`'s `evaluate` and
  its links by posted pointer events. A pass with `--keep` is kept there
  (`wpe::keep`); any other end prints `wpe::PROOF_WHY` and why last
  (`Verdict::why`). A debug build's `FOOTPLATE_PAGE_CAGE_BREAK` takes belts
  off (`proxy`, `route`, `download-policy`, `download`) to show it fail.
  `.github/workflows/linux.yml`'s `page-cage` job runs the script in a
  container of the image a run names (`page_cage`, Arch's for x86_64).
- `src/netns.rs` (Linux builds, and tests): the namespace the Linux
  proof runs in (`enter`: user, network and mount, `lo` up, `resolv.conf`
  naming `127.0.0.1`, `nsswitch.conf`'s `hosts:` made `HOSTS_LINE`, `files
  dns`, by `nsswitch`, the system's resolvers' sockets hidden) and its sink
  (`Sink`: a TUN device the default route of both families, which reads and
  counts each packet by where it was bound, `packet_target`, and never
  answers), with the control address the sink must count (`CONTROL`).
- `src/log.rs`: what footplate says on stderr, kept as well in a file in the
  platform's log directory, with the time, where an app started by the
  Finder or launchd has no stderr to find it on; the path rules as plain
  functions, then the file and its cap.
- `src/audio.rs`: the voice session's microphone and speaker, mono PCM16 at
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
  either empty there is no project, and the form is not offered. It sends by
  `api::post_json`, the post to a site that is no yard.
- `src/fetch.rs`: finds the yardr on this machine (`Machine`: the yard's
  `<home>/binary`, `~/.local/bin`, the PATH, the login shell, which it also
  asks for the PATH a terminal starts with), moves the copy
  an older footplate kept, and runs yardr's installer from yardr.dev; fetches
  `yardr doctor`-named programs by checksum; and asks the yardr its version,
  for the About card.
- `src/release.rs`: yardr's release key, and the check of a minisign signature
  against it, which `src/plugins.rs` holds a view's catalog to.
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
  and which ends when it is dropped; and the one line
  that puts `~/.local/bin` on a terminal's PATH, which it appends to the
  shell's startup file on the person's yes alone (`Reach`, `startup_file`:
  plain functions, tested with no screen). `Up::not_started` is the one place
  that says what a start did not start, and `permissions` what a harness's
  agents may do unasked, from `yardr harness show`.
- `src/shot.rs` (debug builds only): scripted states against a fake yard for
  screenshots (`STATES`), named by `FOOTPLATE_SHOT`, and the switches that
  draw any of them another way (`Switches`); the voice state stands a session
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
  answer is the yard's flows, stage files and prompts (`Yard::routed` makes the
  `Line` of each depot, `Flows`, `Groups` and `Routes` of one set of routes, as
  the yard works out who serves a stage): where no answer to
  `PutStageFile` or `PutPrompt` is scripted the yard writes
  to them (`weighed`, the digest it was read at, a repository flow refused or
  a prompt no card can carry, the prior text shifted or the prior file named,
  a warning of an empty `## Ask`), so that the
  next read shows what was written; one of a yard from before
  `PutPrompt` scripts its refusal as `no such method`. `Yard::repository`
  gives a depot's repository its files at a commit, for `DepotFile` to read
  and save, each save a commit that the scripted `Line` reads then; a depot
  given none has no such call.
  `Yard::standing_still` makes a depot of named lines whose beads each stand
  still for another reason, for `src/window/tests/plain_names.rs` and the
  `names-…` shots.
  `Yard::code` scripts a code card's sign-in code, and `Yard::lose_code` the
  yard's refusal where it holds none; `Yard::screen` scripts the stream of a
  session's screen, and `Yard::refuse_screen` its refusal (scripted neither way
  it is a yard from before it);
  `Yard::live` has the demo's yard take what is written to it: mail stands in
  its conversation, and an ask that was dealt with goes to the history.
  `Yard::hold` scripts a mapping card's held
  messages for the person it asks alone, and `Yard::deliver` and
  `Yard::prune` a hook event's stored body, base64 as Go writes bytes, or
  its being gone; a call nothing was scripted for says `no such method`, as
  the listener says to a caller that is not the operator. `Yard::emit` tells
  an event as one line of JSON: one written over two lines ends the stream,
  and the window then reads the whole yard again and says nothing of it.
- `src/fixtures/`: `shot-page.png`, the terminal screens and
  `page-cage.html`, the page cage proof's fixture.
- `scripts/page-layout.c`: the layout check the Linux proof compiles against
  the installed WPE headers, printing what `footplate --page-layout` prints.

## Where to start

- A new socket call: the call in `src/api.rs` with its row in
  `docs/yards.md`'s "It reads" or "It writes" (a test in `src/api.rs` asks for
  it, and for a call that only reads to be in `READS`, which is what a timeout
  on it says: a call not there may have run), its answers in `src/fake.rs`,
  the state it needs in `src/model.rs` (an `Effect` for what the window must
  do), its call site in `src/window/chrome.rs` (an arm of
  `Footplate::run_in`), the drawing in a file of `src/window/`.
- A new view or pane: state in `src/model.rs`, drawing in a file of
  `src/window/`, its window tests in a file of `src/window/tests/`. A place of
  its own is a function of `src/window/layout.rs`, with its arm in `Render`'s
  match and one in `key_context`. A page of the Yard view is a `YardEntry`
  with a command of its own, which `places_to_go` (`src/window/go_to.rs`)
  lists. A pane starts with `ui::pane_head`, level with the list's head. On a
  Mac that line is under the title bar's strip (`src/titlebar.rs`): a press on
  it drags the window, so a control there still clicks, and a text field or a
  drag of its own does not belong in the strip. The rest is drawn with the
  pieces of `ui.rs`, and what a width holds is asked of `metrics.rs`. A foot
  that stays in view is wrapped in `foot_clear`, and a row of buttons in
  `clear_of_toast`, so that no toast covers them.
- A new popover, sheet, menu or question: a popover hangs by `kit_hang` and
  has its ground and its entrance from `popped` (`src/window/agents.rs`), a
  sheet or drawer enters by `motion::enter`, and a form that is answered
  before anything else is the kit's `Dialog`, stood by `sync_dialogs`
  (`src/window/agents.rs`). Then its row in `layers_standing` and its arm in
  `layer_context` (`src/window/layer.rs`), which take the keys from what is
  under it; its place (`under`), its own keys (`own`) and its way in (`stand`)
  in `src/window/tests/keys_rest.rs`, which does not compile without them; a
  field of `LeaveState` with its arm in `leave_step` (`src/window/chrome.rs`)
  for what Esc leaves, with its row in `src/window/tests/leave_order.rs`; and
  a line of `over_panes` (`src/window/acts.rs`) where Go to… is not to open
  over it.
- A new command: its action in `src/window.rs`, its row in `commands::TABLE`,
  its key in `keys::extra`, and its arms in `can` and `perform` of
  `src/window/acts.rs`. A control that does the same takes its tooltip from
  `commands::tip`. A key of one view alone is bound in `bind_keys`, named in
  `keys::rows`, and rests under what stands over the view by its line in
  `acts_rest` (`src/window/layer.rs`).
- A first-run step: the command in `src/setup.rs`, the screen in
  `src/window/firstrun.rs` (a `Step`, and its place in `steps`).
- A setting: `src/settings.rs`, its row in `src/window/chrome.rs` (one of a
  yard's in `src/window/yard.rs`), then where it takes effect.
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
- Screenshots: a state is a name in `STATES` (`src/shot.rs`) with what the
  fake yard says for it, and the three launchers (`scripts/shot-linux.sh`,
  `scripts/shot-mac.sh` and `scripts/shot-png.sh`) read the names from there
  (`scripts/shot-states.sh`). Each draws any state with a larger text, as a
  system that is no Mac, or with the key hints, by the switches of
  `docs/building.md`. The `demo` state has Build, Decide, the pages, a
  conversation and the usage in one yard, and six smaller yards beside it for
  the switcher (`DEMO_YARDS`), to try the window by hand with. The launchers
  install `scripts/shot-yardr.sh` as the local yardr. Its writes call only the
  shot window's fake socket (`src/fake.rs`: `shot_flow_set`, which updates
  Line and emits flow_set for Delete and Undo, and `shot_depot` for `yardr
  depot`), its `bead show` answers for the one bead of `lines-away`, and its `harness
  show` says what a new group's agents may do. Linux
  shots are taken by `scripts/shot-linux.sh` (capped at 4 CPUs
  and `CARGO_BUILD_JOBS=4`, overridden with `SHOT_CPUS`, so other builds can
  run beside it; `SHOT_IMAGE` names another Debian image than `debian:13`,
  such as `debian:sid`, whose WPE WebKit has WPEPlatform, started with
  bubblewrap and the docker profile it needs, in a build volume of its own);
  the states are named in `docs/building.md`. The X11 window's icon, which
  sway has no place for, is shot by `scripts/shot-x11.sh` (Xvfb and icewm's
  taskbar). On a Mac `scripts/shot-png.sh <state> <light|dark> <out.png>`
  draws a state off screen to a PNG, with no window shown and no screen
  recorded: the ignored test `shot::picture::a_shot_state_is_drawn_to_a_png`
  (the `picture` module at the foot of `src/shot.rs`) opens the real window in
  gpui's `HeadlessAppContext` with the Mac's text system and the headless
  Metal renderer (`gpui-pre-apple`'s `test-support`, a Mac dev-dependency),
  stands it as a Mac's with `Footplate::reaching_up`, and paints the traffic
  lights in. It alone can hold the pointer over an element
  (`FOOTPLATE_SHOT_HOVER` with its debug selector, and
  `FOOTPLATE_SHOT_PRESS`). Several run side by side.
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
- View builds: `.yardr/flows/type/view.flow` and `scripts/view-stage` build a
  named source commit for Apple silicon and Linux x86-64 in Docker. After
  signing and notarizing the Mac app, `pack --unsigned --linux` leaves both
  ZIPs and one catalog for the holder of the catalog's key to sign. Verify
  checks the signature and calls `finish` before checking the unpacked app.
  See `docs/building.md`, "Cutting a view with the yard".
- A bead's branch to a person's own machine and back: `scripts/hand-out` makes
  `yard/<bead>` at the base, or moves up to it a branch that nobody committed
  on, pushes it to `HAND_REMOTE` (default `origin`) never forced, and notes
  the head and the commands that fetch and fast-forward it;
  `scripts/hand-back` fetches it again and takes it as a fast-forward only,
  and fails on a head that is not one, on a dirty worktree and on a remote
  without the branch. Both work in the branch's worktree where git has it
  checked out and by its ref where not. Each is the cmd of an exec group and
  ends in the flow's `done` or `failed`, or holds the bead where it names
  neither, as `scripts/release-stage` does. `scripts/test-hand.sh` runs them
  against a bare remote and a stand-in yardr. The flow that uses them is
  `.yardr/flows/type/hand.flow` (type `hand`, its stage files in
  `.yardr/flows/type/hand/`): the card at `hand` answers done, to hand-back,
  or shelve, back to backlog, so that the next hand-out starts from the base
  as it is then. The groups and routes are the yard's, not this repository's.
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
- Tests live in-file (`mod tests`), the window's in `src/window/tests/` as
  well, and run with no yard, no network and no screen: the client against
  `src/fake.rs`, the window on gpui's test platform. Fixtures live in
  `src/fixtures/`. Shell tests are `scripts/test-*.sh`, run directly. The gate
  itself runs `scripts/test-gate.sh`, `scripts/test-view-stage.sh` and
  `scripts/test-shots.sh` (every `scripts/test-shot-*.sh`, side by side) on a
  full run, and the last two also for changes that skip cargo: the one for the
  view flow or its scripts, the other for the shot scripts or their tests.
  Ignored tests needing the net or a real yardr say so where
  they are defined. `scripts/live-yard.sh` runs the ones of
  `src/window/tests/live_yard.rs`: the real window against a real yardr in
  throwaway yards the script makes (a bead moved, a line edited and taken back,
  someone else's change, two yards). Each yardr call there has its `--home`,
  and its operator `live-yard` is a name no real yard has. A test probes no
  port of its machine that it did not open itself: the usual web view and
  sandbox origin are not asked in a test (`rail::reaches`), since the person's
  own may answer there, and Windows refuses a connection to a closed port only after two seconds, on the test's
  own thread. A view a test needs it stands up (`view_up`). One that is down
  it stands up as well (`view_down`): a listener that lets every connection go
  with no answer, which holds its port until `view_serve` has it answer there,
  since a port let go is free to any other test that asks for one. gpui-pre
  clears a frame's debug bounds on every frame (`Frame::clear`), so `!drawn`
  holds as soon as an element stops being drawn.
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
  where what only debug builds and tests use is dead, `cargo test`, `cargo
  build`). When nothing compiled changed since `$YARDR_BASE` (else
  `origin/main`): nothing under `src/`, `assets/`, `vendor/gpui-pre-apple/` or
  `.cargo/`, none of `build.rs`, `Cargo.toml`, `Cargo.lock`,
  `rust-toolchain.toml`, `.yardr/test` or `scripts/test-gate.sh`, no file
  named in `src/` or `build.rs`, and no deleted file, it prints a skip line
  and exits 0 without seeding, running cargo or writing the cache (a missing
  base, git failure or empty diff runs in full). A pass ends by cleaning
  footplate out of the worktree's `target` (build again before you run a
  binary there), and the warm cache keeps the dependencies only. Landing runs
  the base copy of that script, not yours. It runs on a Mac;
  `.github/workflows/windows.yml` runs `cargo build` and `cargo test` on
  Windows, and builds the release's Windows zip there;
  `.github/workflows/linux.yml` runs the two on Debian 13. Neither runs on a
  push: `docs/building.md` has the command that starts one and
  `.yardr/depot.md` says when a run is due. A private mirror runs the gate on
  Linux, by a workflow that is not in this repository.

## Do not touch

- Build output ignored by `.gitignore`: generated files, not source to edit.
- `Cargo.lock`: committed; cargo owns it, never hand-edit.
- `assets/*.png` and the `assets/footplate*.svg` they are rendered from:
  masters (see `docs/building.md` "The icon", `scripts/bundle-mac.sh`); new
  marks come from yardr's style guide, yardr-design.
- The `eyes` rule in `.yardr/depot.md` still applies: a change that
  shows reads the yardr design system first.
- A change that shows is read against docs/look.md's "How controls behave".
