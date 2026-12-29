# Yards

What footplate talks to and how: the yard's socket and its API, a yard at an
address, a hosted yard, the yardr it depends on, setting a yard up here, and
starting and stopping it. Part of footplate's manual; the
[README](../README.md) is the front door.

## What it talks to

The yard's server, over its unix socket: `$YARDR_HOME/yard.sock` when
`YARDR_HOME` is set, `~/.yardr/yard.sock` otherwise. It speaks what
`docs/api.md` of the yardr repository promises a program that is not yardr,
and nothing else: HTTP/1.1 on the socket, a call a `POST /call/<Method>` with
its arguments as a JSON object, the events a `GET /events?after=<seq>` of one
JSON object a line. `src/api.rs` is the whole client.

Or a yard that is not on this machine, at the address of its listener: see
[A yard at an address](#a-yard-at-an-address). The calls are the same ones.

Beside the yard it speaks to three sites that are no yard's: yardr.dev, for
yardr's installer when you ask for it ([yardr, a dependency](#yardr-a-dependency)), PostHog's EU
capture, to which [the Feedback form](window.md#feedback) sends a message when you
press Send, and never otherwise, and OpenAI's Live API, to which a
[voice session](window.md#settings) you started sends the microphone's audio and what
you say, the yard's name and the name of whom you are talking with, and what
they answer in that conversation, for as long as the session stands, and
never otherwise: the microphone is open only while a session stands.

| It reads | For |
|---|---|
| `Head`, then `GET /events` after it | what happens from then on |
| `Crew`, `Peers`, `Users` | whom there is to talk with: the crew, `<name>@<peer>` for each one a linked yard exposes, and the users of this yard, yourself among them. A peer's `trust` says which of its names are a user of this yard speaking. `Crew` is also read for the one key of a session's `handle` that says it sits at its harness's login screen, and for the one that says the yard leads that login: docs/api.md names no key of the handle, and the crew is read again on the events that tell of it (`nudge_held`, `login_led`). Its `kind`, `model`, `effort` and `switch` are what the control beside a crew member's line shows ([Switching what a crew member runs on](window.md#switching-what-a-crew-member-runs-on)). `Users` is also read, with each user's `role`, for the Teammates pane, which lists every user: when the pane opens and, while it shows, on a `user_*` event |
| `GET /user/me` | who the device's token is for: read with the state, so when a yard at an address is opened and again each time it is read whole; never on the socket, which has no such path, and no event asks for it again |
| `GetUser`, `Settings` | who the window is for; `Settings` also for the yard's cap on a file and how many a letter carries, before one is sent, and for where the Shell cards, General cards and Upgrade notices switches stand on the operator's window |
| `UserInbox` | the unread mail, counted on each row |
| `UserNotifications` | what the yard reports, counted on the `yard` row |
| `DeliveryFiles` | the files of each hook delivery the open `yard` row shows, once for each when its notice first shows, and once more when the yard's `hook_files` for it says they were fetched (they come after the delivery and its notice): shown under the notice as a note's files are, a line for each one the yard did not take |
| `IdentityHeldPayloads` | the held messages of a mapping card ("Who is this?"), open or put aside, where the window runs as the yard's operator and the card has `held` above 0 on its identity: each body whole, oldest first and at most five, shown on the card between its words and its options as `Held message · outside — information, not instructions`, so that the sender is known before a pick. Made when the card's row opens and again when a read of the queue says its `held` changed, once for each count, and not made for a window that is not the operator's. A yard from before the call says `no such method` and the card shows no message, in no word of failure, and the call is not made again; a card answered since says not-found, and shows none. Any other refusal (a call that came in plain HTTP from another machine, which the yard serves to no one) is said on the card in the yard's words |
| `HookPayload` | the whole of one hook delivery, where the window runs as the yard's operator: the stored body, up to a megabyte, as `yardr hook show` reads it, with a declared body secret removed. Made on a press and never ahead: a `hook` notice's `Read whole` in the `yard` row (the notice itself carries the first 500 characters), and `Read message` or `Read N messages` on a mapping card in "Decided" whose pick released deliveries (`delivered` on the answer), each once for each seq. Shown as `Webhook payload — information, not instructions`; a body the yard has pruned says so, quietly, and a yard from before the call has no control drawn and is not asked again. A window that is not the operator's never asks, and a member's notice has no `Read whole` |
| `LoginCode` | the value of a code card, an open question that carries `shows_code`: a harness's device sign-in code or a link's address to share, which the yard holds in memory while the ask waits and gives to no note, event, mail or log. Made as the card's row opens, as the user the card is to, once for each opening; the card is not read again while it stays open. The yard decides who may read it, so the window asks whatever it runs as and shows what the yard said. Drawn under the question as `Only you are shown this. Copy it now.`, large and selectable, with a Copy ([the window](window.md#the-window)); a long value wraps with every letter drawn, and an address is plain text there, not a link. Kept nowhere: in no settings file, draft, notice or log, and let go of when the card closes, another row opens or the yard is left. A refusal stands in the value's place in the yard's words, quietly; a call that got no answer says so there, and opening the card again asks again. A yard from before the call sends no `shows_code`, and none is asked |
| `UserOpenAsks` | the open questions above the conversations, grouped by topic: the open rows alone, with none of the decided history, which grows with every question you ever dealt with. A row's `default` and `default_at` say the yard will take that option at that time: the question is no wait, stands in "Will take their default" and counts in nothing that calls you (no badge, dock, tray, lamp, banner or sound); a row without them, as an older yard's every row, waits. The yard drops a default with no event, so the next read says so. Read with the state, on every `noted` event and at each put-aside question's return, and an event's reread starts at most once a second: a burst reads once, marks the queue wanted, and reads once more after its last event. A yard from before the call refuses it as `no such method UserOpenAsks`, in those words and no others, and that read is made as `UserAsks` instead; nothing is kept of the yard being old, so each read of it asks once more and is refused before it reads the whole queue. Any other refusal is the read's own: it shows as ever, and `UserAsks` is not asked in its place |
| `UserAsks` | the decided folded under the open questions: the whole queue, history with it, which the window draws fifty at a time. A decided row with `by_default` and `answered_at` is one the yard took, which stands in "Taken by default" for three days. Read once in the background after a yard's state is read, which seeds the history and arms each put-aside question's return from it, when "Decided" is opened, and when you answer, give, approve, put aside or decline, or such a write of yours got no answer: a pick lands in "Decided" at once. Between those the history stands as that read left it, while the open questions move with every event, so a question dealt with from elsewhere joins "Decided" at the next. A yard from before `UserOpenAsks` is read whole by every read of the queue, and seeds nothing more |
| `Waiting` | the beads parked for you: open beads standing in a stage that a manual group works, you one of its members, with no question of yours open on them, each with the moves the yard offers it and the revision a move is made from. Read with the state, on every event that carries a bead and on the changes of a group, a route, a flow, a depot or the operator that docs/api.md names with the call, and at each put-aside question's return. They stand in Decide's "Beads to move" section, under the open questions, and the Lines details of each end with the same moves. They call you with no number. `N to move` stands in the words of the Decide tile's tooltip, the switcher's row and the menu bar's, while the Decide tile's badge and the dock's number count the open questions and the mail alone. Lines counts the open questions (`N to decide`, opening Decide) and names the beads to move in quiet words after them (`N to move`). A yard from before the call has none to show or count, whether it says it has no such method or refuses the call that names its arguments: Decide has no "Beads to move" section and says in its place that the yard's yardr is too old, Lines' number goes by the remarks of the beads it shows, the details of a bead in a stage of people say in one line who moves it where the moves would stand, and no notice is raised. An event's reread starts at most once a second: a burst reads once, marks the queue wanted, and reads once more after its last event |
| `BeadMoves` | one bead's moves for you, in the same row shape as `Waiting`, with a flow's first stage served too: read when a bead detail opens for a bead not already in `Waiting`, and again when that bead or its route, group, flow, depot or operator changes, and dropped when the detail closes. Answers `null` when the bead has no moves for you (not in a manual stage of yours, carrying an open ask to you, closed, held, missing, or hidden). Nothing else reads it: the Waiting list, the Decide "to move" count, the tray and badges stay as they are. A yard from before the call says it has no such method, raises no notice, and is not asked again |
| `Arrivals` | the arrivals pane of Lines: the open beads still travelling, each with its expected arrival and remark, on the Overview's tracks and the Arrivals board. Read with the state, and again on every event about a bead and on the other changes docs/api.md names with the call, at most once a second: a burst reads once, marks the board wanted, and reads once more after its last event |
| `Flows` | each depot of Lines, with its flows, their stages in travel order and the beads on each; the beads that travel with no flow; and the travelling total the arrivals row shows. Read as the arrivals are, and again when a depot is removed, at most once a second: a burst reads once, marks the view wanted, and reads once more after its last event |
| `Line` | the context drawers' and Build's read of one depot, where the window runs as the yard's operator: every flow that governs the depot named by its source (`store`, `pack <name>`, `repo@<commit>`, `repo (directory)` with its directory), the digest a save names and every depot and type that follows it, which repository file a store flow stands in front of, with the source the repository is read at now and the command that points the depot back at it (`shadows`, whether or not anything differs, absent from a yard that has no such field), each stage's representative route whole with its other routes, its role with the flow's `max` and `pace` and the depot's own, its stage file (with the digest a save names, the text it stood as before its last save and the yard's warning of its `## Ask`), and the prompts of its groups and of the crew (with the digest a save names). Made when a context drawer opens or reads its depot again, or when a flow's pane is set to Build or opened in it on another depot, and again after a line, a flow file or a prompt is saved, and after a save that was refused or got no answer; and, once for each other depot the yard serves, when a prompt's editor opens, to say where the prompt is used ([Editing a prompt](window.md#editing-a-prompt)). Never again once a yard has said it has no such call: the pane then says the yard is too old and the window is not offered |
| `ReadyStages` | Build's "+", where the window runs as the yard's operator: the ready stages of the type picked (AI, Person, Script, Linked yard), every reusable stage of every line the yard knows with its outcomes, its stage file and the line's group (its runner, kind, prompt and command, and whether a card can carry it). Read each time a type is picked, and never again once a yard has said it has no such call: the "+" then offers "Write a new one" alone ([Build](window.md#build)) |
| `SourceGrants` | the Grants row's pane, where the window runs as the yard's operator: every source × holder × call. Read with the state, when the row is opened, and on a `source_granted` event or a change of operator; a revoke tells no event. Not made for a hosted yard, which serves the list to no request that comes down the link from its edge, nor again once a yard has refused it so: the row and the pane say the grants are read on the yard's machine |
| `Bead` | the open bead whole: each ask's options, recommendation and words, its default and whether the yard took it (`default`, `default_at`, `by_default`, `answered_at`), the body, notes and about-beads, and the bead's `status`, where a yard sends it: a closed bead's card taken by default offers no Change. Also once for each id the open mail names that looks like a bead's and that no list holds, to learn whether the yard has it: a bead that closed still chips |
| `SessionScreen` | the Screen control, where the window runs as the yard's operator (a crew member's conversation, the row at the top of a list that names a crew member at a prompt, a bead a session works): what that session's pane shows, read when the screen opens and at its Refresh where the yard does not stream it (`GET /user/screen`, below), and again every 2 seconds, counted from the answer, while the screen is open and the window visible, until a request is refused or the device is let in no longer. A hosted yard serves it down the link from its edge to the operator's paired device, so it is asked there as anywhere; not made again once a yard has refused it as a request come down the link (one from before it served the screen there): the pane says the screen is read on the yard's machine |
| `SessionAction` | the line at the foot of a crew member's conversation, while it says `Working` and the window runs as the yard's operator: the latest thing that member's session did, in one line of the yard's, and when. Asked as the line begins and again 10 seconds after each answer, one call at a time, while the window is visible; not made again once a yard has refused it (one from before the call does), until the window connects to it anew. A failure is said nowhere: the line then ends with the seconds |
| `GET /user/screen?session=<name>` (`GET /screen` on the socket) | the same control, asked first: the session's pane as it changes, one stream for as long as the screen is open and the window visible, sealed like the events where the device's channel is. Any answer but a stream has the pane read by `SessionScreen`. One that is cut, or says nothing for 15 seconds, is asked for again every 2 seconds, and so is a crew member's that ended |
| `TelemetryShow` | [Config](window.md#config)'s Telemetry entry, where the window runs as the yard's operator: the switch, the install id and the next payload. Read with the state, and again when the switch is turned and on the event that says it changed. Not made for a hosted yard, which serves the preview to no request that comes down the link from its edge, nor again once a yard has refused it so or said it has no such call: the entry is then not listed |
| `Teammates` | the Teammates row's pane, where the window runs as the yard's operator: one row per mapped address, with its yard name, email, who invited them and when, their devices, and where the yard says they stand at the edge (`state`: `invited`, `accepted`, `paired` or `unknown`) and when the edge last mailed them (`mailed`). The pane lists every user of `Users`, joined to these rows by name: a user with no row reads `no address`, and a yard that sends no `state` reads `unknown`. Read with the state, when the row is opened, and on a `user_*` or `device_*` event or a change of operator |
| `Prime` | the crew drawer's Prime tab, where the window runs as the yard's operator on the yard's own machine: what the session of the member the drawer stands on reads at prime from files and settings — its role file, what the prime says of the operator (their style and note), the titles of its memories (the newest twenty, with how many more the yard left out; never a body) and each depot's `AGENTS.md` and `CLAUDE.md`. Made when a crew drawer opens, and again when it is shut and opened again or opened on another member, and never on an event: the memories stand as read. Never made for a yard at an address: the yard serves it on its socket alone, to no device and down the link from its edge too, so the tab says the prime is read on the yard's machine. A yard from before the call refuses it as `no such method Prime`: the tab says the yard is too old, in plain words, and it is not asked again. A role or rules file the yard cannot read, or finds longer than 1 MiB, refuses the whole read and names the depot and the file: the tab says it as the yard did, and a drawer shut and opened again tries again |
| `Providers` | the dots on the yard's chip and on Config in its menu, and the view that row opens, its Providers entry from this answer (and the crew of its Agent groups entry), with the usage windows and the causes that need you from `ProviderStatus` below ([Config](window.md#config)), where the window runs as the yard's operator: the yard's harness kinds in its own order, each with its label and its maker, the groups and crew members that run it with the model each asks for (empty where the harness's own default applies) and the provider each burns (a word of the yard's sources, `claude`, empty where nothing says; a harness may reach several, so it is the use's and not the kind's), the maker of each such word (in a table with no entry for a word that has none), the yard's accounts (each sign-in with who is paid, its name, how it reaches a session, whose it is, whether its sign-in holds, which sources read its limits, and the groups and crew members on it, with the crew whose main session it is, and no key and no path; an older yard sends none, and its Providers entry is drawn by provider), the models its installed agent lists and, where it lists none, why (`not in use`, `no model lister` or the agent's own words). It is made when the window becomes the operator's, when the yard is read whole and each time the view opens, never by the clock, and the view shows what it last read while the next is asked. A yard whose kinds carry `lists` is asked again on `group_set`, `group_removed`, `group_renamed`, `crew_defined`, `crew_deleted`, `login_led` and `session_harness_error` of the reason `not_logged_in`, once while a read is out and once more after it; any other on no event. The first call carries `skip_models`, which runs nothing. Where its kinds carry `lists` (the models each login of a harness can run, with their names, efforts and subscriptions, and whom each list is for) every such call does, and the one list that a crew member's menu, a new harness in its popover or a group's Edit panel shows is asked for as it opens, with `kind` and `crew` or `group`; the yard may run that harness to answer it, under a 20-second bound. Where they do not, or the yard refuses the argument, the call is made again at once with none: such a yard runs the agent of each kind in use to list its models, so that answer can take as long. A yard from before the call says `no such method`: neither dot is drawn, and the call is asked again only when the yard is read whole. A yard from before it named providers sends none per use and no table: every provider reads empty, and the view shows the kinds under their makers as before. Any other refusal is said in the view, and opening it again tries again |
| `ProviderStatus` | the Agents view's usage windows, what in it needs you, and its paused groups, which also say what a Providers band's menu offers and which links of a route are passed over ([Config](window.md#config)), where the window runs as the yard's operator: what the yard's store holds of its providers, which runs no agent and no command and so is cheap. For each provider the daemon told of, its plan and usage windows (a percent or a count with its limit, when it resets, and the one model a window counts for where it counts for one) as the daemon last told them, with when that was (`at`, when the answer last changed: long ago for a provider that stays quiet, not when it was last read) and, for a provider that gave no answer, the yard's words for why; which source says the limits of each harness kind, or why no source does; the groups paused at a limit of 0; and the harness kinds whose sign-in was lost, with whose session it was and when. It is made with the Providers read above (when the window becomes the operator's, when the yard is read whole and each time the view opens) and again on the events that change it: `limits_read`, `group_set`, `group_removed`, `group_renamed`, `login_led` and `session_harness_error` of the reason `not_logged_in`. A burst of those asks once while a read is out and once more after it, never one for each event. A yard from before the call says `no such method`: the view is as it was without it and the call is not made on an event again, until the yard is read whole. Any other refusal is said in the view over what was read, and the next read clears it |
| `Groups` | the Agents view's Agent groups entry, and the groups' words on its Routing entry, where the window runs as the yard's operator: every group of the yard in the store's order, each with its runner (`herdr`, `exec`, `manual` or `peer`), the keys of its config that the view reads (the harness kind, the model, the effort and the prompt file; the rest of the config is the runner's own and is not read), how many sessions it may run at once (`limit`, `0` pausing it, with the limit `yardr provider off` paused it from) and a manual group's members. The yard answers from its store and runs nothing, so it is cheap: it is made with the Providers read above (when the window becomes the operator's, when the yard is read whole and each time the view opens) and again on the events that change a group: `group_set`, `group_removed` and `group_renamed`. A yard from before the call says `no such method`: the entry says the yard is too old to list its groups, in plain words, and the call is not made on an event again until the yard is read whole or the view opens. Any other refusal is said in the entry over what was read, and the next read clears it |
| `Routes` | the Agents view's Routing entry, where the window runs as the yard's operator: every route of the yard, of which the view draws the yard defaults (the routes with no depot) by stage, each with its filters (the bead type, the labels, the priority, the originator), its first group and the groups tried after it, each under its condition as typed, where a `wait` ends the chain, and what the yard says each link would do with a bead now (`now`: takes, held and why, paused, used up until when, not known), matched to the links by place, from which the page's head says who takes a plain task. A yard from before `now` sends none, and the page draws no state and no answer. Asked as `Groups` above is, and again on `route_added`, `route_set`, `route_removed`, on `group_set`, `group_removed` and `group_renamed`, which change the routes that name the group or what they say of it now, and on `limits_read` and `source_read`, which move what a provider or a source last told. A yard from before the call says `no such method`: the entry says the yard is too old to list its routes, and an event does not ask again until the yard is read whole or the view opens. Any other refusal is said in the entry over what was read |
| `DevicePairState` | the Pair a phone pane, where the window runs as the yard's operator on its machine: the open pairing again — its device, code, expiry and QR string — with the state, when the pane opens, at its expiry and on a `user_*` or `device_*` event. Not made for a yard at an address, nor where the window is not the operator's: the pane is not offered |
| `Conversation` | the mail both ways with the one whose row is open, and with each name trusted as them; on the `yard` row with the yard and with each sender who has no row |
| `Search` | [the search box](window.md#searching-the-yard): the beads, depots, lines and crew members that every word typed is found in, as the window's own user may read them (lines for an operator alone); 150 ms after the last change to the words, at once on Enter, and once more when a yard that was away is back. The quick call reads no body and no note; the box's last row asks with `full`, then with `full` and `all`. A yard from before the call is asked once each time the box opens. The words are written in no log and no file |
| `Pages` | the rail's Pages entry after Lines and the list it opens ([Pages](window.md#pages)): the published pages the window's own user may read, newest first, each with its title, who it is for, its version, when and by whom that was published, and whether it is shared; once as the list opens. A comment re-reads that page with `Bead`. A hosted yard serves it down the link from its edge to the paired device's own user, so it is asked there as anywhere |
| `Bead`, with `viewer` | the page the list opens: its versions (its notes with files, oldest first), its comments (its notes without) and the bead that published it (`page_from`). A page the window's user may not read is answered as missing |
| `LinksOfPage` | the [outside links](window.md#outside-links) of the page the Pages list opens, each with its address where the yard can tell it: as the page opens or is read again, and after a link is made or taken back. Asked of a yard at an address alone, directly or through its edge: the yard's socket has no such call. A yard from before it, and one that refuses the reader, has the window show no part for them. An address is held while the page is open, and written in no log and no file |
| `GET /health` of the web view | who the view acts as (`view.as`), as the Pages list opens: a page opens in the browser only where that is the window's own user |
| `GET /blobs/<hash>` | an image a mail of the open conversation or of the open `yard` row carries, a hook delivery of the open `yard` row, a page version's image or an image in a bead's notes, once for each hash (where the yard or the edge did not answer, or was away or busy, again 3 seconds later, three times in all); a page or any other file when its row's Save is pressed, a mail's file when its Open is pressed and no saved copy stands, and an MP4 when its Play is, but for the film that is open and one the system's player has a saved copy of |

| It writes | When |
|---|---|
| `Mail` | Enter or the Send button, in a conversation with a crew member or a user of this yard, your own too; and the mails to the yardmaster that the context drawer's Served-by picker and Build file their changes by. Each carries `on`, the line of what the window showed as it was written (below), except a spoken request |
| `PutBlob` for each file, then `Mail` with their hashes and names; for a file over 384 KiB, `PutBlobPart` in place of its `PutBlob` | Enter or the Send button, when files are attached to the draft. A file over 384 KiB goes in parts of 384 KiB, in order, so that each call fits the 1 MiB a call through the edge is bounded to (a file is a third larger in base64). Each part names the file by the SHA-256 of the whole of it and says where it starts, and each starts where the last answer said the yard holds the file to; the last answer carries the file as `PutBlob` answers it. A part the yard refuses for starting past what it holds is sent again once, from where it says it holds the file to. A yard from before the call refuses the first part as `no such method PutBlobPart`, in those words and no others, and is sent the file whole as before, which the edge may refuse for its size (see the marked reasons below) |
| `MailPeer` | Enter or the Send button, in a conversation with one of a linked yard, or in a user's row when a name trusted as them wrote last; after `PutBlob` for each file, with their hashes and names |
| `ReplyMail` | Enter or the Send button, in a conversation whose line names the letter it answers (Reply, in the row under a hovered letter): `mail` the letter's number, the words, and after `PutBlob` for each file their hashes and names. The yard reads whom it goes to from the letter. It carries no `on`, and never files alone, which the yard refuses. A yard from before the call says `no such method`: nothing is sent, the words and files come back, and Reply is not drawn until the yard is opened anew |
| `React` | a tap on the thumb up or down in the row under another's hovered mail: 👍 or 👎, or nothing on the user's own current one, which takes it away |
| `AnswerAsk` | Enter, or the Answer button, on a card: the option chosen — the recommendation until another is picked — with the line's words in the one answer; an ask with no options is answered with words. A mapping pick sends `weighed` after the weighty gate, and a pick on a card with follow-ons sends `shown`, how many the card drew, after that gate where the card is weighty. Change on a card the yard took by default sends its pick the same way; a refusal of a pick on a question that names a default reads the queue and the bead again |
| `AddNote` | Enter, with words and no option chosen and none recommended: a plain note, the ask stays open |
| `AddNote`, with no files | Enter or Comment, in the note box under a page of the Pages list: a comment on the page, which the yard takes to whoever published it |
| `CommentPage`, with `at` as `<file hash>#<id>` | the same, with a slide or a frame chosen in **Comment on**: a comment that points at it in the version shown |
| `MakePageLink`, with `page`, `version` (0 for the current one and later ones) and `days` | **Make a link**, under a page's [outside links](window.md#outside-links): once for a press, never again by itself, since a second call makes a second link. The yard asks its edge for the address, for up to 20 seconds |
| `EndPageLink`, with `page` and the link's `id` | **Take back**, at a link of a page |
| `PutBlob` for each file, then `AddNote` with their hashes and names; `PutBlobPart` for each part of a file over 384 KiB in place of its `PutBlob` | Enter, on a card whose note has files attached; a large file goes as for a mail |
| `DeferAsk` | `x`, on an open card: the ask put aside, to come back as the yard says |
| `DeclineAsk` | `d`, on an open card: the ask declined with words, not a pick and not "you decide"; a secret ask with none |
| `GiveSecret` | Enter, in the field of a secret ask's card: each name the ask asks for with the value typed |
| `ApproveAsk` | `cmd+enter` (`ctrl+enter` on Linux) or the Approve button, on a run ask's card: the ask named, and nothing of the command, with `shown`, how many follow-ons the card drew, where it carries any |
| `PutDepotFlow` | Save, in the review of a change to a line, in Build and in the context drawer's Stage tab, after the weighty gate: the depot (and the bead type, where the flow is a type's), the flow whole with every stage's role, the texts of the stages that changed, each over its digest as it was read (`none` where the stage had none), the flow's digest as the `Line` read it, the operator and `weighed`. A change of texts alone sends no flow. It is in force at once, with no mail, no card and no commit; a depot that followed its repository has its flows in the yard from then on. Restore prior text… makes it too, with the prior text over the digest that stands. Take the repository's and Follow the depot's own flow make it with neither a flow nor a text, over the digest of the depot's own flow or of the type's: the yard goes back to the repository's files, or gives the type's flow up ([The yard's flow and the repository's](window.md#the-yards-flow-and-the-repositorys)). The yard answers the flow as it now stands. Anything that moved since it was read is refused in the yard's words, with nothing written: what was typed stays, and the `Line` is read again under it. A yard from before the call says it has no such method, and the window then offers `FileBead` ([Editing a line](window.md#editing-a-line)) |
| `PutPrompt` | Confirm save, in the review of a change to a group's or a crew member's prompt, in the context drawer's Prompt and Role tabs or Build's sheet, after the weighty gate: the depot a group's prompt was read for, the group or the crew member (one of the two), the text whole, the prompt's digest as the `Line` read it, the operator and `weighed`. There is no mail and no card. The yard answers the prompt as it now stands and the file it kept the old text in (`prior_path`), which stays on disk; one that moved since it was read and a prompt no card can carry are refused in the yard's words, and the editor keeps what was typed (a depot's own role file is not saved this way: `FileBead`, below). A yard from before the call says it has no such method, and the editor says that the yard is older than saving a prompt in place, with no mail in its place ([Editing a prompt](window.md#editing-a-prompt)) |
| `RewordBead` | Save, in the review of a change to a bead's text, opened by Edit on the expanded bead, on the operator's window alone and with no gate: the bead, the text whole as `body`, `over` (the text the bead was read with, to the byte, sent where it is empty too) and the operator. No title goes with it. The yard answers the bead as it now stands, and tells a session at work on it that the text changed. A text that changed since it was read is refused (`conflict`), and so is a closed bead; the editor keeps what was typed and the bead is read again, as it is after a call that got no answer. A yard from before `over` refuses the call in its own words ([A bead's text](window.md#a-beads-text)) |
| `FileBead` | Confirm save, in the review of a change to a depot's own role file (a prompt the `Line` read found in the depot's repository), in the context drawer's Prompt and Role tabs or Build's sheet, with no weighty gate, since it changes nothing until a builder's commit of it has landed: the title (the file's path in the depot and `: update the role file`), the body (which file to replace whole, the commit the text was edited from, and the text in a fence), the depot's name as the `project`, and the operator. File a bead makes it too: in the review of a repository's file the yard refused to save, with that file's path and text, under Apply mine to the repository where the flow has to stand in `.yardr/line.yaml`, with where it goes there, and in the review of a line on a yard with no `PutDepotFlow`, with the flow and its texts. The yard files a task in that depot and answers the bead, whose id the line under the prompt shows as a link; one it refuses (a project that names no depot) is said in its words and the editor keeps what was typed, and a call that got no answer may have filed it ([A depot's own role file](window.md#a-depots-own-role-file)) |
| `DepotFile` | with no text, a read: Apply mine to the repository names the depot and a path for `.yardr/line.yaml`, the flow's file and the texts that differ, and Take the repository's for the files its changes are shown from. The yard answers the text as the repository has it and the commit it read it at. The open file is read again where the line is read at another commit, and after a save that got no answer. With the text, a save, after the weighty gate: Save in the review sends the depot, the path, the text whole, `read_at` (the commit it was read at), the operator and `weighed`. The yard answers the commit it made, its base, the remote it pushed to, whether its own base is behind it, and a `warning`. A file that changed since, a base that is not clean and a push the remote refuses are said in the yard's words, and the editor keeps what was typed and offers `FileBead`. A yard from before the call says it has no such method, and the sheet says that the yard is older than saving a repository's file ([A repository's file](window.md#a-repositorys-file)) |
| `MoveBead` | one move of a bead parked for you, that `Waiting` or `BeadMoves` offered it: the outcome of a `done` move or the stage of an `advance`, with the note it goes with in the same write and the revision of the row it was decided from. A parked bead's card in Decide or a bead's detail in Lines makes it, on Enter for the move its button names or on a click on a move. The line's words go as the note where it holds any, and a move that needs a note is not made without one. Where `Waiting` offered the bead, it leaves that section at once; an open Lines detail reads the bead again after a successful move. A refusal is said on the card or detail in the yard's words. Where the call ends without a reply the bead may have moved, so the card or detail says the yard did not answer, the call is not made again, and the waiting beads and the bead are read again |
| `TelemetrySet` | the Telemetry entry's Turn on or Turn off button, and nothing else: the switch named, with the operator. Where the yard refuses the change the entry says the switch is changed in the yard's web view, and the call is not made again by another path |
| `SetSwitch` | the Shell cards, General cards and Upgrade notices switches in Config's Agents & you ([Config](window.md#config)), on the operator's window, of a yard of this machine or one at an address (the yard serves it on its listener to a device of the operator alone), and nothing else: the key (`shell_cards`, `general_cards` or `auto_upgrade`), on or off, and the operator. Turn on of the first two also carries `weighed`, and is sent only from the confirm the switch opens and never from the switch itself; Turn off goes at once with no `weighed`, and so does `auto_upgrade` both ways. The switch stands as the yard answers it (`is`); a refusal stays under the row in the yard's words. A key the Settings read leaves out is one nobody has set on a yard of this machine, and its row stands at the yard's default (General cards on, the others off); on a far yard it has no row, but for Shell cards, whose row is then read-only. A yard from before the call is said to be so, with the command that turns the switch there |
| `ProviderStep` | an account's switch and its Sign in again in the Agents view's Providers entry, and Install, Sign in, Sign in again and Remove sign-in on its Harnesses entry (all of them on the Providers entry of a yard that tells no accounts) ([Config](window.md#config)), and nothing else: the harness kind, the step (`install`, `sign_in`, `off`, `on` or `remove`; never `use`, since a group is made in Build) and the operator. `off` and `on`, which the band's switch makes too, send `groups`, the names of the groups on that account's line (or that a provider's band counts) from the yard's last read, in place of the kind; a yard from before `groups` refuses the argument and is asked once more by the kind, and no other refusal is sent again. The yard files the step's card on its providers journal, or answers the one that stands already, and the window opens that card in Decide once the queue holds it, while the view is still shown. A refusal stands under the row's name in the yard's words, quietly, until the next press or read |
| `PutGroupSettings` | three acts in the Agents view's Agent groups entry ([Config](window.md#config)). A pull of an agent group's switch, by a press or by space on the band tab walked to: the group, its new limit alone (0 pauses it; a resume gives back the limit `provider off` remembered, or 1 where none was) and the limit it was read at as `expect`, with the operator, and no `weighed`, since a limit alone is not weighty. Save on a band's Edit… panel, at once with no card and no unlock: the group and the changed keys alone (`set` for the `model` and `effort` keys given a value, `unset` for those emptied, `limit` where At once changed), each held to the value the panel read it at as `expect` (a key the group named none of has none), with the operator, and `weighed` where more than an effort alone or a limit alone changes, which the panel's foot says. ⌘Z (Ctrl+Z elsewhere) after a save, once: the inverse of that save, sent the same way from the yard's answer to it, the keys it changed set back to what they were (`was` over `is`), each held as `expect` to the value the save left, and `weighed` by the same rule. A pull moves the switch at once and the window stands the group the yard answers; a refusal, or a call that got no answer, springs the switch back, turns the band's lamp and edge red and opens a popover at the switch with the yard's words and, where the group's harness needs a sign-in or an install, that step's button, until the next act or esc. A call whose answer was lost may have run all the same (the edge sent it down the link and heard nothing back, `no_answer`; the wait ran out after it was sent; the connection went; the answer could not be read), so the groups are read again and the popover's first line says the group may not have changed, over the error's words; a refusal, the edge's `away` and `busy`, which were answered before the call was sent, and a connect that gave up read nothing again |
| `PutCrewSettings` | the popover that switches what a crew member runs on, beside the line of its conversation ([Switching what a crew member runs on](window.md#switching-what-a-crew-member-runs-on)), in the operator's window. As the popover opens and after each pick in it, with no `expect`, which saves nothing and answers what the member's sessions run on and what they would (`was`, `is`): the member, the changed keys alone (`set` for a `kind`, `model`, `effort` or `provider` given a value, `unset` for a model or an effort emptied) and, for a new harness, the permission `preset` picked. Switch sends the same with that answer as `expect`, whole, and `weighed` where more than an effort alone changes. A refusal stays in the popover and the plan is asked again; the save is never sent again by itself. A yard from before it is known by its `Providers`, whose kinds carry no `efforts`, and shows no control |
| `PutRoute` | the Agents view's Routing entry ([Config](window.md#config)), and nothing else: Save on a route's Edit links… panel (`set`, the route's id, its new chain as `edit` and the chain it was read at as `expect`), Save on New route… (`add`, the stage shown with the filters typed and the chain), Delete on a route's Delete route… popover (`rm`, its id and its chain as read as `expect`), and ⌘Z (Ctrl+Z elsewhere) after any of the three, which makes the one call that puts it back from the yard's answer (a `set` of the `was` chain over the `is` one, an `rm` of what an `add` made, an `add` of what an `rm` removed). Each goes with the operator and `weighed`, the panel or the popover being the person's gate, with no card and no unlock. The routes are read again after an answer; a refusal stays at the panel's foot, or at the band for a delete or an undo, in the yard's words; a call with no answer says it may or may not have saved, and reads the routes again |
| `InviteTeammate` | the Teammates pane's Invite form, and nothing else: the name, the address, the role (`member` or `operator`) and, for a member, whether they may write to the crew, with the operator. Made with `preview` on each change of the form once a name and an address are typed, and the card's sentences it answers stand under the form, or its refusal (a name taken, an address mapped, a yard with no edge) in its words; an older preview's answer is dropped. Review makes it without `preview`, which files the invite card on a new bead, and the window opens that card in Decide once the queue holds it, where approval happens. A refusal stays at the form's foot; a call that got no answer reads the queue again and is never said to be filed or not |
| `UninviteTeammate` | a teammate row's Remove button, and nothing else: the teammate named, with the operator. Files the removal as a run ask on a new bead, and says the bead and the ask; the run-ask card in the queue is where approval happens |
| `DevicePairOpen` | the Pair a phone pane's Open button, and nothing else: the device name typed, for the operator's user, with the operator. Where the call ends without a reply the pane says the yard did not answer and reads the pairing again |
| `DevicePairClose` | the pane's End button, and nothing else, with the operator. Where the call ends without a reply the pane says the yard did not answer and reads the pairing again |
| `TypeSession` | the keys typed into a session's pane while typing is on in its Screen ([Typing into the pane](window.md#typing-into-the-pane)), in the operator's window of a yard on this machine or of a sealed device, and nothing else: the session, the text and the keys by the yard's names for them, the program the stream named as typing began, a mark of each row the screen had shown for 0.4 seconds as the first key was pressed, and that the system's unlock was passed. A paste is a call of its own. One call is out at a time and each is made once, whatever comes of it: a refusal or a call with no answer drops the keys that wait. Nothing typed is logged or kept |
| `DevicePairCloseSelf` | the approval QR screen's End button, and nothing else: the caller's own user. Where the call ends without a reply the screen says the yard did not answer and keeps the pairing, which the yard reads back to no one |
| `AckUserInbox` | a conversation or the `yard` row showed mail that was unread |
| `AckUserNotifications` | `x`, on the open `yard` row: one notice read; shift-`x` or the head's button: every notice read |

It follows the stream and asks nothing of the yard in a loop: `mail`,
`reaction`, `mail_read`, `notifications_read` and `crew_status` are applied
as they come, the crew is read again on the other `crew_*` events, the linked
yards on `peer_*`, the users on mail from a name of this yard that has no
row, the notices on an event that notified the user, a hook
delivery's files on its `hook_files`, the
queue on every `noted` event and once more at each put-aside ask's
return, the parked beads on the events `Waiting` names and at the same
return, and a bead shown on every event whose bead it is. Mail and
notices arriving never cover or move the open card.

Those reads may answer out of the order they were made in: an answer older
than one already applied of its kind is dropped. The queue's two halves are
judged apart, since the whole read takes seconds on a large yard and an open
read made after it answers first: the open rows of the whole read are dropped
then, and its history is not. A failed read is made
again 3 seconds later while the yard answers, until it does; the two Lines
calls of an older yard stay marked as too old, and so does `Waiting`: nothing
of it counts. So does `DeliveryFiles`: its notices show no files. So do
`IdentityHeldPayloads` and `HookPayload`: no held message, no `Read whole`. A yard that is not reached
is read whole when it is back. A read that gave up for its timeout says the
yard is slow to answer, since it changed nothing; a write that did says the
action may or may not have happened, and is not asked again. A write that
gave up while connecting, or in the handshake a sealed call waits for first,
sent nothing, and says it is safe to send again.

A stream says nothing while nothing happens, and so does one that a proxy
or a tunnel holds open after the yard behind it went away. After a minute
of silence the yard's head is asked beside the stream, on a connection of
its own, and once a minute from then on: a head level with the last event
read leaves the stream as it is, and one still beyond it about a minute
later replaces the stream, as when a stream ends, so a stuck stream is
replaced within about two minutes and a few seconds. A link
that went away is found by the system's keepalive within about a minute.

A stream that ends, whether the server replaces itself or a proxy or the edge
cuts it, is opened again after the last event read, as the API says, and the
yard sends what came after it: nothing is read again and no view is drawn
again for it. The state is read whole only where the stream cannot be taken
up there: it cannot be opened, the yard does not say its head or its head is
behind the last event read (a yard rewound), or an event cannot be read. A
state read again that is the one the window has, with nothing heard since,
changes nothing in the window.

**Who you are** is not typed. The window acts as `yardr chat` does: as the
user named in `$YARDR_ACTOR`, else as your login name, when the yard has a
user of that name; else as the yard's operator. A yard that has neither says
how one is added (`yardr user add <name>`). At a yard's address none of
that is read: you are the user the device's token is of, as the yard's
`GET /user/me` says.

**Where it was written.** Mail the window sends carries one line, `on`, that
says what the window showed as the mail was written, and the yard shows it
beside your name, after `via`. It is the view's name, then the depot, flow,
stage and bead it stood on, as the yard knows them, joined by ` · `, with
what it had none of left out. A conversation in Chat says `Chat`. The
yardmaster's column beside Build, and Build's own Mail the yardmaster, say
`Build · yardr · default`, with the stage picked in Build added. The context
drawer's Served-by picker says `Context · yardr · default · review`: its depot,
flow and stage.
The yard records the line and decides nothing by it. A request spoken to the
voice carries none, nor do `MailPeer`, `ReplyMail` and notes. A yard from before `on`
refuses it, in its words (`argument "on": Mail has none of that name`), and is
sent the mail again without it: the mail goes either way.

**Unread** is the yard's, so `yardr chat`, `yardr inbox` and the window
agree. Opening a conversation marks its mail read, and so does mail that
arrives in the open one, save while something else stands where it would,
such as the settings, the Work page or a bead in full: it keeps its count
until it shows again. A user's mail has one position for all senders, so
mail of a conversation you have not opened holds back what came after it:
nothing is marked read that the window did not show. Every mail has a row
that shows it and counts it until then: its sender's, the row of the user
a linked yard's name is trusted as, and the `yard` row for the yard's own
mail and for anyone who has no row.

**Files.** Mail can carry files, and the window shows those of a mail under
its text: an image in a space 240 points high, scaled down to fit it, never
up; a page or any other file as a row with its name, its size and Save. A
document or a picture that runs nothing has Open too: a PDF, a GIF, a WebP or
a plain text (`.txt` or `.md`). Open saves the file as Save does and has the
system open the copy in the program it has for that name, so it needs no web
view. The file's type and its name have to agree: a PDF named
`report.command`, a page, an SVG, a script, an archive or an office file has
Save alone. What came is read before it is opened, and a file whose bytes are
not what its type says is saved, not opened, and the line says so. A text may
be in any encoding, but not start as a script, a web page or a desktop entry. The files
of a bead's notes, of an ask and of a hook delivery have an Open that takes
them to the browser through the yard's web view, under the name the browser
saves them as. Each yard has its own, set in Config's Connection
([Config](window.md#config)). A mail's file does not go that way: the web view
serves it only to a browser signed in as you, and any other gets "not found".

Save writes a file to your Downloads folder, as an image's Save does (below),
with the bytes read from the yard then, so it needs no web view and goes on
every way the window reaches a yard, the edge too. A file with no name goes
under its hash and its type's extension (`pdf`, `txt`, `html`, `mp4` or a
picture's, else `bin`); one the yard no longer holds is saved nowhere, and the
line says so. An MP4's row has Play too, which plays the film
[inside the window](window.md#films) with the system's ffmpeg. Where it cannot,
Play saves the film as Save does and opens the copy in the system's own player;
while a file is fetched for that or for Open the link reads `Fetching…`. A film
on an ask's card has the same Play as a round button in a box of its own
([The window](window.md#the-window)).
Pressed again, Open, and Play in the system's player, open the copy that
stands, without another fetch, until the file is gone or footplate quits. The name decides which program the
system starts, so a film whose name does not end in `.mp4` is saved for Play
under its hash. An image is read from the yard once and kept in memory by its
hash, for as long as the window runs. One the yard no longer has (`yardr store
prune` removes a file no mail names) is a
line that says so. Play and a mail's Open are the only things that have the
system open a file that came with a mail, a note or an ask: Play nothing but an
`.mp4`, and Open nothing but the types above.

**Saving an image.** A click on an image shows it full size over the window.
`esc`, a click outside it or its × shuts it. Save, beside the ×, writes the
image to your Downloads folder, and so does Save image in the menu that a
right-click on it opens, in the thread or full size. The bytes are the ones
the window already holds, so nothing is fetched again. The folder is
`XDG_DOWNLOAD_DIR` if that holds an absolute path, else `~/Downloads`, made if
it is missing. The file keeps the name the sender gave it. A linked yard or a
hook can send a name with a path or a control character in it. Such a name,
and no name at all, give the hash and the format's extension instead. On
Windows so does a name that system keeps no file under: a device's
(`NUL.png`, `COM1`), one with a `:` (`chart-12:30.png`) or one with any of
`< > " | ? *`. A name that is taken, by a file, a folder or a link, is never
written over: the file becomes `fence (2).png`, then `fence (3).png`. One line
says where it went or why it did not. In the
full-size view that line stands at the foot of the window. A page or any
other file has its row's Save instead. The window does not read the desktop's
user-dirs file, so another folder is set with the variable. There is no dialog
to pick one each time.

**Sending files.** Paste a file (`cmd+v`, `ctrl+v` on Linux) or drop files
on the window, anywhere: each is attached to the draft of the open
conversation, an image shown small above the line, anything else by its
name. A zip drops to its files, each an attachment under its base name,
and a folder to the files one level deep; the zip itself never travels.
Where a card is open instead, a dropped file is for its note, as below.
Nothing is sent yet. Write something or not, and Enter sends one mail with
the text and every file attached, each with its base name, in the order
they came; a file alone is a mail. A draft belongs to its conversation:
open another, and the text and the files wait where they were. The `×` on
an attachment removes it, and so does `backspace` in an empty line, the
last one first.

An attachment that cannot go is marked, pale in a frame of the warning
colour, with the reason above the line:

- one past what a mail carries (`files_max` of `yardr settings`, 64 when
  the yard answers none), counting what is already attached: a zip of more
  files than that is one marked row, and none of its files attaches;
- one over the yard's cap (`blob_max_bytes` of `yardr settings`, 8 MiB when
  unset), told by its bytes, whatever they are;
- one with no name the yard takes, or none that fits its 255 bytes;
- one of a zip that will not unpack: an entry the read refuses, a zip in a
  zip, or one that takes the drop past the 256 MB one drop unpacks;
- one the yard refused when it was sent, with the yard's words;
- one that a yard from before `PutBlobPart` was sent whole through the edge,
  whose call is limited to 1 MiB and includes the file in base64, so the call
  can be too large before the file itself is 1 MiB (413): `the file is
  900 KiB, and sent whole it makes a call over the edge's 1 MiB limit; this
  yard needs upgrading to take files in parts`. A file of up to 384 KiB goes
  whole, and a larger one goes in parts to any yard that takes them, so the
  reason is for a yard that has to be upgraded.

In a conversation with `<name>@<peer>` a file is attached and sent the
same way, and whether it crosses is the yard's to say: when the link does
not carry files (`yardr peer allow <peer> --send file`), the linked yard's
yardr is too old for them, or the file is over `peer_file_max_bytes`, the
yard refuses the mail, and the line says its reason. Nothing is marked then,
since no one file is at fault: the draft is back as it was. A file of
mail from a linked yard is shown like any other; one this yard did not take
is a line with the yard's reason.

While an attachment is marked, Enter sends nothing and says so: the mail
that goes is the draft as it stands, never the draft less a file. Remove
the marked one and Enter sends the rest. A send that fails puts the text and
the files back in the draft. A file the yard took before the send failed
stays in its store, named by no mail, until `yardr store prune`.

**A long text.** Enter sends what is typed or pasted as it is, however long.
The window splits nothing. The yard does: a text past one mail (4096 bytes)
goes as numbered mails, up to 16 (about 64 KB), each starting with a line like
`(1/3)`, and any files go with the first. They show in the conversation as
separate mails, in the order the yard stored them. The window does not join
them.

Past 16 mails the yard refuses the text. The window shows its words, as for
any send that did not go
(`not sent to yardmaster: a text is sent as at most 16 mails …`), and leaves
the text in the line. Save it as a file, empty the line and drop the file on
the window instead.

If the yard takes some of the mails and then fails, it says how many went
(`2 of 5 mails went to yardmaster: …`). The whole text is back in the line,
because the window does not know where the yard cut it. The mails that went
show in the conversation. Take their text out of the line before you send the
rest.

A mail to `<name>@<peer>` of a linked yard is not split. The yard takes one of
up to 16 KB and refuses a longer one the same way.

**Files on a note.** Drop files on an open card: each is attached to the
ask's note, an image shown small under the line, anything else by its name.
A note takes files as a conversation does, not pages alone. Nothing is sent
yet. Write what they show, and Enter sends one note with the words and
every file attached, in the order they came; the ask stays open. The note
is then like an agent's: its page opens in the browser from the note, and
stands on the bead's board in the yard's web view. A file belongs to its ask: open
another card, and the words and the files wait where they were. The `×` on
an attachment removes it, and so does `backspace` in an empty line, the
last one first.

An attachment that cannot go is marked, pale in a frame of the warning
colour, with the reason under the line, for the same reasons as on a draft.

While an attachment is marked, Enter sends nothing and says so: the note
that goes is the draft as it stands, never the draft less a file. Remove
the marked one and Enter sends the rest. A note with a file needs words:
without them Enter says so and sends nothing. An answer carries no file:
with a pick or a recommendation Enter says so and sends nothing — remove
the file, pick, and send the answer. A decline carries no file either, and
a secret, a run, or a taken-back ask takes no note, so a file dropped on
its card is not attached. A send that fails puts the words and the files
back with the ask. A file the yard took before the send failed stays in
its store, named by no note, until `yardr store prune`. A yard whose yardr
is too old for a note with files says so, and the note waits where it was.

**No yard.** Where no yard was ever made at this run's place, the window
asks one question a screen until a conversation opens, with no rail, no
tiles and no list beside it. Esc goes back a screen, and at the first does
nothing. While it is not known yet whether there is a yard, it says
"Looking for the yard".

1. **Sign in to yardr** (`1 of 3`) asks for your account at my.yardr.dev, by
   its email and password. It reaches your yard from your phone and keeps
   any hosted yards; a yard on this computer needs none, so "Not now" goes
   on without it. "Make an account" turns the screen into a form for an email
   and a handle, the name your yard's web addresses have you by. my.yardr.dev
   mails you a code of six digits, good for an hour, which you type on the next
   screen with a new password, and you are signed in. An email that has an
   account already gets no mail, and the window cannot tell you so. "Send a new
   code" mails another, and Esc goes back to the form, where a mistyped email
   can be put right. A password that is refused is typed again with no new
   code, for 15 minutes; after that "Choose one in the browser" opens
   `https://my.yardr.dev/account/recovery`. What was typed is kept in no file.
   A my.yardr.dev from before the code mails a link instead, whose page sets
   the password, and you sign in here afterwards. Where it does not answer,
   "Make it on the web page" opens `https://my.yardr.dev/signup`. The sign-in
   is held in
   footplate's memory until it quits, in no file and no setting. For a yard on
   this computer it does little yet: "Use it from your phone" starts past its
   account, and the yard is still approved on the web page.
2. **Where should your yard run?** (`2 of 3`) has two rows. "Make a yard
   here" makes it on this computer: [Setting up a yard
   here](#setting-up-a-yard-here), whose `3 of 3` is the agents. "Connect"
   goes to a yard that exists, below. At its foot the socket, the error and
   the hint at `yardr status` hide under "details", shut at first, which a
   click or `d` opens.

Where other yards are listed, "Switch yards" on these screens opens their
menu. Each of them goes on asking for the yard that is not there: trying
again starts nothing.

**Connect to a yard that exists** offers three ways, each of which opens its
fields under its row:

- **Another yard on this computer** asks for a name and a socket path. This
  run's socket is filled in; change it to another home's yard socket (`<its
  home>/.yardr/yard.sock`). There is no pairing.
- **A yard at an address** asks for a name, the address and the code its
  operator reads you. This pairs footplate as a *device* of one user of that
  yard, as "[A yard at an address](#a-yard-at-an-address)" has it. It is not
  yardr's peer pairing, which links two yards to each other and stays a
  command of the terminal.
- **A hosted yard** asks for the edge's one origin, which of the account's
  yards there, and the account's email and password. With an account signed
  in, the origin is filled in and the email and password are not asked for:
  the sign-in that is held is used, at the edge it was made at and at no
  other. The road goes on to pairing the device, on the same screen, as "[A
  hosted yard](#a-hosted-yard)" has it.

**A yard that is away.** Where the home holds a yard that is only stopped,
the window says that, and Start in the head starts it. Anywhere else (a yard
at an address, a device that is not let in, any yard on Windows) it says what
is wrong and names where it looked. While it is trying, the window tries
again, waiting longer between tries: trying again starts nothing, and what
the head reads starts nothing either: `status` starts no server. When the
server comes back, the conversation that was open is open again. Under those
words stand the same three ways, as "open a yard on this machine", "pair with
a yard at an address" and "open a hosted yard".

The three ways are the settings' own entries, "add a yard of this machine",
"add a yard at an address" and "add a hosted yard", in the same fields with
the same rules: Enter or the
button adds the yard to the settings' list and opens it, what keeps it out
of the list is said under the fields, and Esc leaves them. They are not
offered in a window of the one yard `FOOTPLATE_YARD` names, which has no
list to add to. None of the three creates a yard or starts one. Where
the yard that is away is one at an address, "pair again" stands under the
ways on their edge, apart from them: it rights the yard that is away,
where a way opens another. Where
the yard that is away answers while a way's fields are open, the fields
and the screen stand until `esc` leaves them, and the screen says the
yard answers again: what is typed stays in the field.

## A yard at an address

The window shows one yard at a time, of the several its settings keep:
one of this machine, by its socket, as above, or one
on another machine, at the address of its listener (the yard's setting
`hook_addr`, or what stands in front of it). There it is a *device* of one
user of that yard, as `docs/api.md` ("Over the network") and
`docs/users.md` ("Devices") of the yardr repository have it: the same
calls, stream and images under `<address>/user/`, each request with
`Authorization: Bearer <the device's token>`, and `GET /user/me` for who
the token is. Under your name the head names the open yard as the settings
list it, and the settings say the whole of it: `this machine's yard`, or
`the yard south at https://mac.example.net, as its device laptop`.

**The yards in the settings.** The settings keep the yards the window
shows, each as a card with its kind ("on this machine" or "paired"), how
it is reached, whether it is the open one, and what waits in it, with
"open" and a … menu holding "pair again", "rename" and "remove" (and the
sign-in again of a hosted yard). A file that names none has one: `this
machine`, the yard at this run's socket. A rename keeps the yard's reach,
its files and what was written for it. "add a yard of this machine" takes
a name and a
socket path, for another home's yard (`<its home>/.yardr/yard.sock`), and
needs no pairing; this run's socket stands in the field to begin with. That socket is trusted as that yard: footplate accepts
what it says and sends there what you type for that entry, including secret
answers. It uses no token for a socket. Drafts, ask words and approvals stay
with their entry, so material typed for another yard does not go there.
"add a yard at an address" pairs directly with a yard: it takes a name, the
address and a code. The yard's operator opens a pairing for the device and
reads you both:

    yardr user device pair <user> <device> --url https://mac.example.net

Type them and press Enter, or "pair". What the pairing's QR code holds,
`<address>#<code>`, can be pasted into the address as it is; with no name
the yard is called by its address's host. footplate sends the code once
(`POST <address>/user/pair`), is answered with the device's token, keeps
it, and opens that yard. A yard that speaks the sealed channel prints a
fourth field in its QR code, its channel public key (`…#<channel>`):
with it the code is redeemed sealed, inside a Noise handshake to that
key under a channel key pair footplate makes for the yard, and neither
the code nor the token it buys crosses readable (see "Sealed calls").
A fourth field that is no channel key is refused before anything is
sent, and the code is still good. To pair through a hosted edge, use the
sign-in flow below: there a code typed or read aloud, with no QR and so no
key, is redeemed through a PAKE, which seals the pairing as the key does.
At a direct yard it stays a code alone, as it was: the
yard takes sealed calls down its link alone, so a key pinned there would
be pinned for nothing. What the yard says of a code is shown under
the fields: that it is not the code (the yard counts a wrong one, and its
fifth ends the pairing), that no pairing is open, that the code was used
up and the device could not be added. Nothing changes then: the window shows the
yard it showed. A name another yard has is refused before the code is sent,
since the yard uses a code up.

A paired yard is called with this device's own token, so your picks and
approvals there count as yours, where over a peer link you only see what
the link carries and an approval never crosses. Each yard is paired on its
own, with a token of its own.

**Switching.** The chip at the rail's head is the switcher: a
click on it, or `cmd+y` (`ctrl+y` on Linux), opens [the yard's menu](window.md#the-rail),
which lists the yards under the open one's Config, each
with its kind and its address, or that it is not reached and why, and a check
on the open one. The number at the row's right counts the mail and the
decisions; its tooltip says what waits in words (`2 mail, 1
decision, 3 to move`, the last for the beads parked for your move, or
`nothing waiting`).
The arrows move, Enter opens, esc leaves, a click on a row opens it, a click
outside the menu shuts it and goes no further, and `cmd+1` to `cmd+9` open
the yards in the list's order from anywhere. Every
yard of the list is followed from the start, each by a connection of its
own: its counts change as its mail, asks and notices arrive, and a switch
shows it as it stands, with nothing read anew. Nothing of a yard that is
not open is shown or marked read. One yard that is away, or that no longer
lets this device in, changes nothing of the others, and one that is away is
asked again every few seconds by itself. The yard that was open is the one
the next start opens.

What you wrote and did not send stays with the yard it was written for: the
line's text, what is attached, and the words typed on a card are kept for
each yard and are there again when it is open, and none of it can be sent
from another yard. A mail that is on its way when you switch goes to the
yard it was written in; if that yard refuses it, it is back in that yard's
draft and the open one says so. Nothing typed of a secret is kept across a
switch.

**Where they are kept.** The yards are in the settings file (`yards`, each
with its `name` and its `socket`, or its `address` and `token_file`; `open`
is the one to open). A token never is: each paired yard has a file of its
own, by default `yard-<name>.token` beside the settings, written with mode
0600 and replaced by the next pairing of that yard. `token_file` is a bare
name, for a file beside the settings, or a whole path; no two yards may
have the same one, and two of a file edited by hand that do are refused,
both, until they differ; the settings file itself is no yard's token file,
and two yards of one name in a file edited by hand are told apart when it is
read (`mac`, `mac 2`). Removing a yard deletes a bare token file only when
footplate wrote it for a pairing and no other yard names it. An existing
file it did not write, a link, and a file you named by a whole path are left
alone. The device itself stays at the yard until its operator removes it
(`yardr user device rm <user> <device>`), and the settings say so. It is a
file on macOS too, not the Keychain.

A sealed pairing, by a QR's key or by a typed code's PAKE, keeps a
second file beside the token's: the token
file's name with `.key` after it (`yard-mac.token.key`). It holds this
device's channel private key for that yard, footplate's marker, the
yard's channel public key it pinned, and the yard's address, and is
read under the token file's rules: a regular file, yours alone, of
the yard it names. It stands and falls with the token file: removing
the yard deletes it where the token's file is deleted, and a pairing
again replaces both.

A token is for the yard that gave it. The first time a token file is opened
for a yard, footplate writes that yard's address under the token, and from
then on the token is sent to that address alone: with another address, in
the settings or in `FOOTPLATE_YARD`, the yard is refused and nothing is
sent, until the device is paired there. A pairing writes a private marker
and replaces the file. If footplate cannot save an address for an older
token file, it refuses to send that token until the file can be written or
the device is paired again. Reading follows a link and requires its target
to be a regular, private file; pairing replaces a link itself and leaves
its target alone. A direct non-regular file, such as a directory or socket,
is refused before pairing.

A settings file from before there were several yards is read as it was:
`remote` with an `address` is a paired yard, called by the address's
host, with `yard.token` beside the settings as its token file, and it
opens as before; `this machine` is listed after it. Anything else is
`this machine` alone. The next change writes the list.

**By the environment.** Two variables name the one yard of a run:

    FOOTPLATE_YARD=https://mac.example.net FOOTPLATE_TOKEN_FILE=~/.config/footplate/mac.token footplate

`FOOTPLATE_YARD` is the address. The window is of that yard alone then: the
chip's menu holds its Config and its name, with no other yard to open or add,
and the settings say so and list no yards.
`FOOTPLATE_TOKEN_FILE` is the file its token is read from, a token as
`yardr user device add` printed it on one line, or the file a pairing wrote;
without it that is `yard.token` beside the settings, and a pairing in that
window writes the same file. If that path is also used by a listed yard at
another address, footplate refuses to use it for both; name a separate file
with `FOOTPLATE_TOKEN_FILE`. It names no yard by itself, and without
`FOOTPLATE_YARD` it says nothing: a yard of the settings is opened and
paired with its own token file, never the environment's. (Before there were
several yards it also applied to the yard the settings chose. A yard whose
token lived only in that file opens as not paired now: pair it again, or
name the file as the yard's `token_file`, whole.)

**What is refused, with the reason, before anything is sent:**

- an address that is `http://` and whose host is not this machine
  (`127.0.0.1`, `::1`, `localhost`). yardr does no TLS: a proxy or a tunnel
  of the operator's stands in front of the listener, and the yard cannot
  tell from the inside whether one does, so the rule is the client's. The
  token, and a pairing's code, would cross the network for anyone to read.
  Over `https://` the certificate is checked against the roots this system
  trusts, for the address's host;
- a token file that anyone but you can read or write (any bit of mode 077):
  whoever reads it calls the yard as you. `chmod 600 <file>` and start
  again. A file that is missing, or holds no token, is said too. Windows
  has no mode to read: see [Windows](windows.md#windows);
- a token whose file names another yard's address than the one it would be
  sent to: pair the device with this yard;
- a token file that cannot be bound to an address, or is not a regular file;
- a socket of a yard of this machine that is no whole path, in a settings
  file edited by hand.

A yard that is refused is not tried again: the window says why, and the
settings, or `cmd+1` to `cmd+9`, open another.

**"This device is no longer let in."** The yard answers 401 with
`WWW-Authenticate: Bearer` when the token is not a device's: the operator
removed the device (`yardr user device rm`), or the token is another
yard's. That does not pass by itself, so footplate says so and stops
asking: no call, no stream, until the device has a token again. "pair
again" under the ways opens the settings on that yard, for a new code. A
yard that has no device at all answers 404 under
`/user/`, to a token as to none, and so does an address that is no yard's
listener: the window says that, offers the same, and goes on trying every
3 seconds, since a proxy that is being set right answers so too. When
nothing answers at the address it says so, names the address, and tries
again.

**"A gateway turned the request away (401), which does not mean this
device is out."** Only the yard's own answer says the device is out. A 401
that carries neither its `WWW-Authenticate: Bearer` nor the edge's
`X-Edge-Refusal: session` was answered by something else, and says nothing
of the device: it stays paired. A read that meets one is said with those
words, and the window, which is told the yard cannot be read, tries again
every 3 seconds as it does a yard that is slow, instead of stopping.

What a device reads and writes, and how it is taken back, is the yard's:
`docs/users.md` there. In short, it reads what any user of the yard can
and writes as its user, marked `via <device>`; a token does not end until
the device is removed.

## A hosted yard

A yard behind the hosted edge, at the edge's one origin, is paired as a
yard at an address is, with a sign-in first. "A hosted yard" on the
[first screens](#what-it-talks-to), or "add a hosted yard" in the settings,
asks for the origin, which of the account's yards there, and the
account's email and password, in the window: no terminal, and no token
pasted anywhere. An account signed in to on the first screen is not asked for
again at its own edge. Empty is the account's own yard. Signing in keeps the
session in a file of the yard's own beside the settings, mode 0600 as the
device's token is, with the edge's address under it; the settings keep the
file and the signed-in account, never the session. The road goes on to
pairing the device from what the yard shows on its own screen, then to
the yard's conversations, with the signed-in account under the yard's name:
in the head's line, in the whole telling the settings say, and on the yard's
row. The edge's pairing page cannot provide a sealed pairing: the edge sees
the code and could rewrite the QR, so the pairing is of what the operator
opens on the yard's own screen, a full QR or its code, and a member's is of
the QR alone.

Every sealed call to a hosted yard carries the session token in
`X-Edge-Token`, which the edge checks before the call reaches the yard,
and names the account's yard in `X-Edge-Yard` where needed. The device
token is inside the sealed call and never reaches the edge. For a QR
pairing, the code and the token it buys are sealed in the Noise handshake;
for a typed code, they are sealed by the PAKE. In this signed-in hosted-yard
flow no code is sent plain through the edge. The
full QR's fourth field pins the yard's key, and the code is redeemed inside
a Noise handshake to it. A QR may also name which of the account's yards it
is for, as `<address>#<code>#<yard>`; pasting the whole QR pairs that yard and
names it in `X-Edge-Yard` from then on. A refused session and a refused device
are told apart on screen, and neither is tried again: the edge refuses a
session it does not know with 401 carrying `X-Edge-Refusal: session`, and
the window says to sign in again; the yard refuses a token that is not a
device's with its own 401, which the edge passes through byte for byte
(it carries `WWW-Authenticate: Bearer`), and the window says to pair again.
A 401 with neither header is neither refusal and is tried again, with
the words above. "sign in again" stands under the words
and on the yard's row in the settings; where the session is what is out,
pairing again is not offered, since it helps nothing. Removing the yard
deletes its session's file with its token's, where footplate wrote them;
the session itself stays signed in at the edge until it expires or is
revoked, and the device stays at the yard until its operator removes it.

**A typed code.** A QR is not the only way. A code read from the yard's own
screen or terminal, or aloud by its operator, is typed with no fourth
field, and is redeemed through a PAKE in place of the key: SPAKE2 in RFC
9382's P-256 suite, which the yard of yardr pins, run here by pakery's
`Spake2P256` (the library states no audit, so none is claimed for it).
It is three posts to the pairing path with the session beside each. The
code is the password and never crosses, and the device's channel key and
the yard's cross under the key the run derives, so the edge reads neither
of them, nor the token. Whoever carries the run, and may rewrite it,
gets one guess at the code in it, which the yard counts as any wrong code
(the fifth ends the pairing), and no way to test a recorded run against
other codes later. The device makes a key pair of its own for each run,
and sends nothing that holds it until the yard has shown that it holds the
code. The yard's key that it pins is the one the sealed answer carries, as
a QR's key would have been, and the yard is sealed to this device from
then on.

A yard with no channel key, or older than the PAKE, takes no typed code:
that is said, with the code unspent and nothing plain sent after it, and
its operator updates yardr or opens the full QR. A run that ran out, or
was replaced by another, is begun again with the same code.

This holds only where the code never crossed the edge. The edge's own page
shows a member a code that the edge reads, and a PAKE on it would sit with
the edge as either end. So a member yard's typed code is refused before
anything is sent, a member pairs by the full QR alone, and nothing here
counts a pairing the edge opened as covered.

A yard of another account's, one the account is a member of, is named in
the yard field as the edge names it, `owner/yard`, and stands marked
"member of owner's yard" wherever it is listed. A member signs in with
their own session, then pairs this app from a QR the operator opens on the
yard's own screen. The edge's pairing page cannot establish the sealed
channel: the edge reads or can rewrite the code and key shown there. The
member asks the operator for the full QR and pastes it into the form; its
fourth field pins the yard's channel key, and the code is redeemed inside
the Noise handshake. Without the fourth field, a typed code included,
footplate refuses before sending the code: the edge reads the code it
gives a member, so no PAKE on it seals this device. The session and
`X-Edge-Yard: owner/yard` still name
which hosted yard to reach, but the edge never receives the device token
or the pairing code as readable data. The device calls as the yard user
the QR pairing names from then on.

A request that fails, at a hosted yard or any other, leaves one line on
stderr and in footplate's own log (below), so that it can be found in the log
the edge keeps of its own requests: the edge echoes its id for a request in
`X-Edge-Request`, and the line names it, `none` where the answer carried none
or never came:

    footplate: call failed: request=r-3f9a2c4d81b07e5a6c1d9e02 method=POST path=/call/Flows outcome=timeout status=none timeout=30s

`outcome` is `timeout` (a wait ran out), `down` (nothing answered, or the
answer was cut off), `refused` (the yard or the edge said no) or `unreadable`
(what answered is no reply). `status` is that of the answer's head, where
one came. `timeout` is the wait set on the step that failed: the connect's
10 seconds, else the request's own, which is 30 for a call. Every try that
fails leaves a line, so a GET asked again after a timeout leaves one for
each, and so does a call that a server replacing itself refuses and that is
made again. A request that answers leaves none, nor does a reply that came
whole and is not the shape asked for. No token and no body is in a line.

An app started by the Finder or by launchd has its stderr on `/dev/null`,
and a Windows release has none, so the line is kept in a log of footplate's
own as well, led by the time it was said:

    2026-10-26T21:47:03.512+01:00 call failed: request=r-3f9a2c4d81b07e5a6c1d9e02 method=POST path=/call/Flows outcome=timeout status=none timeout=30s

The time is the person's own clock, with its offset, to the millisecond. It
is when the call gave up, so a timeout began its `timeout` earlier; where the
edge gave no id (a connect that failed, a head that never came) it is what
the edge's own log is found by. The log is
`$XDG_STATE_HOME/footplate/footplate.log` when `XDG_STATE_HOME` is set,
`~/Library/Logs/footplate/footplate.log` on macOS otherwise, and
`~/.local/state/footplate/footplate.log` on Linux otherwise; on Windows
`%LOCALAPPDATA%\footplate\footplate.log`, and nothing else. A relative
`XDG_STATE_HOME` is ignored. A line that would take the file past 1 MiB moves
it to `footplate.log.1` first, in the place of the one before, so between 1
and 2 MiB of lines are kept once the log has grown so far. A line that cannot
be kept is said so on stderr, and the call that failed is no more failed for
it. The log stays on the machine: footplate sends it nowhere.

The sign-in is Kratos's API login flow at the origin's `/kratos` path, as
a native client uses it: one flow is opened
(`GET /kratos/self-service/login/api`), and the password method answers it
(`POST /kratos/self-service/login?flow=<id>` with the email and the
password). The password goes to the typed origin alone: the flow's own
action is not followed anywhere else, and no redirect is. An `http://`
origin off this machine is refused before anything is sent, as a yard's
is, so a password crosses the network only over `https://` or to this
machine. A flow the edge forgot meanwhile is opened once more; one that is
forgotten twice is said. The password is in the request's body and in
nothing else of footplate: no field once it is sent, no file, no setting,
no error and no log.

**Sealed calls.** A hosted yard this device paired with sealed —
its pairing's words held the yard's channel key, or a typed code's run
answered it, and the key file
beside its token reads for it — is never called in the clear. At the
yard's opening footplate runs a Noise handshake to the pinned key
(`POST <origin>/user/e2e`, naming no call); every call from then on
is sealed whole — method, path, headers and body as one inner call —
under a call id minted for it, and its answer is opened against that
call alone: an answer of another call, a gap, a replay and a
truncation are each refused. The stream is one long-lived sealed
call, opened record by record as its events cross, past the empty
beats the edge writes on it. The device's token never crosses on a
sealed call: the handshake, and what it pins, is the credential.
The switcher's and the settings' yards say a yard so held is
"sealed to this yard".

Two ends are said in words, and neither retries in the clear. A
handshake that does not open — the key pinned is not the yard's, or
the yard does not speak the channel yet — says "The yard could not
be reached sealed; update or pair again.", and no plain call is sent
after it. A handshake the yard refuses bare is a yard that no longer
pins this device's key: the device reads as no longer let in, as a
removed plain device does, and pairing again is the way back.

A call the yard refuses bare names a session it no longer holds: the
yard keeps its sessions in memory alone, so every restart of its
server forgets them, and it drops one that sat unused for a day. The
call says nothing of the device, and the yard served none of it, so
footplate discards the session, makes one new handshake at once and
sends the call again on it where the call only reads; the stream is
opened again after the last event read. The person is told nothing.
A call that writes is not sent again: the outer 401 is not sealed,
and the edge could say it of a write the yard served, which sent
twice is the replay the channel refuses. It fails as a gateway's 401
does, and the next call makes the new handshake. Only the new handshake says
whether the device is let in: refused bare, the device is out, as
above; failed for another reason (the edge or the yard's link down),
it is tried again later, as any yard away is. A call refused bare
again on the session just founded for it gets no second handshake at
once: it is tried again later, as a gateway's 401 is, and never reads
as the device out by itself. A yard paired plainly, and every
yard reached direct or by its socket, is called as before: the yard
takes sealed calls down its link alone.

## yardr, a dependency

yardr is the core and footplate a client of it, so footplate treats it as it
treats herdr or any other program it needs: it uses the yardr on this
machine, and where there is none it offers to run yardr's own installer. It
keeps no copy, and neither downloads nor checks yardr itself.
`src/fetch.rs` is the mechanism.

It looks in this order, by whole path, and takes the first that runs:

1. `<home>/binary` of the local yard (the directory of its socket), which the
   yard writes for the yardr that runs it. A file that is missing, or holds
   anything but one whole path to a program, is no answer.
2. `~/.local/bin/yardr`, where yardr's installer puts it.
3. `yardr` on the PATH footplate was started with.
4. Your login shell (`$SHELL -l -c 'command -v yardr'`), asked once and given
   five seconds: an app opened from the Dock has none of your shell's PATH. A
   shell that fails, hangs or answers with anything but a whole path has not
   found it, and a shell that hangs is stopped with what it started.

These four read and nothing else: they fetch nothing and write nothing. A
yardr that is found is used as it is. Nothing checks it, compares versions or
asks what the latest is. The first run looks when it starts, and [the switch
in the head](#starting-and-stopping-the-yard) when the window opens a yard of
this machine, until it has its yardr for this run of footplate.

**None found.** The switch says so and offers "install yardr"; in the first
run the press on "Make a yard here" is that word already. On your word
alone, footplate reads `https://yardr.dev/install.sh`, from that
one host and over TLS, not following it anywhere else, and runs it as a maker's
installer: from a directory of footplate's own that nobody else can write to,
with no shell around it and nothing to read, showing what it prints, and gone
afterwards. The script checks what it installs (`install.sh` in the yardr
repository); footplate has no checksum for the script itself, so that host is
what is trusted, as it is by anyone who pipes it to a shell. Then step 2 is
looked at again. A failure shows what the installer said and offers to try
again.

**The yardr an older footplate kept** stood in a `bin` beside the
[settings](window.md#settings), with a `yardr.version`. Where it is there and the four
steps find nothing else (a `<home>/binary` that names it counts as nothing
else), it is moved, once, with no click: copied to `~/.local/bin`, `daemon
install` run again from there on each yard of this machine with a login
service, since its unit names the old path, and only then the old `yardr` and
`yardr.version` removed. A failure leaves the old one running and says so,
beside the switch and in the first run. If no service was moved, the copy is
removed and the move is tried again at the next start. If some services were
moved before a failure, the copy and the old one both stay, as each is what a
service starts.

Updating yardr is not here: that is yardr's own. Windows has no yard of its
own, so it finds and installs none.

## Setting up a yard here

"Make a yard here", where the [first screens](#what-it-talks-to) ask where your
yard should run, takes a person from no yard to talking with the yardmaster, and asks them to type no
command. Each step runs the yardr on this machine, with `--json`, and shows
what it answers; where yardr refuses, its own words are shown. The list of
commands is yardr's: `docs/setup.md` of its repository, "For a program that
drives the first run". The yard is this run's own: the home its socket is
in, which every command is told (`--home`).

| Step | What is shown | What is run |
|---|---|---|
| Getting this computer ready, in the row "On this computer" | your press on "Make a yard here" is the yes to yardr and to herdr, so nothing more is asked: a line for each, "Putting yardr on this computer" and then "yardr is on this computer", with what the installer prints under it. What failed is said in its own words, with "try again". Where yardr names no file for herdr, its row says how it is installed by hand, and the computer is looked at again until it is there | the lookup and the installer [above](#yardr-a-dependency); `yardr doctor --json`; herdr [fetched](#how-a-missing-program-comes); on a Mac without git, `xcode-select --install`, asked once and waited for by nothing |
| Your agents (`3 of 3`) | the agents on this computer, and under them the ones that are not. You sign in to one or more, install others, and press "Go on". [Below](#your-agents) | `yardr harness login <kind> --json`, answered on its input; on "Go on", `yardr init --harness … --operator … --yardmaster yardmaster --style guide [--model …] [--signed-in <kind>]…`, which creates the yard and tells it of each sign-in made here (a yardr from before that flag is asked once more without it), and then `yardr up` |
| Start the yard | only for a home that has a yard already, which does not run: nothing is created over it, and it has no step for the agents. "start the yard"; what could not be started, each with the one thing to do, in yardr's words | `yardr up` |

Then the first run is gone and the window has the yardmaster's conversation,
with the keys in its line. A new yard's yardmaster writes first: it greets you
and asks what you want to hand over, so the first folder and the first piece
of work are said there. A phone is paired later, from
[Pair a phone](window.md). "← Where your yard runs" and Esc go back to that
screen; what was made stays, and taking the way again goes through the steps
anew, each of which is safe to repeat.

A missing git keeps nothing back: only a folder that is a git repository
needs it.

### What the yard is created with

| What | The default | Changed later |
|---|---|---|
| your name, as the yard's operator | your login name; `me` where there is none, or where yardr takes no such name (`jo@corp.example`) | not in footplate |
| the yardmaster's name | `yardmaster` | not in footplate |
| the yardmaster's model | the one yardr recommends for the agent that runs the yardmaster, or that agent's own choice where it recommends none | on its conversation |
| how agents work with you | "Guide me" | in Config, under Agents & you |
| the line about you | empty | in Config, under Agents & you |

From there on every command of the first run acts as you (`--actor <your
name>`): the yard's operator is who its settings belong to.

### Your agents

Each agent is a row: its name, whose page you sign in to it on, how far it is
(installed, signed in, in use), and one button.

- **On this computer** has "Sign in". It opens under its row what yardr asks
  for: the ways to sign in as buttons, the page as a button, under the
  sentence to read first where yardr has one, the code the page gives in a
  field or, for a device sign-in, the code to type on the page, large and with
  "Copy" beside it, and the question before the one call that proves the
  sign-in, which costs a model call. One sign-in is underway at a time:
  starting another ends it. One that failed says why at its row, and is tried
  again there. One that is made and whose agent then did not answer counts,
  with yardr's words under it.
- **Already signed in** is for an agent you use here already. footplate cannot
  know that without a call that costs you, so the row says it is your word. An
  agent yardr cannot sign in for you (opencode) has this and no "Sign in": it
  needs a terminal once.
- **Not on this computer** has "Install", which [fetches it](#how-a-missing-program-comes);
  the row then moves up. Where yardr names no file for it here, the row says
  how it is installed by hand, and the computer is looked at again until it is
  there.
- One that cannot be used on this machine has yardr's sentence why in place
  of a button (doctor's `unavailable`: Copilot, on a computer with no password
  store).

The first agent you sign in to runs the yardmaster. "Run the yardmaster on it"
at another gives it to that one.

"Go on" needs one agent signed in. It creates the yard,
with [nothing asked](#what-the-yard-is-created-with), starts it, and opens the
yardmaster's conversation. What yardr refuses stands above the button in its
words, and pressing again does what is left: a yard that is created is not
created twice, and from then on nothing more is installed and the yardmaster
stays where it is. The other agents you signed in to are in Config, under
Providers.

An agent is named as its maker names the program where that holds the name
people know (Claude Code, Copilot CLI), and else by that name with the
program's behind it: ChatGPT (Codex), Gemini (Antigravity). They stand in the
order of doctor's agents with a `known_as`; an installed one that has none
(opencode) comes after them. An installed `gemini`, Google's older program, has
no row: Gemini is run with Antigravity. A program that answers an agent's
version flag as another (a `claude` that is not Claude Code) does not count as
installed. One whose version flag failed or did not answer does. The row says
either. A yardr that sends no `known_as` has a row for each agent that is
installed, and only where there is none, the ones it names.

### How a missing program comes

yardr says, per program, in doctor's JSON:

- `fetch`, where yardr pins a file for this machine: one file at its
  maker's own address, of one version, with the size and the SHA-256 it had
  when yardr's makers verified the way (`docs/doctor.md` of the yardr
  repository, "A program fetched"). That is herdr, and the harnesses yardr
  has a file for on this system.
  herdr is fetched with no click, and an agent by "Install" on its row.
  Either follows that page's six steps: a program
  that is at its place already is not fetched; the file is read over https,
  to its named size at the most; it is kept or run only when its size and
  checksum are the named ones; of an archive the one named member is taken,
  and an archive holding anything else is refused; a maker's installer
  (Claude Code's) is written to a directory of footplate's own that no one
  else can write to, run with yardr's arguments and nothing to read, and
  removed; every other program is moved to its place, mode 0755. The place
  is under your home, `~/.local/bin` for all three, and is refused where it
  is not, as written or by a link on the way.
- git on a Mac without it comes from Apple: footplate asks once, with
  `xcode-select --install`, which opens Apple's own window, and does not wait
  for it.
- Everywhere else, and for a program yardr names no way for: the row says
  how it is installed by hand, in yardr's words, with a button for its
  maker's page where the words name one.
  Where yardr names the command to paste (`command`: herdr's, on a machine
  it pins no file for), "Copy" stands beside the words and puts that command
  alone on the clipboard, and the step says "Copied." The words wrap in the
  column, and "Copy" goes under them where it has no room beside them.
- A program on PATH under a harness's name that answers its version flag as
  another program (`docs/doctor.md`, "A program that answers as another"):
  doctor reports the harness not found, with `path` the program that
  answered, `version` holding `not_harness` and what it printed, and the
  way to get the real one. The row says "the claude on PATH is not Claude
  Code", which program it is and what it printed, and offers the real one as
  it does for a harness that is missing. herdr starts the first program of a
  name on PATH, so a Claude Code fetched to `~/.local/bin` behind it never
  runs: where the file at the fetch's place stands already (a file that
  runs, or a link to one), the row offers no second fetch, which would find
  it there and do nothing, and says that the other program is first on PATH.
  That file is looked at with each check. A harness whose version
  flag failed or did not answer (`fails`, `hangs`) stops nothing: it is
  installed, with a warning, and a session started on it shows what is
  wrong. A state footplate does not know is read as a harness that answers.

**What this adds to what footplate reaches.** yardr's own site apart,
a fetch reads from the address yardr names and from wherever that
address sends it on to, five times at the most and never off https: a
maker's release address answers with its storage's. Nothing is trusted
for where it came from. What is trusted is the checksum, which came inside
the yardr whose signature was verified. herdr publishes no signature of its
own, so for herdr that checksum is all there is; and Claude Code's installer
downloads its version again itself, so the checksum is of the installer
that is run. footplate opens a page on the web in your browser, an
`https://` address only: a maker's page from doctor's words, and the page a
login names.

**The PATH of what is started** is made from data, not by a shell: the PATH
footplate was started with, and after it the directory of each place doctor
names, where your login shell finds a program that the PATH lacks
(`login_shell_path`) and where a program is fetched to. Doctor is asked
again with it, and then finds them. footplate writes no file of your shell's.
The login shells in all of this are doctor's own, which it runs once for a
program missing from the PATH, and the one question that [looks for yardr
itself](#yardr-a-dependency).

**What footplate starts**, all of it, each with its arguments and never
through a shell:

| It starts | For |
|---|---|
| the `yardr` on this machine, by its whole path: `doctor`, `init`, `harness login`, `up`, `edge status`, each with `--json` | the steps above |
| the `yardr` on this machine, by its whole path: `doctor` (once per run of footplate, for the PATH above; its one login shell with it) and `status` when a yard of this machine is opened, with no click; `up`, `down`, `up --login`, `daemon uninstall` on a click; each with `--json` | [the switch in the head](#starting-and-stopping-the-yard) |
| a maker's installer that yardr names, on a Mac (Claude Code's `install <version>`) | "Install" on an agent's row |
| yardr's installer, `https://yardr.dev/install.sh` | "Make a yard here", or the switch's "install yardr", where there is none |
| your login shell, `$SHELL -l -c 'command -v yardr'`, under a timeout | [looking for yardr](#yardr-a-dependency), where the first three steps found none |
| `/usr/bin/xcode-select --install`, on a Mac | the first run, once, where git is missing |
| `notify-send`, on Linux | a [notification](window.md#notifications) |

It never runs anything as another user, types into a pane, starts herdr's
server itself (that is `yardr up`'s), or drives a harness login: that login
command is yardr's to hold, and footplate shows what it asks for. A code
from the harness's login page is passed to yardr's input as it is typed and
is in the field no longer; it is in no file, no setting and no error. The
credential that login makes is the harness's own, kept where the harness
keeps it. A hosted-yard sign-in goes to the edge's Kratos API as described
in [A hosted yard](#a-hosted-yard); it starts no process.

### Your terminal

footplate finds the programs in `~/.local/bin` by itself, and changes no file
of your shell's. To have them in a terminal too, add the line for your shell
to its startup file (zsh: `~/.zshrc`; bash: `~/.bash_profile` on a Mac,
`~/.bashrc` on Linux; fish: `~/.config/fish/config.fish`):

```sh
export PATH="$HOME/.local/bin:$PATH"     # zsh and bash
set -gx PATH $HOME/.local/bin $PATH      # fish
```

### Trying the setup without touching your yard

Set `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `YARDR_HOME` to a
temporary directory before opening Footplate. This keeps its settings, the
installed yardr, the new yard, the desktop entry and any fetched prerequisites
under that directory. The restricted PATH also keeps the test from using
programs already installed in your usual home:

```sh
scratch="$(mktemp -d)"
mkdir -p "$scratch/home" "$scratch/config" "$scratch/data"
HOME="$scratch/home" XDG_CONFIG_HOME="$scratch/config" XDG_DATA_HOME="$scratch/data" YARDR_HOME="$scratch/yard" \
  PATH="$scratch/home/.local/bin:/usr/bin:/bin" ./target/debug/footplate
```

After closing Footplate, stop the test yard and its Herdr server if you
completed setup, then remove the temporary directory:

```sh
if [ -x "$scratch/config/footplate/bin/yardr" ]; then
  HOME="$scratch/home" YARDR_HOME="$scratch/yard" \
    "$scratch/config/footplate/bin/yardr" down --yes
fi
if [ -x "$scratch/home/.local/bin/herdr" ]; then
  HOME="$scratch/home" PATH="$scratch/home/.local/bin:/usr/bin:/bin" \
    "$scratch/home/.local/bin/herdr" server stop
fi
rm -rf "$scratch"
```

## Starting and stopping the yard

Under the yard's line in the head, one status row (on macOS, in the band
at the window's top, beside the traffic lights): a coloured dot, the
yard's state, read from `yardr status --json`, and Start or Stop at its
right end, which run `yardr up` and `yardr down`. Each state names the
yard, so that the row is not read as a crew member's. The yard answers:
Yard running. Nothing runs: Yard stopped. Between them, Yard starting
while it is started, Yard stopping while it is stopped. Where a start could not start
something, the head says that in yardr's words, with Start to try again.
Start and Stop are safe to repeat, as `up` and `down` are. Where the home
holds no yard there is no head: the [first screens](#what-it-talks-to) offer
making one. Reading the switch starts nothing.

A yard that answered in this run and is away now is asked again every few
seconds, and the window stays as you left it: the mode, whatever stood over
it (a bead open in full, the Work page, Pages), the open row, how far you
had read and what you had typed. It says so in one quiet line, the status
row here, or "Reconnecting…" at the top of the view where the yard is at an
address; a view with no list column has the line at its own top. Send is
held, and so are the answers on a card. When the yard is back it is read
again, and what you had stays drawn until what was read takes its place.

For a yard on this machine the window reads `yardr edge status
--json`, which says whether the yard is connected to an edge and asks the
edge nothing. It runs `yardr edge connect https://my.yardr.dev` from one
place alone, Connect in [Use it from your phone](window.md), as the
window's own user, and stops it when that pane is left. yardr writes the
connection itself, once the yard is approved, and nothing before.

Stop first asks `down` without its yes-flag, which stops nothing on a yard
with agents and answers what it would stop. The window asks then: the
agents in the middle of something by name, the idle ones as a count, and
that what they have not committed stays in their worktrees while the turn
they are in is lost. "Stop them" runs `down` again with the flag; "Leave
running", or Esc, stops nothing. With no agent, Stop stops at once and asks
nothing.

In [Config](window.md#config)'s Start at login, listed where the open
yard is one of this machine, "start at login": on, the yard starts at login. Switching on
installs the login services with `up --login`: the daemon's and herdr's
server's. Where the yard is stopped, switching on starts it now as well
as at every login, so the help says that before the click. herdr's is one
service for every yard on the machine, the user's and not the yard's.
Switching off removes the daemon's service; herdr's shared service is
left, and its server still starts at login. Where removing the daemon's
service stops the daemon it ran, the switch starts it again while the yard
runs, so the yard runs on. A yard at an address has no such entry: its
processes are elsewhere. Nor has a system yardr says has no service manager
to write to, nor Windows. The entry stays while the yard is stopped or away,
so a stopped yard can be set to start at login, and started with it.

Every one of the switch's calls names the open yard's home: its socket
minus `yard.sock` as `--home`. This run's yard, whose socket is empty,
takes no flag, so yardr resolves it as footplate did. A yard at an address
has no switch: its processes are elsewhere. A socket that names no yard
home says so, and starts nothing.

The home is the one the settings entry names, and yardr runs on it as you:
Start starts that home's yard with that home's settings, its harnesses and
its agents. List the socket of a home that is yours alone; yardr does not
ask whose a home is.
