# Using the window

What the window shows and the keys it answers to, its settings, About and
Feedback, closing it, and notifications. Part of footplate's manual; the
[README](../README.md) is the front door.

## The window

Decide is a column of what waits on you and a pane with the one card you
picked. The column has the list's one shape, as Chat's and Lines' have: quiet
heads with their counts, each with its fold's chevron at its right, and rows
under them. "Waits for you" heads each open question addressed to you, the
newest bead first and a bead's own questions in the order they were asked,
with how many and how many are new (`3 to answer, 1 new`); each row has the
rust lamp, its question, semibold until you have opened it (the window keeps
which you opened, by yard, in its settings), and under it what it asks, its
depot and how long it waits. Under its rows stand two quiet groups of the
questions that name a default, the option the yard takes as its own answer
if nobody answers by a time (`yardr bead ask --default 2 --by 4h`): such a
question is no wait, so neither group has a lamp or counts in any number
that calls you. "Will take their default" heads the open ones the yard will
take, soonest first, each row its question with the time the yard takes it
at its right (the clock for today, `Tue 9 Dec 15:04` for another day), and
under it the bead and `takes 2 · After Friday` (`takes 1, 3 · The race; The
slow test` for several picks). "Taken by default" heads those the yard took
in the last three days, newest first, each with how long ago and `took 2 ·
After Friday`; one you have picked since is yours, and leaves it. A group
with no row is left out. "Parked beads" heads each bead parked for your
move, newest first (open in a stage a manual group works, you one of its
members or the group listing none, and no question of yours open on it; a
bead stands there or among the questions, never both), with how many wait at
triage and at another stage (`30 to triage, 3 to move`). "Done" heads two
rows: "Put aside" (the asks put aside that have not come back, or `none`)
and "Answered today" (today's, by the day each was asked, since the yard
serves no time of the answer), each of which shows its asks in the pane as
bands. An answered band opens read-only, as the history's rows do. A put-aside
band reads the bead afresh and, while the bead still has the ask put aside,
opens it answerable as an open card is: its options with the recommendation
chosen, `Put aside until <time>` under the question, words, Answer and Decline
(`d`); a pick answers it early, and it leaves "Put aside" for the history's
answers. If the bead read no longer shows the ask as put aside (it came back,
or was answered elsewhere), the card opens read-only with a line saying so.
Where the window runs as the yard's operator, "Yard" heads its own rows
(below). A press on a head
folds its rows, and the open card's row stands under a folded head; a press
on "Waits for you" from Done's rows goes back to the waiting cards.
Only a question that waits opens by itself: the first as you come to Decide,
and the next as you answer one. A parked bead, or a question the yard will
take the default of, opens when you pick it, by a press on its row or with ↓,
and once a parked bead's move is made the next parked bead opens. With no card
open the pane shows a check mark over "Nothing waits for you."; ↓ opens the
column's first card, and ↑ does nothing.
The pane shows the card you picked, alone, centred, from its top: an ask's
card names its bead, its number and who asks on one line over its question;
a parked bead's says its bead, what it asks and its depot, with how long it
waits. The question, its context, its options with the recommended one
outlined and its why inside it, each option's words wrapping inside it, and
its answer row at its foot: what Enter or cmd+enter sends, Ask about this
(`a`), Put aside (`x`) and Decline (`d`). Ask about this opens the
conversation with whoever asked, the card named in the draft. Where nobody can
write to them (the yard itself asked, or a builder whose session has ended) it
reads "Ask the yardmaster" (or "Ask <name>" if the coordinator has another
name) and opens that conversation instead. A question
from someone the link to their yard does not expose cannot be asked about from
here, nor one nobody can speak for in a crew with no yardmaster: a line under
the row says why. A card that names a default says, under
its options and over its answer row, `No answer by 15:04: takes 2 · After
Friday`, and marks each option the yard takes `default` at its row's right
(in a picture tile, on a line under its words), beside `recommended`; the recommended option is still the one chosen. A card
the yard took says `Taken by default at 15:04: 2 · After Friday` where its
answer stood, at the time the yard took it, and offers Change (Enter): the
options open with the standing pick chosen, not the recommended one, and the
one button sends a pick as any answer does, which makes it yours. A pick the
yard refuses there (the bead closed meanwhile, or the card was stale) reads
the question and the bead again, so the card is drawn as the yard has it. On
a closed bead there is no Change, and the card says `The bead is closed, so
the default stands.`: the window knows a bead is closed from the bead's
`status`, which a yard that does not send it leaves open. A parked bead's answer row is its moves,
each with its key, its label and what it does by the stage it enters (`1
Accept to the backlog`, `2 Drop closes it`, `to review` for another stage),
the pick filled, or the first where none is picked; Enter makes only a pick.
The line for the move's note is drawn under the row once `i` asks for it, or
while it holds words. A parked bead has no Put aside: putting aside is an
ask's, and the bead has none. Under an ask's card stand, first, the newest
note a member of the yard's crew wrote on the bead in one faint line (`who:
its first line · when`; none where no crew member noted it, and a builder's
or reviewer's session is no crew member), then the bead's About (its
body as Markdown, folded to its first heading and paragraph, `e` for the
whole bead with its design doc and the beads it is about) and its Activity
(its notes newest first on a timeline, each day named once at its left, the
latest three and then "Show all"). While the card's foot is below the pane's,
the answer row is drawn again pinned at the pane's foot, with the next card's
id and question over it (a press opens it). The arrows step the cards in the
column's order; after an answer or a move the next older card of the same
group opens, or with none after it the first card. The key hint bar under the
pane names the open card's keys, the picks in one cap (`1 2`, `1–4`); a bar
with more keys than the pane holds drops whole keys from its end. `cmd+z` opens
the last ask this window answered under Done, where it can be picked again: the
yard reopens no answered ask.
They are yours to move when you
open Decide, and the parked beads call you with no number. The Decide tile's
badge counts the open questions that wait (none the yard will take the
default of), and the dock's number counts those and the
mail you have not read. The beads to move stand in words, as `6 to move`, in
the tile's tooltip, the switcher's row and the menu bar's. A yard from before
the call has no parked bands: one quiet line in the column says the yard's
yardr is older than the beads-to-move view and the date it needs (9 Nov 2026
or later), in no
red and with none of the yard's own words. Under them, folded, "Decided" with
the answered, declined and put-aside asks and the ones taken back, newest
first. The window reads the open questions alone when it starts and on every
event, so that it fills at once, and reads the history whole once beside
them, in the background: until that has come in there is no "Decided" to
open or to search. It reads it whole again when "Decided" is
opened, and when you answer, give, approve, put aside or decline, so that the
ask lands in it at once; in between it stands as that read left it, and a
question dealt with from another device joins it at the next. Open, the
history stands grouped by the day it was asked, with the
outcome's icon first on every row, and look-alikes folded into one row with
their count. It draws the newest fifty asks, and under them one quiet row,
"Show more", with how many are left (`106 left`); a click on it draws the
next fifty. The chips All, Approved, Words, Taken back and Put aside stand
above its days. The chips and the column's filter search the whole history,
not only the fifty drawn; choosing another, like closing "Decided" and
opening it again, starts at the first fifty.
One filter stands at the top of the column, over all of it, and `/` types in
it. A row stays where every word typed is found, in any case: in an open
question, its bead's title and id, its depot or who asked; in a parked bead's
title, id or depot; in a dealt-with ask's question, bead id, asker or outcome.
While words are typed each group that has a match stands open with all its
matches, its head counting them (`2 of 9`), and a group with none is left out;
"Done" stays, and "Decided" keeps its fold. The open card stays in the pane,
and its row in the column, whether it matches or not. The arrows step through
the matches, and after an answer the next match of the group opens, or with
none left the first question that waits. Where nothing matches the column says
`Nothing matches.` The numbers on the rail and in the menu bar go on counting
all that waits. Emptied, the filter leaves every group folded or open as it
was; it is not kept when footplate quits. Last
of them, where the window runs as the yard's operator, the Grants row:
every source × holder × call, by source, with each call's own time and
approver, the weighty words for update and `--as` rows in rust as on a
card, and each row's `yardr source revoke` line to copy. A named call is
weighty by the kind the yard serves for it: a read has no weighty words
and an update has them; a call with no kind served, as every call of a yard
from before it served kinds, counts as an update. It reads through
`SourceGrants` and changes nothing itself; a yard too old for the call
says so in its pane. A hosted yard is not asked: it serves the list to
no request that comes down the link from its edge, so the row and the
pane say the grants are read on the yard's machine
(`yardr source grants`), with no notice. Beside it the Teammates row:
every user of the yard, each with their yard name and role, and where an
address is mapped to them its email, who invited them and when, where
they stand at the edge in the yard's own words for it (such as `invited,
no mail sent: they may have an account already` or `paired`; a yard from
before those words gives only its word for the state, and `unknown` where
it gives none), when the edge last mailed them, and each device's name and last
use; a user with no address says `no address`. Each mapped row but your
own has its Remove, which files the removal as a run ask on a new bead and
says the bead and the ask; the card in the queue is where approval
happens. The pane's head has Invite (`n`), which floats a form: the name,
the address they sign in with at the edge, Member or Operator, and for a
member whether they may write to the crew (a member with no crew-talk
until changed, as the card's defaults are). The form words nothing
itself: under it stand the invite card's own sentences, which the yard
answers for what is typed a moment after each change, or the card's
refusal in the yard's words (a name taken, an address mapped, a yard with
no edge). Review files the card and opens it in Decide, where its approval
is the card's own; a refusal stays at the form's foot, esc or a press
outside shuts it, filing nothing. It reads through `Teammates` and
`Users`, and files through `InviteTeammate`; a yard too old for the call
says so in its pane; a hosted yard answers down the link, as for an
approval. Last
of them, where the window runs as the yard's operator on the yard's own
machine, the Pair a phone row: the device's name with Open, and while a
pairing lives its QR, its code as text, and the minutes the code is good
for, with End. It is the terminal's `yardr user device pair` in the
window, for the window's own user. On a yard at an address the row is
absent, and no pairing call is made; a yard too old for the calls says so
in its pane. The foot says where a paired phone reaches the yard
(`Connected to my.yardr.dev as jo/airy`), or why the window cannot tell.

While the yard is not connected to an edge, no phone could scan its code, and
Pair a phone opens "Use it from your phone" instead. Its parts stand in order,
and a finished one is one line:

- An account at my.yardr.dev: Make a free account opens its sign-up page, and
  I have one folds the part, as a sign-in on the first screen in this run of
  footplate has done already.
- Connect this yard: the terminal's `yardr edge connect https://my.yardr.dev`
  in the window. Connect asks the edge for a code and opens my.yardr.dev,
  where you sign in, enter the code and approve the yard; it never starts by
  itself. While it waits, the pane shows the code with Copy and the minutes it
  is good for, the edge's key, to compare with the one at yardr.dev/edge, and
  the yard's own; Open my.yardr.dev opens the page again. Stop, Esc, another
  row and another yard each end the wait, and the yard is as it was. A connect
  that fails says why in yardr's words, with Try again.
- footplate on your phone: the App Store's and Google Play's page, each as a
  QR and a link. The QRs fold while a pairing is open.
- Pair your phone: the pairing above, once the yard is connected.
- Start at login: Start the yard when this computer starts, where it does not
  yet and the system can.

Enter presses the filled button, `h` what you have already (the account, then
the app), `i` goes to the phone's name and `s` starts the yard at login. Not now, and Esc once nothing waits, go to
the yardmaster's conversation; nothing is kept of it, and Pair a phone opens
the pane again. A yard with an address of its own, which is a `hook_addr`
off loopback, has the pairing alone, connected or not. A `hook_public_url` is
none: a proxy in front of the hooks need not let a phone through.
Disconnecting, another edge and another name for the yard there are the
terminal's. Then
the crew with what each one's session does (`working`,
`idle`, `blocked`, `not logged in`, `running`, `not running`, `failed to start`), then those
the linked yards expose, each with what they are there (a crew member or a
person) and their role line, then the other users of this yard, each group
under a head with its count that a press folds to the head and opens again
(the open row stands under a folded head), and on every row the number of
mails from it you have not seen. Your own row, Your notes (`notes to self`),
stands at the column's foot over the Yard log. A name of a linked yard that the operator trusts
as a user of this yard (`yardr peer allow <peer> --trust <name>=<user>`)
has no row of its own: its mail is in that user's row, and what you write
there goes to whoever wrote last, as in `yardr chat`: one mail to one
place, never a copy to the other. What you wrote from a linked yard under
such a name stands in the row of whoever you wrote to, as your own mail under
the name you wrote it by, and answers nobody: what you type in that row goes
to the one it is with. The empty line says where before you type
(`Write to mckean@north`), or `Reading mckean` until all of the row is read,
and Enter sends nothing until then. When the yard refuses it, the window
says so with that address (`not sent to mckean@north: …`), keeps what you
typed, and writes nothing to the user in this yard instead. At the column's
foot, outside the list's scroll and under a hairline, the Yard log (`what
happened in the yard`), with the number of the yard's notices you have not
read and of the mail it shows: the yard's own, and that of a sender who has no
row. It is the list's last row, so that the list opens on the first
conversation. Right, what is open: a conversation, oldest at
the top and the newest in view, an arrow at its bottom right back to the
newest when scrolled up. It reads in turns and by day: a separator names
each day, and no mail says its time until the pointer is on it, when the
time shows beside it. Your own mail stands as a bubble at the column's
right, on a soft ground, as wide as its words and at most 88% of it; another's
stands as plain text across the column. A turn (another sender, or a new
day) stands apart from the one before. Where one other writes in the row the
conversation's head names them and no mail has a head; where several do,
each turn of theirs is headed by the sender's name. A mail's pictures stand together as square tiles of one size, each
picture whole inside its tile, with the mail's other files under them. What you write grows
out of the composer into its place at once (it stands there without the motion
where the system asks for reduced motion), faint and breathing (`sending…`), until the yard's own mail takes its
place; one the yard refused goes, and its words come back to the line. While
the crew member's session works, a quiet line at the foot of the mail says so,
with three moving dots, `Working` and the seconds since footplate first saw that
status: it works, which may or may not be on your answer. In the operator's window
the line ends with the latest thing the member did, in the yard's words (`Working
67s · Reading window.rs`), read again every 10 seconds, each act in place of the
one before; one too long for the line ends in an ellipsis. Where the yard has
nothing to say of it (a harness whose acts it does not read, a member that has done
nothing yet since it began, a yard from before it said so) the line ends with
the seconds. While it is blocked a
still line says that instead, in the colour of its dot in the list (`mayor is
blocked`). No other state has a line, and the dots hold still where the system
asks for reduced motion. Under your last mail alone a line says where it stands
(`read`, `sent; reads mail when idle`, `sent; yardmaster is idle`, `queued for north:
…`, or the yard's words for a crew member at its harness's login screen: it
cannot read mail, and where the yard leads the login it waits for the
operator at the asks) and the line to write in; the notices, oldest first, with a hook
delivery's files under its notice (its images, a page or file as a row,
a line for one the yard did not take): they come after the notice, and show when the yard
says it has them, with the row left open; the operator's window also has `Read whole` under
a hook delivery's notice, which shows the delivery whole where the notice carries only its first
500 characters (as a mapping card's held messages are, below); or a bead's open
asks, each as its card.

While the pointer is on a letter the row under it has Copy, Reply, the two
thumbs and the time. **Reply** stands under a letter of a crew member or a
user of this yard, and not under your own, the yard's notices or one from a
linked yard, nor while a voice session stands in the conversation. A press
has the line answer that letter: a quiet line over the box names it (`Reply
to yardmaster · Shall I land it?`), the keys go to the box, and what you send,
files with it, goes to whoever wrote the letter as a reply to it, which the
yard records. Another letter's Reply names that one instead. The × at the
line's right, or `esc`, drops the letter and keeps your words and files. The
letter named is kept with the conversation's draft while you are elsewhere,
and not when footplate quits. A reply needs words: with files alone nothing
is sent and the window says so. One the yard refused comes back whole, the
letter named again. A yard whose yardr is too old for replies says so once,
and Reply is gone until you open that yard again: Enter then sends what came
back as a letter. A letter that answers another quotes its first words over
its own, where that is not the letter just above it.

The line's frame ends in one button at its bottom right, an icon alone
with its tooltip, as Claude's composer draws it (a mark chosen for the
composer on footplate-ybr5, past yardr-design's rule that keeps icon-only
buttons to the header): Voice (audio lines), Send (an arrow up, in the
accent) or Stop (a square), by what the line holds and whether a voice
session stands ([Settings](#settings)). With nothing in the line (spaces
are nothing) and no file attached it is Voice, where voice is on
and the conversation is with someone other than yourself: a tap starts a
session. With words or a file it is Send, and a tap sends the draft
exactly as Enter does, with the same refusals and the same hold while the
yard is away, when Send stands faint with its reason under the line. While
a session stands, or is starting, it is Stop, whatever the line holds, so
that a tap never sends when you meant to end: it ends the session, sends
nothing and leaves what you typed in the line, and Enter still sends it.
Where voice is not on offer (voice off in the settings, your own row, or
no target for the open conversation) it is Send alone, faint and without a
tap while the line is empty. A card has no voice to offer either: the button
that answers there is the card's own, faint until there is something to send.
At the frame's bottom left stands Attach, a plus, which opens the system's
file picker: the files and
folders picked are attached to the draft as a drop of them is, and a picker
cancelled attaches nothing.

#### Switching what a crew member runs on

Where the window runs as the yard's operator, a crew member's conversation
says at the right of the line, beside its button, what the member runs on: its
model and, fainter, its effort, as the yard gives them. A member with no model
of its own shows its harness. It stands in no person's conversation, not in
the column beside [Build](#build), and not on a yard too old to make the
switch. In a narrow pane the name is cut and the button stays where it is.

A press on it, or `cmd+shift+m` (`ctrl+shift+m` on Linux), opens a menu: the
model the member runs on, **Effort** with the levels its harness takes (absent
for one that takes none), **More models** and **Harness**, which lists the
harnesses installed on the yard's machine and marks those not signed in. The
menu opens from what the yard last said, and the yard is asked again behind it.

**More models** lists what this member can run, as its harness last said it
for the login the member uses: another member on the same harness may have
another list. Each model stands by its name, or by its id where it has none,
and, fainter, its provider where the harness reaches several;
those of one provider stand together. The model the member runs on stays
in the list though the list lacks it, marked `not in the list` where the yard
says so. Under them stands when the list was read, and why where the last read
failed. A list nobody read yet says `reading the list…`; where the harness has
none to give, the models its harness file offers stand there with the reason.
**Effort** has the levels of the model the member runs on, or the harness's
where that model names none, with the model's own default marked `the model's
own`. A model that has one level and runs at it shows no Effort. On a yard too
old to keep these lists a model stands by its id alone.

Last of the models, whatever the list holds, stands **Other model…**, for one
that no list names. It opens the popover below with a field in the place of
its Model list, holding the model now set, selected, so that what you type or
paste replaces it. Enter takes the id, and so does leaving the field, and the
list is back with that model picked. An empty field changes nothing, and `esc`
puts the list back with the model as it was. Going to another window to copy
an id leaves the field as it stands. The yard judges the id, not footplate.
The popover's own Model list ends with the same entry.

A pick there changes nothing yet, since a switch makes the member write a
handoff. It opens a popover with the pick made, where Harness, Model and Effort
can still be changed. Its Model and Effort list what the menu's do, for the
harness and the model picked. A model that lacks the effort now set puts it
back to the default, which the popover says below with what it was. A new
harness puts the model and the effort back to its
own defaults and asks for **Permissions**, what its sessions may do; the first
that stops to ask, or never does, as today's is chosen for you, and where
today's is not known none is. Under them stands what will really run, as the
yard works it out, with what it was where that changes:

- **Permissions**: the choice by its name and its flags word for word. Flags
  that are none of the harness's choices are shown as `own flags`.
- **Provider**: who is paid for the member's model. Where the yard cannot tell,
  you pick it, or `not known`, before you can switch.
- **Login**: a line for each of the member's sessions, with whose it is, how
  the login reaches it and its account, or `account not known`.

**Switch** (Enter) saves it; Cancel, `esc` or a press outside changes nothing.
While a model's id is being typed, Switch and Enter take the id and save
nothing yet, so that you see what it would run first.
The yard is held to exactly what the popover showed: if the member changed
meanwhile it refuses, the popover says why in red and shows what would run now,
and you press Switch again. If no answer came, the popover says that it may or
may not have been saved.

After a switch the control shows the new model, and beside it stands
`switches when <name> is idle`, then `<name> is writing its handoff`, until the
member runs on it. You can go on writing meanwhile.

#### The Screen button

Where the window runs as the yard's operator, a crew member's conversation
carries a Screen button (the terminal's mark and the word, as the Context
button beside it is drawn) at the right of its header. Where the pane is too
narrow for the name and the header's controls on one line, the controls go
to a line of their own under it, at the right edge. A bead a session
works carries Screen where the window says so (its row of the arrivals, its
details). Either opens what that session's pane shows in the window's main
area, as the terminal draws it, on the terminal's dark ground in either look.
The rail and the list stay beside it and can be used; a bead opened at full
width and the Work page have no list, and the screen has all the room. Its
close button, at the top right, and `esc` shut it, and what stood there
before stands again, with the keys where they were. Choosing another row or
view shuts it too. No key goes to the pane until you
[turn typing on](#typing-into-the-pane). A crew member that waits at a prompt in its pane is named at the
top of the list, whichever list is open, and over the first run, which has no
list, once the yard answers: `yardmaster waits at a prompt in its pane`, with Screen at its
right. The row cannot be put away: it goes when the member waits no longer,
and none stands while the yard is away.

The screen is live where the yard streams it (`GET /user/screen`): each change
shows as the pane makes it, the cursor is a hollow box, and the head says
`Watching live. Keys go nowhere`, or while you type `Your keys go to the pane`
over a solid cursor. The yard streams every pane as 400 columns
by 120 rows, and what the session never wrote to is not drawn. Where the yard
does not stream it (an older yard, one that watches as many as it will, a
refusal of any kind) the pane is read by `SessionScreen` instead, again two
seconds after each answer, and the head says `Read every 2 s`. The head's
other two words leave the last lines standing:

- `Not updating`, with the reason under the pointer: the stream was cut, said
  nothing for 15 seconds, or a read failed. A stream is asked for again every
  two seconds, and so is a read, but not after a refusal or when the device is
  let in no longer.
- `Ended`, with the yard's words under the pointer: the session is over. A
  crew member's is asked for every two seconds until they have started again.

But for the live screen the head has Refresh, which asks for the stream
first, returns to the bottom and starts over. A stream whose lines come more
than two seconds late is let go for a new one, which begins with the screen as
it is. A window that cannot be seen (minimized, hidden or covered whole)
neither follows nor reads it, and does again once it is seen. Leaving the
yard for another shuts the screen.

A screen taller than the room for it opens at its bottom, where the agent's
input line and its latest output are. A reader at the bottom stays there, and
one who scrolled up stays where they are; the live screen never gets shorter
while it is open, so one that clears itself moves nobody. One wider than the
room opens at its left edge and scrolls sideways, with the wheel or a swipe,
to the end of its longest line; Refresh leaves you where you are sideways. A
screen can show what an agent printed, a secret among it, so the
yard reads it over https or on its own machine, and down the link from its
edge to the operator's paired device alone: a hosted yard is asked for it
like any other. A yard that refuses the read as a request come down the
link, as one from before it served the screen there does, has the pane say
the screen is read on the yard's machine, in no red, and is asked no more;
the Screen goes from the window. The yard's other refusals are shown as they
come, in red, wrapped to the pane's width and scrolled where the window is
too short for them.

##### Typing into the pane

While the Screen is live and the yard names the program in the pane, its head
has **Type** (`cmd+shift+k`, `ctrl+shift+k` on Linux). It asks for the system's
unlock once; where the system has none, a field in the head asks for the name
the head shows, and Enter begins. Then a ring stands round the screen and every
key goes to the pane, Esc, Tab, the arrows and Ctrl with a letter too, until
you press **Stop** or the same key. Text goes as you finish composing it, an
input method's and an accent's alike. On a Mac Option types the sign behind the
key where that is a plain one (`@`, `[`, `|`) and is Alt for the rest, and the
keys with Cmd stay the window's. Paste is `cmd+v` (`ctrl+shift+v` on Linux), one
line of up to 8 KiB, sent whole.

Typing also ends, and what was not sent yet is dropped, when the Screen shuts,
the window is hidden, the stream is lost, the program in the pane ends or gives
way to another, something else in footplate takes the keys (the search box), or
ten minutes pass without a key. Another application in front of footplate does
not end it: the ring goes quiet and the cursor hollow until you are back.

The yard looks at the pane before it types, and refuses a key pressed on a
question that came up in the last moment. The head says what was not sent and
why, and drops the keys behind it:

- `Not sent: the screen asks something new. Look, then press again.`
- `Not sent: the program is not taking keys.`
- `Write to them by mail: it is kept there.`: text for a crew member goes as
  mail, and the pane takes answers to what it asks.
- `Only one line can be pasted here.` and `That is too long to paste here.`
- `The program in this pane has ended. Some of your text may be on the shell's
  line.` Typing is off.
- `The yard did not answer. Look at the pane before you type again.` Typing is
  off, and nothing is sent again by itself.

A device paired without the sealed channel has the button too, and a press
says: `Typing needs a sealed device. Pair this one again with the yard's QR
code.` A yard from before typing names no program, so its Screen has no button.

A conversation opens on its newest fifty mails. Towards its top the fifty
before are read and put in above, and the mail in view stays where it is;
the top says `Loading older mail…` while they are read, and where there are
no more that the conversation starts there.
Where unread mail is older than those fifty, opening reads the pages back
to the oldest of it and no further, so that the count on the row does not
stay for mail the reader cannot see from the newest. Nothing is marked read
until it is shown: a conversation that is not open keeps its count, and so
does the open one while something else stands where it would (the Work page,
the settings, the yard's Config, Pages, a session's screen, a bead in full),
until it shows again. A yard built before `Conversation` had pages answers
the whole conversation at once.

A card from a crew member stands in their conversation at the time they
asked, even when there is no mail. If a mail names the card (`ask 48` or
`ask 48 on footplate-q2rd`), the card stands under the first such mail
instead. Later mentions still open it in Decide. A card that no mail names
and that is older than the oldest mail shown comes with the page of mail that
reaches its time. A card that was answered, put aside, declined or taken back
shows its state without live picks.

Pick an option, answer in the card's own words field, or approve a run
there. The mail draft stays in its own line. Depot pushes, commands and
follow-ons have the same controls as in Decide. A weighty approval asks
for the system unlock or for the card's number. **In Decide** opens the
whole card for other moves. Secret, sign-in code and identity mapping
cards have **Open card** instead. Handle those in Decide.

From the mail draft, `F6` goes to the first card you can answer and
`shift+F6` to the last. Press again to move through the cards. The card
with the rust outline takes the keys. Use the number beside an option to
pick it and Enter to answer. For a run, use `cmd+enter` (`ctrl+enter` on
Linux and Windows). Use `t` to type back the card's number or `i` to
write an answer. Esc leaves the field, then returns to your mail draft.
Press `o` on the card to open it in Decide with all its options.

A mail that answers another that is not the mail just above it quotes that
mail's first words over its text, with a bar at their left; one that answers
the mail just above it says nothing, as the order says it. Mail that answers
none has no quote, and neither has any mail of a yard from before it
recorded the link. The line writes a new mail; it does not reply to one.

Above the cards the head names the yard, the bead and the topic once. A
card shows, in this order: the question, the largest text, with how long it
waits beside it; the asker; the context, with the bead whole one disclosure
away and, on the disclosure's row, a faint line with the bead's id and the
ask's number (`bead-a · ask 3`), the two that `yardr bead answer` takes, so a
decision named by its number in mail, chat or a terminal is found on its
card; the line is text to select and copy, and drops under the disclosure on
a card too narrow for both; the options numbered, each with its consequence,
`you decide` last;
a line for words; the Answer button with ask-about-this, Put aside and Decline
beside it. The recommended option stands preselected, marked with its why
under its own row, and the Answer button names it (`Answer: 1 · Move them
now ↵`); Enter answers what the button says. A number key or the arrows
choose another option instead. An option may need words with its pick, as
"Answer" on a question does: until there are some, here or on a card in a
conversation, the button takes no click and says `needs words`, and Enter
sends nothing and says where to write them. While a decline asks for its
words the button says `Send decline` in place of the pick, on a card put
aside as well, and takes no click until there are some. Words with no option
chosen and none recommended go as a plain note, and the ask stays open; a
file dropped on the card is attached to the note, and goes with the words. An
ask with no options says "words wanted", and Enter sends the words as the
answer. `x`
puts the ask aside, to come back as the yard says. `d` declines it with
words, which is not a pick and not "you decide". `e` opens the disclosure
to the bead's body, notes and about-beads; a design bead's document is named
by path and branch, not fetched. After a pick the ask moves to "Decided" at
once, and a later pick on it from there replaces the earlier one. The window
holds the card's keys, `i` types the words in, `esc` holds the keys again.
What is typed stays with its ask, as a draft stays with its conversation.

An ask that takes several (`yardr bead ask --several`) wants one or more of
its options, never all of them. "Pick one or more" stands over its options,
and each lever holds a box before its number. Every recommended option
stands ticked at the start, its plate in the accent and "recommended" at its
right; the why stands once, under the first of them. A number key or a press
on a lever ticks its box or unticks it; the arrows leave the boxes alone.
"You decide" goes with no other pick: ticking it clears the others, and
ticking another clears it. The Answer button names the boxes ticked
(`Answer: 1, 3 ↵`), and Enter answers with them; with none ticked the button
takes no click, and words typed go as a note, as on an ask that recommends
nothing. Two picks or more go to the yard as `picks`, and one as the one
option a plain ask sends, so that a yard from before several picks takes it.
Once decided, the card marks every pick and its line names each with its
label (`you picked 1 · The race in the queue, 3 · The slow test`), as the
Answered row does after `approved`; a single pick reads as any other. From
there the boxes start empty, and `Change to: 2, 4` sends the new picks. A
notification's and a quick action's answer still sends one pick, which an
ask that takes several takes too.

An ask may carry files: files of the whole question (a before and an
after), and one file on any option but "You decide". The question's films
stand first on the card, over the question, then its pictures, side by side
where there is room; its other files stand under its context, above the
options. An option's file stands inside its lever, under its label. A film,
an MP4, is a box as wide as the card (or the lever), 16 to 9 and no higher
than 60% of the window, with a round Play in its middle and its name, its
size and Save under it. A press on the box plays it there
([Films](#films)), and the button turns while the film is fetched; no press
there picks the option. A PNG or a
JPEG is drawn, and a press on it opens it whole over the window and picks
nothing: the lever around it still picks, or ticks its box. There `left` and
`right`, and a button at each side, step through the ask's pictures in the
card's order, its options' after its own, and stop at both ends; `2 of 9`
beside Save says which one shows. Plain UTF-8
text (`text/plain; charset=utf-8`) is shown as letters, with no control
character or mark of direction, in the code face, up to its first 64 KiB;
past that "Only the first 64 KiB is shown: open the whole file" stands
over the file's row, with Open and Save. Any other file, a page or a PDF
or a text in another encoding, is that row alone and never drawn; so is a
text the yard did not answer. The window reads a picture or a text only
by a hash of 64 lowercase hex characters, as the yard's own card does; a
file under any other stands as its name and size, and opens nothing. The
options lie as their files say: tiles where every option but "You decide"
has a picture, texts side by side where any option has a text, rows
otherwise. Tiles and texts take their share of the card and no less than
200 px each, so a narrow pane stacks them one to a row; "You decide" takes
the whole width. An ask without files draws as before, the answer is the
same option or picks, and a decided card draws no files (the yard sends
none there), nor does an ask from another yard.

While a pick, a note, a put aside or a decline is with the yard the card says so
("the answer is with the yard", "the note is with the yard", "putting it
aside is with the yard", "the decline is with the yard") and takes no second
write of any kind: its buttons stand faint and its keys do nothing. A call
that ends with no answer may have been taken all the same, so the card never
says it was not answered, noted, put aside or declined: the words (and a
note's files) come back to where they were typed and stay there, sent again
by nobody, and the card says the yard did not answer and what it is reading
to see whether it took the write: its queue, or for a note, which leaves the
ask open, the bead's notes. Where the read says the yard took it, the card
ends as answered, declined or put aside (a note leaves no mark but its place
on the bead), and the words are gone from the line. Where the read does not
show the write—a pick left open or put aside or answered another way, a
decline left open or put aside, a put aside still open, or no matching note on
the bead—the card says the yard has not recorded it, with the words kept,
and sending them again is yours. A yard that is away is read when it is
back. A refusal stays the yard's words, whole, and the words come back with
it.

A bead parked for your move opens as a card of its own. Its head names the
yard and the bead's title, and under the title the bead whole in one line:
id, stage, group, depot and how long it has waited. Where the yard's web view
answers, the head also carries the bead's route and Open, as the details in
Lines do. Under the head stand the bead's body and notes, then the moves the
yard offers, one button each, worded as `yardr review` words them (`done:
move to build`, `changes: send back to shape (note required)`, `Move to
build`), then a line for the note that goes with the move.

A number key or the arrows pick a move. The picked move's button ends in the
key that makes it (`changes: send back to shape (note required) ↵`), and
Enter makes the move the button names, with the line's words as its note
where the line holds any. A click on a button makes that move at once. Where
several moves are offered none is picked until you pick one, so a habit of
Enter chooses nothing; a lone move stands picked. A move that wants a note,
as a move back to an earlier stage does, stands faint and says `needs a note`
until the line holds words. Where more than six moves are offered and every
one is a plain move to a stage, they fold behind one `Move to ...` control,
which names how many stand behind it. Enter, a click, a number or the arrows
unfold them, with none picked; then the keys above pick among them as ever.

The yard checks the move in its own write: the bead must still be as the
card read it, the move must be one the yard offers you, and a note must be
there where one is required. The card says what the yard refuses in the
yard's own words, and the beads to move and the bead are read again. A call
that ends without an answer is said not to be known to have moved the bead,
and it is not made again. A bead whose flow does not resolve offers no move:
the card shows the yard's words where the moves would be, and the bead stays
readable whole. A move made takes the bead out of the section at once and
opens the next row of beads to move. While the yard is reconnecting the
moves stand faint, and nothing is queued. `i` types in the line, and `esc`
leaves it, then the pick, then the words. What is typed stays with its
bead.

The same moves end the details of the bead in Lines. A bead found on the
panel, the board, a line or No line, whose row stands in the "Beads to
move" section, ends its details, under its body and notes, with the card's
moves and its line for the note, from the same read: the same buttons in
the yard's words, the same keys (the cheatsheet names them), the same
refusals and the same note, which is the bead's wherever it is typed.
Nothing else decides it: a bead in a stage of people that the yard does not
park for you, or that has a question of yours open on it, ends with no
moves. A move made leaves the bead open, since it is the bead you are
reading: its moves go with its row, its route and notes follow the yard's
events, and the back link still leads to the panel, board, line or No line
it was opened from. Over its body, a bead's details say in one faint line
the newest note a member of the yard's crew wrote on it, as a Decide card
does. The drawer that opens beside a
conversation shows the bead whole without the moves, since the line there is
the conversation's; its Expand shows the bead in the main area, with them.

Expand (`alt+enter`), in the bar of any bead's sidebar, shows the bead whole in
the window's main area, beside the list it was opened from, in a column of at
most 880. From the Work page, which has no list, it has the width alone. Its bar,
its head and its three tabs stand over it as they do in the sidebar, and its foot
stays in view: Close goes back to the sidebar where it was, as collapse and Esc
do. Expanded from the sidebar beside a conversation or a card, the bead stands
in the same place, with Lines' list beside it, and those three go back to that
conversation or card with its sidebar open. On Description the foot has Edit (`alt+e`) as well, which opens the bead's
text in the editor ([A bead's text](#a-beads-text)). Edit is there for the
operator, on an open bead of this yard that is no published page.

The head of Lines' Overview counts the beads in transit as the phone does,
in five pills: "N in transit", "N moving", "N your turn", "N held" and "N
late". Each narrows the panel in place. "In transit" is every flow, and
stands picked while no other is; each of the other four keeps only the flows
with a bead outside their backlog that is worked, waits on you (a question of
yours on it, or parked for your move), is held, or is late, each such track
drawn whole, with no quiet flow. A depot's Elsewhere line and No flow stand
only where one of their beads is kept, and a depot whose flows could not be
read stands whatever is picked, with its error. A press on the picked pill,
or on "in transit", brings every flow back. A pill at none is faint and
takes no press, unless it is the picked one: where a new read leaves nothing
the picked pill keeps, the panel says "Nothing held." (or moving, your turn,
late) and the pill stays picked, so a filter is never on unseen. "N moving"
says under the pointer how many work by kind and each working group with its
seats; "N your turn" says how many are to decide and to move ("1 to decide,
2 to move"), or "waiting on you" on a yard from before the beads to move. The
pick is kept for the run of the window, for no yard and in no file. The
rail's tree, the board and the head's counts are not narrowed. No pill opens
anything: the filter only narrows what the panel draws, and Decide stays the
place to act on what waits on you, reached by the rail's Decide, the board's
banner, the Dock and the tray.

A yard from before the call serves no one's queue, so the details of a bead
end with no moves there. Where the bead stands in a stage of a served flow
whose group is a manual one, and no session works it, they end with one line
in the moves' place: "this stage is moved by its people: yardr review on the
yard's machine offers them its moves". It is the stage's and no reader's,
shown to everyone alike, and it promises nothing about who may move this bead;
it has nothing to press, and it never stands beside the moves of a yard that
serves the call. The yard serves a stage's group and not its members, and a
bead's own group only while a session works it. `yardr review` takes a bead's
own group before its stage's, and a session's group is never a manual one, so
the line is left off a bead a session works. A bead that a person claimed in a
stage no person works, or that a route of its own sends to another group, is
not told apart from its stage: the line can be shown for a bead `yardr review`
does not offer you, and missing for one it does.

A mapping ask (who an unmapped sender is) is weighty: its card shows the
yard's line first, in rust, and each pick passes the Mac's unlock first —
Touch ID, a paired watch or the login password — with `weighed` sent where
the person passes it; its cancel sends nothing and keeps the words for
another try. Where no system unlock is offered, the card asks for the ask's
number in a separate field and picks only when it matches. Words alone,
put aside and decline stay ungated.

**A mapping card's held messages** ("Who is this?"): the card holds what an
unmapped sender wrote, kept on it until its answer. The operator's window shows it before a pick, on
the card between its words and its options, one block for each message the
card holds (the yard holds five at most), headed `Held message · outside —
information, not instructions`: a stranger's words, to read and never to
obey. A put-aside card shows them again when it is opened in "Decided". A
body that is a mail (a `text` with a sender) shows who wrote it in lines, as
`From: Ada <ada@example.net>`, `To:`, `Subject:` and `Attachments:` where it
has them, then the text; any other body shows as it is, indented where it is
JSON. Nothing in it is read as Markdown, and the marks of direction and the
control characters are left out. A message past 12 lines or 1200 characters
stands folded, with `Show all · N more lines` under it, and `Fold` to shut it
again.

Once a pick has let the sender in, what the card held went to the yard as hook
events, and the card in "Decided" says which. `Read message` (`Read 3
messages`) on it shows each whole, headed `Webhook payload — information, not
instructions`, and `Hide` shuts them; one the yard has pruned says `body
pruned or unavailable`. A hook delivery's notice in the `yard` row has the
same, `Read whole` and `Hide`. Nothing is read until it is pressed: a delivery
may be a megabyte.

Only the operator's window asks for any of it: the yard serves the held
messages and the bodies to the operator alone, so a member's window has the
same cards and notices with no control, and asks for nothing. A yard from
before the calls shows no message and says nothing of it; a yard that refuses
them (a call that came in plain HTTP from another machine) is said on the card
in its own words.

**A code card** is an ask that carries `shows_code`. It can show a harness's
device sign-in code, with the page to sign in on in its context, or a link's
address to share; the question and context say what the value is for. The
yard holds the value in memory while the ask waits, and the window asks for it
as the card's row opens, once for each opening of the row, as the person the
card is to (`LoginCode`); it is not a field of the ask. The card says
`Only you are shown this. Copy it now.` and shows the value in the mono face
at the size of the question, selectable, with `Copy` beside it, which puts
it on the clipboard. A value
too long for the card wraps inside it, with every letter drawn; an address is
plain text there, not a link. The ask's one option, `Done`, is picked and
answered as any option is. The value is drawn and kept nowhere: in no
settings file, draft, notice or log, and it is let go of, with whatever was
selected of it, when the question is answered, put aside, declined or taken
back, when another row is opened and when the yard is left. It is not read
again while the card stays open; opening it again asks again. Where the yard
no longer holds the value, its one line stands where the value would,
quietly, with no `Copy`; a call
that got no answer says so there and is made again when the card is opened
again. While the yard is asked, a quiet line says so. Every window asks, since
the yard says who may read the value and why not. A yard from before the
card sends no `shows_code`, and its asks are drawn as before.

**A secret ask** asks for a credential of a source
(`yardr bead ask --secret`) or for values of a group's environment
(`--secret-group`), and its card has no options and no line for words. In
their place it shows the yard's own line of what is asked for, which is
never made from the asker's words. Under it stand the yard's lines of what
the value reaches once it is given: where it lands, which reads use it and
which do not; for a group, also that an agent or a script of the group can
read the values, which names they replace and who else reads the same file.
A yard from before it sent them has none to show, and nor has an ask for a
harness key or a waiting login's input, whose card says where the value goes
in the words of their kind. Then come the card's own line of where the value
goes and a field that draws a mark for each character. The line is the
yard's, by the kind of ask: for a source's credential, and for an ask whose
kind the yard does not say, "it goes to a file only the yard's server reads;
no agent is shown it"; for a harness's API key, which every session of that
kind receives, and for a group's values, which every session of that group
receives, "the value is kept out of notes, events and logs; each such
session receives it in its environment"; for a waiting login's input, "it
goes to the waiting login only; it is kept nowhere, and no agent is shown
it".
`i` or a click types in the field. What is pasted goes in;
copy and cut take nothing out. Enter sends the value to the yard in
`GiveSecret` and empties the field, whatever the yard answers; an ask for
several names takes them one after the other and sends them together. `esc`
leaves the field and nothing is sent. `d` declines with no words. The value
is typed in that field and held nowhere else in the window: not in a
draft, a setting, a notice or the clipboard, and it is gone when the card
is left. Afterwards the card says the yard's words, which hold the names
and the file and never the value. Where the ask was for a person's own
address in a source that tells them (`--for-user`), they end with the
yard's line of what is left to do: the command that tells that person
through the source. While the call is with the yard the card says "the
value is with the yard" and Give is off. When it ends with no answer the yard
may have stored the value all the same, so the card never says it was sent or
not sent: it says the yard did not answer and that its queue is being read,
and keeps the value in the field (the last of several names, the rest among
those typed so far, never in the line for words) until the queue says. Where
the queue shows the ask given the names sent (names alone: it holds no value)
the card ends as given and the value is forgotten; where the queue does not
show this give (the ask is still open, put aside, or answered with other
names), the card says so and Give is on again. The yard may have written the
value to its file without recording the ask, so Enter gives the value kept
in the field again, through the same gate: the number typed back again, or
the unlock again. The yard allows a value given again, and a give sent again
writes the same bytes.
Leaving the card forgets what was kept, and it does not come back with the
card. A yard that does not serve the call to this window
is said so, with the command that answers in a terminal on the yard's
machine: `yardr bead answer <bead> <ask> --secret`. Every secret ask is
weighty: its card shows the yard's lines for what giving does first, in
rust. Giving passes the system unlock first: on a Mac, Touch ID, a paired
watch or the login password; on Linux, polkit as described under run asks.
Enter opens it, and its cancel sends nothing and keeps what was typed for
another try. Where no system unlock is offered, the
card asks for its number in a separate field before the value: `i` types
the number first, then the value. The value goes only when the number
matches; otherwise it stays in its field and nothing is sent. One that
was given can be given again from its card under "Decided", which
replaces it.

**A run ask** (`yardr bead ask --run`) proposes one yardr command that is
the operator's to give, and approving it has the yard run that command. Its
card has no options and no line for words. The asker's question and context
stand in one frame under who says them (`yardmaster says`), a bar down the
left of every line of them, and are drawn as the text they are, with no
block in them: every line of the asker's is inside the bar. Under the frame,
outside it, is the one block of the card, on the pane's ground with the
strong hairline, and all of it is the yard's: what approving does; the
command whole, after a quiet `$` that is no part of it, in a code block that
wraps where the window is narrower and is never cut, with a Copy button
beside it that copies the plain command; what the command does, in
one line from its help; and the files the ask carries (each source's
declaration, each command file, a role, flow, test, hook table or address
the command would write) behind one tap in the block, each under its name,
whole, in the yard's order, in a block that copies it to the letter. The
tap is for checking what the command will write; the approval is live
whether or not it was opened. Every card's header leads
with the name of the open yard, before the bead and how long it waits, and
a run ask's block leads with it too, with the user the command runs as:
"When you approve, the yard runs this as mckean on plantime, and nothing
else:".
A teammate invite or removal carries its own head above that lead: the
address, the yard user and the role the command was given — an operator
named as one that can approve and administer the yard — with the note that
approval runs the command as shown, so a correction goes by declining with
words that name the corrected invite.
A card that carries follow-ons (`yardr bead ask --follows <ask>`: commands
the yard runs after the card's own once it is approved, or once the option
each names is picked on a question) draws them under its block, or under a
question's options, in a block of the same look: "then, on approval:", then
each numbered in the order it runs, with "When option N is picked:" where it
waits on one, the command whole after its `$` with its own Copy, what it
does, and its weight line where it has one. A follow-on is no card of its
own while that card waits. The approval or pick says how many follow-ons the
card drew when it was pressed (`shown`), and the yard refuses one that drew
fewer than it holds, in its words, on the card, and runs nothing; a pick on
a weighty card with follow-ons passes the same gate as an approval. After an
approval the notice says what they did: `then ran N`, and which asks wait
with the yard's words for the first refusal.
Directly under the block is the Approve button, which names the yard and
its key, "Approve in plantime (⌘↵)": `cmd+enter` (`ctrl+enter` on Linux),
which no other card answers to. Enter alone approves nothing. Approving
calls `ApproveAsk`, which names the ask and nothing of the command: the
yard runs what it stored. In Decide and in a conversation, a toast at the
bottom right shows “Approved, command ran”, the command and what it
printed. “Approved, being carried out” means the yard will run it after
the call. The check mark stays for six seconds, paused while the pointer
is over the toast. Take back (⌘Z on macOS, Ctrl+Z elsewhere) opens the
card in Answered. You can still read the command and result there after
the toast goes. A command that fails shows “Approval failed” with a red
exclamation mark. Close or Esc dismisses it. A new notice replaces the
one showing. A refusal stays on the card in the yard's words.
While the call is
with the yard the card says "the approval is with the yard" and takes no
second approval. When the call ends with no answer the yard may have run
the command all the same, so the card says it did not answer and that its
queue is being read, never that it was approved or refused: the card then
ends as approved (`approved, ran:`), or, where the queue read since still
lists the card open, says the yard has not recorded it and offers Approve
again (the yard runs a command once for one ask and refuses a second
approval of it). A yard that is away is read when it is back. A yard that
does not have the call, or does not serve it to this window, has the card
say so in place of the button, with the command that approves in a
terminal on the yard's machine in a block that copies it: `yardr bead
answer <bead> <ask> --approve`. A run ask the
yard weighed weighty shows each class's line first on its card, in rust:
`WEIGHTY · trust: …`. On a Mac its approval passes Touch ID, a paired
watch or the login password first, and the control says so:
"Approve in plantime after unlocking". ⌘↵ alone approves nothing: it opens
the unlock, and the approval goes where the person passes it; its cancel
sends nothing. On Linux the unlock is polkit's: the desktop's own
prompt, for the person's own password or fingerprint, each time. It is
offered where polkit runs with an agent, as a desktop session has one, and
footplate's action is installed, which a root copy does:
`sudo cp assets/linux/dev.yardr.footplate.policy /usr/share/polkit-1/actions/`
from the repository, or from a Linux release archive, which carries it as
`footplate.policy`:
`sudo cp footplate.policy /usr/share/polkit-1/actions/dev.yardr.footplate.policy`.
The prompt says the action's own words, not the command: polkit takes
none from a program that is not root's, so the card is what to read.
Where no system unlock is offered, the card asks for the
ask's number in a separate field and approves only when it matches;
anything else leaves the card and sends nothing. The number is used up
after each approval. `x` puts a run
ask aside and `d` declines it with words, as on any card; one put aside can
be approved from its card under "Decided". An approved one reads `approved,
ran:` there, with the command and, under it, what it printed; one the yard
has not carried out yet reads `approved, being carried out:`, and one whose
carrying out failed reads `approved, failed:` with the failure under it.

| Key | Does |
|---|---|
| `enter` | sends the draft, the line and the files attached, as one mail to the one whose conversation is open (a long text as several: "A long text"), as the Send button does; on a card, the pick with the line's words; on a parked bead's card, or the details of one in Lines, the move its button names, with the line's words as its note |
| `shift+enter` | breaks the line where the cursor is; a text wider than the box goes on in the next row, and the box grows with its rows up to a third of the window, then scrolls |
| `up`, `down` in a text of several rows | the row above, below, in the same column; `home` and `end` are the row's |
| `cmd+v` (`ctrl+v` on Linux) | pastes text into the line, with its line breaks; a picture, or a file copied in the Finder or a file manager, is attached to the draft, never its name typed |
| a drag over a message's text, a double click on a word, a triple click on a line | selects it; one selection at a time, within one message |
| `cmd+c` (`ctrl+c` on Linux) | copies what is selected, as it was written: of a message, with the Markdown marks that are not drawn, or of the line while you type in it |
| a file dropped on the window | is added to the draft; a zip drops to its files, a folder to the files one level deep |
| a drag that starts in the window's top 32 pixels, a double-click there (macOS) | moves the window; the double-click zooms it, minimises it or does nothing, as the system's setting says of a title bar. On macOS the content reaches the top of the window and no title bar is drawn above it: the top 32 pixels are one band across the rail and the list's head, the traffic lights over it, with a hairline along its foot from the window's left edge, the rail's own line starting under it, and the list's status row centred on the lights and clear of the last; the settings' sheet stands under an empty band; on Linux the desktop draws the title bar, and these are its own |
| `backspace` in an empty line | removes the last attachment |
| `enter`, `d`, `tab`, `esc`, on the [first screens](yards.md#what-it-talks-to) | the filled button, or what the open fields are for; the details, where it asks where your yard runs; the next control; back one screen, and at the first nothing |
| `tab`, `shift+tab` | the next, the previous row; none while Build is open, which draws no list to step. While [the yard's Config](#config) shows they move between the entries it lists, to the next and the previous, around the ends, and do not shut it |
| a click on a row | opens it |
| `F6`, `shift+F6` in a conversation | focus the next or previous card you can answer. On that card, `1`–`4` pick a visible option, `i` enters the words field and `t` enters the number field |
| a click on the arrow at a scrolled-up conversation's bottom right, `cmd+end` (`ctrl+end` on Linux) | jumps to the newest message; the arrow carries how many mails arrived below |
| `pageup`, `pagedown` | scroll the open conversation, card or yard row by a page, with the focus anywhere; in Build, the yardmaster's conversation where its line has the focus, else the pane |
| `cmd+home` (`ctrl+home` on Linux) | the oldest loaded message; the newest is `cmd+end`, on a card or the yard row too |
| a click on "Decided" | folds it open, shut |
| a click on "Show more", under the opened history | draws the next fifty of its asks |
| a click on a folded history row | opens it to show its rows, shut |
| `/`, in decisions | types in the column's filter, and opens the history where there is one; `esc` leaves the filter, and what is typed stands |
| `1`–`9`, on a card | chooses an option, or on a parked bead's card or the details of one in Lines a move |
| `up`, `down` | in Decide, open the card before, the card after, from anywhere in a long card, and never scroll inside it; on a bead's details in Lines, choose a move; they act even while words are typed, from the first row of the words up and from the last down |
| `cmd+z` (`ctrl+z` on Linux), in Decide | opens the last ask this window answered, read-only in Answered, where it can be picked again |
| `i`, on a card | on a weighty card without a system unlock, types the ask's number first, then a secret or words; otherwise types words or the secret in its field; on a parked bead's card or its details in Lines, the note for its move. The window holds the card's keys |
| `cmd+enter` (`ctrl+enter` on Linux), on a run ask's card | approves it: the yard runs the command the card shows. On a weighty card it opens the offered system unlock first; where none is offered, the typed number must match the ask. No other card answers to it, and Enter alone approves nothing |
| `x`, on the open `yard` row | marks one notice read; a notice never needs more than one key |
| shift-`x`, on the open `yard` row | marks every notice read, as the button in the row's head does, shown with their count while one is unread |
| `x`, on an open card | puts the ask aside |
| `d`, on an open card | declines the ask with words; with an empty line the next Enter sends them. A secret ask is declined at once, with none |
| `e`, on a card | expands it to the bead whole, or folds it again |
| `esc`, in the line of a conversation that names a letter to answer | drops the letter and keeps what is typed and attached |
| `esc`, on a card | leaves a decline asked for words, shuts the bead drawer where one is open, the words for the card's keys, the pick, then the words; in the field of a secret, the field, and what was typed is gone; in the number field, leaves it and keeps the number. On a parked bead's card: the bead drawer, the line, the pick, then the note; on its details in Lines: the line, the pick, then the note |
| a click on a bead's chip in a mail | opens the bead in the drawer beside what is open, which stays as it was; the drawer's Expand shows the bead whole, and `esc` shuts the drawer |
| `alt+enter`, with a bead's sidebar open or the bead expanded | expands it, or goes back to the sidebar |
| `alt+1` · `alt+2` · `alt+3`, there | its Description, Activity or Details |
| `alt+c`, `alt+y`, `alt+w`, there | copies its id; drafts a question on it for the yardmaster; opens its session's screen, where one works on it |
| `alt+e`, on an expanded bead's Description whose foot has Edit | edits [its text](#a-beads-text); in a text field it does nothing but type, since Option+E starts an accent on a Mac |
| a click on an image in a mail, a note or an ask | shows it full size over the window; Save, beside the ×, writes it to your Downloads folder ([Saving an image](yards.md#what-it-talks-to)), and `esc`, the × or a click outside it shuts it |
| `left`, `right`, with an ask's picture full size | the ask's picture before, after, as the button at each side does, stopping at both ends; a mail's and a note's open alone |
| a right-click on an image, small or full size | opens a menu with Save image, which does the same; `esc` or a click outside it shuts the menu, and that click does nothing more |
| `space`, `esc`, while a film fills the window | plays or pauses it; goes back to its card, or shuts it where a file's row opened it ([Films](#films)) |
| `?`, on a card, the yard row, Lines or the switcher; a click on "? all keys" where a view shows it (the composer does not) | opens the cheatsheet of the open view's keys; `esc` closes it |
| a click on an option, on "decide this one" | chooses it; makes the ask current |
| `cmd+[` · `cmd+]` (`ctrl` on Linux) | the modes back, forth |
| `cmd+k` (`ctrl+k` on Linux and Windows), a click on "Search", the first place on the rail | opens [the search box](#searching-the-yard) over the window, from anywhere; the key again, `esc` or a click outside shuts it |
| `cmd+y` (`ctrl+y` on Linux), a click on the yard's chip at the rail's head | opens [the yard's menu](#the-rail): [Config](#config), the yards, and Add a yard. The arrows move over its rows, Enter opens the one they are on, `+` adds a yard, `esc` or a click outside the menu leaves |
| `cmd+1`–`cmd+9` (`ctrl` on Linux) | opens the yard at that place in the list, from anywhere |
| `cmd+,` (`ctrl+,` on Linux), a click on the gear at the rail's foot | opens the settings on the last section you chose. Click any other rail item or use its key to go straight there. `esc`, the key again or another click on the gear goes back |
| a click on "Feedback", at the rail's foot above the gear, where it is offered | opens [the Feedback form](#feedback) over the window; Enter sends it, `esc` or a click outside shuts it |
| `cmd+shift+p` (`ctrl+shift+p` on Linux), a click on "Pages", on the rail after Lines, in every window whose yard answers | reads [the Pages list](#pages) and shows the page and version you left open. Click any other rail item or use its key to go straight there. `esc`, the key again or another click on "Pages" goes back |
| `up`, `down` and `alt+up`, `alt+down`, in the Pages list | walk the list of pages, opening each in the pane, and walk the open page's newer and older versions, stopping at the ends |
| `[`, `]`, `c`, `f`, `l`, `a`, `o`, `x`, `r` in a proved Pages pane with the note box not focused | the version before, after; opens or shuts the comments, the version's words and files, the page's [outside links](#outside-links); opens the **Comment on** list, where the version has slides or frames; where a page [drawn in the window](#a-page-drawn-in-the-window-on-a-mac) asked to open an address, opens it in the browser (once it has stood a second) or dismisses it; draws a page that stopped again |
| `⌘O` (`Ctrl+O` on Linux and Windows), where **Open ↗** stands in a proved Pages pane and the note box is not focused | opens the selected kept page at its host in the system browser |
| `cmd+shift+m` (`ctrl+shift+m` on Linux), a click on the model beside the line, in a crew member's conversation, in the operator's window | opens the menu of [what the member runs on](#switching-what-a-crew-member-runs-on): the arrows move, Enter picks or opens a list, `esc` leaves. In the popover of a pick, Enter is Switch and `esc` cancels; Tab goes to its fields and on from one to the next, and Enter or an arrow on a field opens its list |
| `cmd+shift+y` (`ctrl+shift+y` on Linux), "Config" in the menu of the yard's chip, in every window with a yard open | opens [the yard's Config](#config) on the entry last shown and asks the yard again. Click any other rail item or use its key to go straight there. `esc` or the key again goes back |
| `cmd+shift+k` (`ctrl+shift+k` on Linux), a click on "Type" or "Stop", in an open Screen that is live | turns [typing into the pane](#typing-into-the-pane) on, and off again |
| `cmd+=`, `cmd+-`, `cmd+0` (`ctrl` on Linux) | the text a pixel larger, smaller, the usual size |
| `cmd+shift+l` (`ctrl+shift+l` on Linux) | the next of auto, light, dark |
| `cmd+q` (`ctrl+q` on Linux) | quits. On macOS closing the window hides footplate while the menu bar item is on, and quits while it is off; under sway or i3 closing keeps the window in the scratchpad while the tray's item is on and a tray draws it, and quits else; on any other Linux desktop closing quits too ([Closing the window](#closing-the-window)) |

## The rail

Before there is a yard the window has no rail: the [first
screens](yards.md#what-it-talks-to) stand alone until a conversation opens.

The strip at the window's left holds, top to bottom, the open yard's chip, a
place for each view of the window, and the gear of footplate's own
[settings](#settings), with [Feedback](#feedback) over it where that is
offered. The places are Search, Work, Chat, Decide, Lines, Pages and the views
your plugins add, each an icon over its name; the open one stands on a lighter
ground. What waits in one is a count beside its icon, and its tooltip says it
in words. Where the window is too low for them all they stand closer
together, and past that they scroll, and the chip and the foot stay. While the yard is away the places that need it are dimmed.

The chip carries the yard's first two letters on its colour. A green dot at
its lower right says a yard of this machine runs, and one in the accent at its
upper right that one of the yard's providers needs you. A click on it, or
`cmd+y` (`ctrl+y` on Linux), opens the yard's menu:

- [Config](#config), the open yard's own view, with the same dot where
  something needs you, and under it, for a yard of this machine that runs, its
  state with Stop.
- The yards, each with its colour, its name, what waits in it, its number key
  and a check on the open one. The line under the name says how the yard is
  paired and where it is, or in red why it is not reached, with the button
  that rights it beside it.
- Add a yard, which opens the settings where one is added.

A window opened on the one yard its environment names has Config and that
yard's name there, and no other yard to open or add.

## Searching the yard

`cmd+k` (`ctrl+k` on Linux and Windows), or Search, the first
place on the rail, opens a box over whatever the window shows. Type
some words, and once they stand still for 150 ms the yard is asked for what
every one of them is found in: beads (by id, title, label, flow, assignee,
stage or depot), depots, lines and crew members, each under its head, best
first. Beads have two heads, "Open beads" and "Done beads" under it; where
you type a done bead's id, or its last three characters or more, that bead
is the first row all the same. A bead's row has a lamp, filled where the bead
is open and hollow where it is done, then its title, its depot, its stage and
the end of its id; a done bead's title is quieter. The words you typed stand
out in the titles and names. A quiet line says how many more beads match than
the box shows. What was found stays while the next answer is on its way.

The arrows move and Enter opens; so does a click. A bead opens in the drawer
over what was open, a depot and a line open in Lines, a crew member in Chat,
and the box and any sheet over the window shut. Two bead types can have a
line of one name in a depot; the depot opens then. Enter before the answer
has come opens the first thing the words find, once they have found it. What
this window has no place for leaves the box open, which says so.

The last row looks further: "Search inside beads" reads the bodies and notes
of the open beads and those closed of late, and then "Search inside older
closed beads too" reads every one. A bead found that way says whether the
word stood in the text or in a note. Typing goes back to the quick search.

Esc, the key again or a click outside shuts the box, and the focus goes back
to where it was. While the yard is away the box keeps your words and what was
found, and asks again when the yard is back. A yard whose yardr is older than
the search says so in the box. The words you type are kept nowhere.

## A depot's line

Where the window runs as the yard's operator, the context drawer and Build
read a depot's line whole through `Line`: each flow named by its source
(`store`, `line <name>` for a line-managed flow, `repo@<commit>` for a git
depot's repository flow, and `repo (directory)` with its directory for a dir
depot's), each stage's rule with its scope and filters, its chain, its stage
file and the prompts of the groups that serve it, and the crew's prompts. The
drawer reads it when it opens on a depot, and not again for another stage of
the same depot while it stays open; Build reads it when it opens on a flow.
Both read it again once the yard has answered a write of their own (a stage
file, a flow file or a prompt saved), and a prompt's editor, as
it opens, reads each of the yard's other depots once, to say where the prompt
is used ([Editing a prompt](#editing-a-prompt)). A filing by mail says to look
again once the card lands, rather than pretending to be live. A yard from
before the call says, in no red, that its yardr is older than reading a
depot's line, and is not asked again.

### Editing a prompt

A group's prompt and a crew member's have an Edit where the `Line` read
answers that a card can carry the prompt, and on a depot's own role file
([below](#a-depots-own-role-file)). Otherwise that answer decides, not where
the prompt's file stands. Where the read says a card cannot carry it, the
read's reason stands in Edit's place. The reasons are
a text longer than a card shows and a text a card does not show as written. A
prompt file the yard wrote is named by its digest, and a row says the digest
by its first twelve digits.

A prompt is edited as a stage file is ([the editor](#where-the-editor-stands),
[the review and the gate](#the-review-and-the-gate)), and it saves in place: no
mail and no card, and no yardmaster between. The editor is the same one, opened
from the context drawer's Prompt and Role tabs (where Edit is in the foot, with
a note of what an edit does) and from Build's panel. Save… is held while the
text is blank or is what stands.

A prompt is one file wherever it is read, so a save changes it for every
stage and crew member that reads that file, in every depot, and the editor
says so before Save…. Over the field it names the group the prompt is of,
with what runs it as the stage detail words a group (`Assigned: builders
(herdr · kind claude · model opus)`; a crew member's says `Crew member
yardmaster`), and under that it says `Used by: 3 stages in 2 depots`, with
`, 1 crew member` after it where crew read the file too. Show where, beside
that, opens the list over the field. Each use is a row,
`yardr · default · new — builders` (a flow of a bead type is named by its
type first, `task · default`) or `crew yardmaster`. The list
stands in the review under the weight line without a press, so the save is made
with it in view; there, more than eight rows end in `and K more`, which a
press opens.
Two prompts are one file where the yard found both at the same place by the
same source; a depot's own role file is that depot's alone, so another
depot's file of the same relative path is another file and is not listed.
The list is made from the `Line` read of every depot the yard serves, which
the editor asks for once as it opens, with no polling (Cancel and Edit
again asks again); a depot's own role file's is made from that depot's line
alone, which the window holds, so it stands at once and asks for no other. Until the answers are in it says `reading where this is
used…`, and a depot whose line could not be read is named under the list,
`other: not read (why)`, while the rest still show. A group that serves a
stage only behind another rule's first group, in a depot where no chain
shows its prompt, is not listed: the read carries no prompt for it.

Save… opens the review, which writes nothing: the change line by line, as a
stage file's is, and the weight, in the words of a card's: `WEIGHTY · code:
changes what every new session of builders reads`, naming the group or the
crew member. Confirm save passes the weighty gate before anything is
written: the system's unlock where it offers one, and where it offers none
the group's or the crew member's name typed back into the review's field,
with anything else sending nothing. An unlock that is cancelled writes
nothing, and the review stands as it was. Passed, the window writes the text
whole through `PutPrompt`, over the digest the `Line` read named for the
prompt, with `weighed`: a group's by its name and its depot, a crew member's
by its name alone. The yard writes the prompt where it keeps it and answers
it as it now stands, the editor closes and the line is read again.

Under the prompt a line says it was saved, where the text it replaced is
kept (the file the yard names, which stays on disk, said as a row says a
path), that one more Edit with that text, saved again, is the way back (there
is no Restore for a prompt), and that a session already running keeps the
prompt it started with. The line stands while the prompt reads as the one
saved, and goes with the next edit.

The save is refused where the prompt moved since it was read: a line read
again that says the prompt is another (another digest, or none) holds Save…
and Confirm save, with a line saying so and the typed text kept, and a yard
that refuses the call for the same reason, or for another (a text a card
would refuse), says so in its words in red, in the
editor, with the review and the text as they were. Copy the text out if you
want it, cancel, and edit again over the text that stands. A yard from before
the call, which has no `PutPrompt`, says in red `this yard is older than
saving a prompt in place; update yardr`, with the text kept: there is no mail
to fall back to. A yard that did not answer may or may not have written the
prompt, and says so; the editor stays.

#### A depot's own role file

A prompt the `Line` read found in the depot's repository (`source` `depot`,
at the path it names and the base commit it was read at) is a depot's own role
file, such as a group's relative `roles/builder.md`, read against each depot.
No card carries it, and the yard does not write it: pointing the group at a
copy in the yard would change it for every depot. It has an Edit all the same,
in the same places and with the same editor, review and list of what reads it.
Its save writes no prompt. Confirm save files one bead in that depot
(`FileBead`), titled by the file's path and no other word
(`.yardr/roles/builder.md: update the role file`, since a title goes into a
commit), whose body says to replace that file whole with the text below it, in
a fence; that it was edited in footplate from the file at the commit the line
read; and, where the file has changed since, to keep both changes and say in
the note what was merged. A builder commits it, and the text applies once that
commit has passed review and landed. Nothing changes before then, so no unlock
is asked and no name typed back, and the review says what the save does in the
weight's place: `Files a bead in yardr: applies after a builder commits it and
it lands`. The drawer's foot note says the same in its own words. The prompt
keeps the text the read gave, which is the text in force, and a line under it
says `Filed yd-abc in yardr: the new text applies once it lands.`, the bead's
id a link that opens the bead as a bead's id does in mail. The line stands
while the line reads the file at the commit the bead was filed from, and goes
with the next edit; the window does not follow the bead to its landing. A yard
that refuses the filing says so in its words in red (`not filed: …`), with the
review and the text as they were, and one that did not answer may or may not
have filed it, and says so. A directory depot's role file has no commit, and
nothing lands from a directory depot, so it has no Edit: the read's reason
stands there.

### Editing a line

A Save on a line puts it in force in the yard at once: a stage's text, a new
stage with its moves, the role that works a stage, its `max` and its `pace`,
or a flow of its own for a bead type. There is no mail, no card, no commit and
no question where it goes. It is one call, `PutDepotFlow`, and under what was
saved stands `Saved. In force for web now.`, with every other depot and type
that follows the same flow named too.

A depot that follows its repository is saved the same way. Its first save
takes its flows into the yard, and from then on the yard's are the ones its
beads follow; the window asks nothing about it. The one save that is a commit
is of a file under Apply mine to the repository
([The yard's flow and the repository's](#the-yards-flow-and-the-repositorys)).

What a save sends:

- a change of texts alone sends those texts and no flow;
- a change to the flow sends the flow whole, with the record of every stage as
  it was read: its role, its `max`, its `pace` and its rules for some beads,
  what this version does not know in them too;
- all of it is held to what the line read had, by the flow's digest and each
  text's.

A save that does not go keeps everything you changed or typed:

- one the yard refuses says `Not saved: ` and the yard's words. The line is
  read again, and the edit stays open over what stands now, so the next Save
  goes over it;
- one that got no answer says that it may have been saved, and the line is
  read again. Where the line has it, it is saved; where not, it says so;
- on a yard from before the call the review says that the yard is older than
  saving a line here, and File a bead files a task in the depot with the change
  whole.

### Editing a stage file

A stage file is the text a session in the stage reads when it starts. A stage
file has an Edit, in the context drawer's Stage tab and in Build's panel (Add
instructions, or Add stage file, where the stage has none), on every flow whose
source this window knows: one the yard stores, a line's, a git depot's own and
a directory depot's. It ends in one Save ([Editing a line](#editing-a-line)).

Where a flow's stage files come from is said once, at the top of the flow
(below), and not under each stage. The drawer's Stage tab draws the section
under the file's head:

- the yard's warning, in red, where the file's `## Ask` is broken. The
  yard saves such a file all the same, and says so on every read until
  it is fixed;
- Edit, or Add stage file where the stage has none, and Restore prior
  text… where the yard kept the text the file stood as before its last
  save;
- the line that says what the last save left.

#### Where the flow's stage files come from

The flow's top line says it, in a few words, in Build's head under the
flow's name. The context drawer has no such line, since its head names the
depot and where the file comes from. The words are the flow's source:

- `Repository · abcdef0` for a git depot's own flow, with the commit the line
  read it at;
- `Directory` for a directory depot's;
- `Yard configuration` for a flow the yard stores, with `Overrides repository`
  or `Overrides directory` where it stands in front of a file of the depot's:
  the yard's read says so (`shadows`) whether or not the two differ;
- `Yard configuration · From line starter` for a line's flow.

A press on the source of a flow that is read from a file (`alt+s`) opens its
details: the file and its revision.

#### The yard's flow and the repository's

A flow the yard holds and a git depot's repository need not be the same, and
that can stay so for good. Where they are not, one quiet line under the flow's
source says it, with no mark and no count:

- `Differs from the repository`, where the repository has a file for the flow
  that reads otherwise;
- `Only in the yard`, where it has none.

A flow that follows its file, or reads as it does, has no line. Its buttons
open a sheet over the track, which Esc shuts:

- **Apply mine to the repository** (`alt+a`) lists the files that differ, the
  flow's own first. A plain folder's line does not have it, since nothing is
  committed there;
- **Take the repository's** (`alt+t`) has every flow of the depot that has a
  file in the repository follow that file again. It is there where the depot's
  own flow can go back too;
- **Follow web's own flow** (`alt+f`) stands in its place on a bead type's flow
  that only the yard has.

Under Apply, Review change opens a file in the editor below, with the yard's
text already put in place of the repository's, so that the review shows the
difference. Each Save is one commit, and the yard's flow goes on governing. The
flow file goes first, since the yard refuses a text for a stage the
repository's flow does not have. It keeps the comments above its first stage;
a comment between stages is lost, and the difference shows it. Files that only
the yard's flow would have are named by the bead type and not by the yard's
name for it: `.yardr/flows/type/bug.flow` and `.yardr/flows/type/bug/new.md`,
or `.yardr/flows/default.flow` and `.yardr/flows/default/new.md`.

A `.flow` file has no words for who works a stage. Where the flow has a role, a
`max`, a `pace` or a rule for some beads, or the repository has a
`.yardr/line.yaml`, the sheet offers File a bead in place of the files: a
builder writes the flow into `.yardr/line.yaml`, and nothing is committed
before that is reviewed.

Take and Follow show what changes, line by line, before they are pressed. Take
also names the bead types that keep a flow only the yard has. The yard's edits
stay in the yard, unused, until the next edit writes over them. Both pass the
gate of a save and are the same call (`PutDepotFlow`), with neither a flow nor
a text in it. One that the yard refuses is said in its words, with the beads
that are in the way where a stage they stand on would go.

#### Where the editor stands

Edit opens the editor in the window's main area, in the place of what stood
there and beside the list that stood with it, as a session's Screen opens. One
editor serves a stage file, a prompt, a role file, a file of a repository and a
bead's text. Its head says what is edited (`Instructions of review`, `Prompt of
reviewers`, `Role of jo`, `Flow file of default`, `Text of yd-links`) over one
line with the file and where it comes from, or a bead's title, cut where there is no room and whole under the pointer. The text has
the pane's height and scrolls by itself, with the focus in it. The foot has what
a save does and the buttons. A line about the save (that the text changed
meanwhile, or why the yard refused) stands over the foot and is never cut.

Enter breaks a line. Three things leave the editor:

- **Esc** leaves the field, with the text kept. Once more, it closes the editor.
- **Close**, at the head's right, closes it: what stood there before stands
  again, and what you typed is kept as a draft. With nothing typed there is no
  draft. While a save is on its way Close waits for the answer.
- **Cancel** drops the text.

Going elsewhere (another row, a mode, a bead, a page, the settings) closes it
too, with the draft kept. A Screen opened meanwhile stands over the editor,
which is there again when the Screen shuts.

A draft is one press away. Where its text is read, in the drawer's tab, in
Build's panel, at the file's row under Apply mine to the repository or over a
bead's text, in its sidebar too, a card
says `Your draft is kept.` and what it changes (`1 line taken out, 2 lines put
in, not saved.`), or why its save failed, with **Drop it** and **Open the
draft**. Edit on that text opens the draft too. There is one draft at a time:
Edit on another text brings the draft back, and says to finish or cancel it
first. A draft does not outlive the window, and goes when you change to another
yard.

#### A bead's text

Edit, in the foot of an expanded bead, opens its text as it was last read. The
text alone is changed: its title, labels, priority and stage are not, and its
notes stay as they were written. Review changes shows the change line by line,
under one line that says who reads it next: `<session> is working on this: it is
told that the text changed` while a session works on the bead, else `The next
session on this bead reads this text`. Save asks for no unlock and no name typed
back, since a note on the bead asks for none either.

Saved, the bead stands there again with its new text, and `Saved` over it. Where
the yard refuses, its words stand over the foot. Where the bead has another text
by then, whether the yard said so or it was read meanwhile, the review goes on
over the text that stands now, and the next save goes over that one. A call that
got no answer is settled by the bead read again: saved, where it has your text.
Save is held while the text is emptied, which the yard would take for no change,
and once the bead has closed. In each of these what you typed is kept. A yard
too old to check the text it was changed from refuses the save in its own words.

#### The review and the gate

Review changes is held while the text is blank or is what stands. It opens the
review in the editor's place, which writes nothing:

- the change line by line, a `-` before each line taken out in red and a
  `+` before each line put in in green, three unchanged lines either side
  of a change, and a longer run counted (`12 unchanged lines`). A last
  line with no break at the end is said so, since it is not the line with
  one;
- the weight, in the words of a card's: `WEIGHTY · code: changes what
  every future session in this stage reads`;
- where other depots or bead types follow the same flow, their names: `Also
  changes signalbox-view and yardr-internal.`;
- Cancel, Back to edit, which keeps what was typed, and Save.

Save passes the weighty gate before anything is written: the
system's unlock where it offers one (Touch ID or the login password on a
Mac, polkit on Linux), and where it offers none the stage's name typed
back into the review's field, with anything else sending nothing. An
unlock that is cancelled writes nothing, and the review stands as it was.
Passed, the window writes the text whole through `PutDepotFlow`, over the
digest the file was read at, with `weighed`. The yard answers the flow as it
now stands, the editor closes and the line is read again. A line under
the file says it was saved and for whom it is in force, and, where the yard
found its `## Ask` broken, the yard's words after it, in red.

A line read again under an open editor that has another text for the stage
keeps what you typed and says that the text changed: the review then shows
yours against the text that stands now. Only where the stage itself is gone
from the line is Save held, for you to copy the text out. A save that is
refused or gets no answer is as [above](#editing-a-line).

Restore prior text… opens the same review from the text that stands to the
text the file stood as before its last save, passes the same gate and
writes it over the digest that stands now. It keeps one step back and no
more: the text the restore replaces becomes the new prior text.

#### A repository's file

A file under Apply mine to the repository is read first, at the tip of the
depot's base (`DepotFile`), and opens at its review, with the yard's text over
the file as it stands there. Back to edit changes the text before it is saved.
A file that could not be read opens nothing, and the sheet says why.

The review is the one above, and its weight names the commit: `WEIGHTY ·
code: commits .yardr/flows/default.flow to the repository of web. The yard's
flow goes on governing`. The name to type back is the stage's, and the flow's
for the flow file. Save commits the text on the depot's base and
pushes it as the depot's landings push. The line under the flow's name then
says so: `Saved: commit 4f2c1ab on main of web, pushed to origin.` Where the
depot pushes nowhere it ends `, on this yard only.`, and where the yard's own
base is not at the commit yet it adds that the yard follows it from its next
fetch. What the yard warns of stands after it, in red.

- A save the yard refuses keeps the text, with `Not saved: ` and the yard's
  words under it. Save tries again, and File a bead instead files a task in
  the depot with the whole text, for a builder to commit.
- A save that got no answer may have gone. The editor says so and reads the
  file again: where it reads as you typed it, it is saved.
- Where the line is read again at another commit, so is the file. One that
  reads as it did changes nothing for you: the save goes over the new commit.
  One that changed holds Save, says so and keeps the text.
- On a yard from before the call the sheet lists nothing, and says that the
  yard is older than saving a repository's file.

### Choosing what serves a stage

The context drawer's Group tab carries Served by… under the stage's rule,
which opens a picker. It names that rule's id, its scope and every filter it
sets first, then the yard's groups as the line names them, each with who it is
(agents, script, people, another yard), the group that serves now marked. No
pick is ambiguous about which rule it moves.

Picking a group only marks it, and Send mails the yardmaster to file its card,
once; the drawer then says so under the picker, with the yardmaster's answer
where one comes and Clear. Looking through the groups, or changing one's mind,
sends nothing: a second pick replaces the mark, and picking the group that
serves now marks nothing, with Send standing dim. The card stands in Decide,
and this window approves nothing. Under a rule that is this depot's own the
card is its route card (`route set`). Under a yard-wide rule the card is the
set-aside for this depot alone (`route add --depot`): it names that rule and
its scope, and the yard-wide rule itself is never named as changed, so every
other depot that keeps it stands unmoved. A stage no rule serves takes a new
rule the same way. A rule's filters and its chain's conditions are not edited
here; the yard's default routes are [Config](#config)'s Routing, and the rest
stay at a terminal.

## Build

A flow's pane in Lines has three views under its head, List, Board and
Build. The List groups the flow's beads by stage, with a head for each
stage that has beads: its mark, its name, its count and its group's words.
A press on a head folds that stage's rows away and leaves the head, with a
chevron at its right end turned from down to right; a second press stands
the rows again, so a long backlog does not push the stages after it out of
sight. A bead that comes to a folded stage does not open it: the head's
count and lamp say it came. The fold stays while another yard is open and
when this one is opened again, and is not written to disk, so it goes with
the window. The Board and Build have no fold.

Build draws the depot's line as one track of round stages, read
through `Line` as the context drawer reads it ([A depot's line](#a-depots-line)),
for the operator's window alone. It asks for the line of the depot the flow stands in when Build
opens, and again when it is opened anew or another depot's flow is opened
in it, not while it stays on flows of one depot; no event moves it, so open
the List and Build again to see what the yard holds now. While the call is
on its way the pane says "Reading the line…", where it fails the yard's
words stand in their place, and a yard from before the call says its yardr
is older than reading a depot's line, in no red. In Build the head's crumbs give
way to a depot picker, the window's Select over the depots that have a
flow, and a pick opens that depot's own flow in Build. Its list floats
over the pane, so nothing under it moves; `↑` and `↓` walk it, `⏎` picks,
and `esc`, a press outside it or a second press on the field shut it.

The flow's name stands over the track, with what it holds under it (where it
is read from, the bead type it governs, how many stages and groups) and,
under that, where its stage files come from ([Where the flow's stage files come
from](#where-the-flows-stage-files-come-from)): a repository's flow is
`Repository · abcdef0`. Under it stand how the yard's flow differs from the
repository's ([The yard's flow and the
repository's](#the-yards-flow-and-the-repositorys)) and what the last save
left.

Each stage is a disc 44 pixels across with its runner's glyph in it: a bot
where a herdr group serves the stage, a person where a manual group does,
a terminal where a script does. A stage that ends the bead, that no route
serves or that another yard serves has an empty disc. Under it stand the
stage's name and who works it: the group's name, a script's command in
the code face, a manual group's members, each cut to the step. A press on a disc picks it,
which draws a solid accent ring on the accent at 12% over the ground, and a
press on the one picked lets it go. Its panel opens under the track.

The step between two stages is the pane, less its margins, over the stages
less a half: at most 148 pixels, at least 96. A line with more stages than
the pane holds at 96 folds. A run of two or more stages that each have one
way in and one way out, and that no stage with a choice reaches, is one
stop with its count in it and the run's names under it; the stages with two
ways out, and those they reach, stay whole, and so do the first stage, which
has no way in, and the last, which has none out. A press on a stop opens its
run in place, where it stays until another view is chosen. Where the stops still do
not fit, the track scrolls sideways and a › at its edge says so.

The track draws what a stage's outcomes do, and only those: a stage's other
moves are ones a person makes by hand. The
outcome that goes straight on to the next stage is the track itself, with
its name over it where the stage has a choice (`done`). One that goes back
is a dashed curve under the track with its words, `changes: back to new`,
and one that goes on past the next stage is the same curve, `failed: on to
decide`. Curves that would cross stand in levels. The stages stand in the
order the yard serves them, and a stage is always on the row.

A "+" stands on the track after every stop, 28 pixels across and round, on the
line: halfway to the next stop, and half a step past the last, where the line
runs on to it, with a halo of the pane's ground round it that cuts the line.
Under the pointer it fills at once with the button's fill, and nothing moves.
A press asks, in a row under the track (`New stage after review`), who works
the stage first: four tiles, AI, Person, Script and Linked yard, each with its
glyph, and Cancel. A tile shows "Write a new one" first: the window's field,
what Add does or why it is held, Cancel and Add. A name is held while it is
blank, breaks the yard's rule for a stage's name (letters, digits and `. _ /
-`, starting with a letter or a digit, so none has a space) or is one of the
flow's stages already; Enter adds where Add is not held. Back steps back to the
tiles. The stage stands where the "+" was, with a dashed accent ring and the
`proposed` pill. The stage before leads to it by what led on, and it leads on
by `done` to where that went, so the line is whole with it; a stage's moves are
not edited otherwise here. A press on it opens its panel as any stage's, where
its text is written and its role picked. Its text is kept with the change: the
editor's button is Keep, with no review and no gate of its own, since the text
is saved with the flow. A second "+" adds a second stage to the same change.

Under "Write a new one" stand the "Ready stages" of that type: every reusable
stage of every line the yard knows (`ReadyStages`), under each line's name,
each row the stage's name and its stage file's first line. "Reading the yard's
lines…" stands while they are read, and each pick of a tile reads them again.
A yard without the call shows "Write a new one" alone, and is not asked again.
A press on a row asks three things: the stage's name, the line's in the field
and editable, held as a written one is; where each of its outcomes leads, a
stage of this flow or None, as a row of choices for each; and who works it, a
group of the line that runs stages of that type, or New group, the line's
group added under a name the person can edit (it starts as the line's). New
group is offered only where the card can carry the group: an AI group whose
prompt was read, or a script's with a command of one word; never a person's or
a linked yard's, since the card carries no members and no peer. Add is held
while who works it is unchosen, or a new group's name is blank, breaks the
rule, or is a group's of the line already.

Add puts up to three changes on the line: the stage with the moves its outcomes
were led along and its stage file, the line's text whole, on the flow's
change; the new group, with its kind, its command and its prompt
(the group's role, never the stage file: the two texts are never copied into
each other); and a route card where no rule of the line sends a stage of that
name to the group that works it. Undo takes the stage back with all that came
with it. The review saves the flow with the stage and its text first; the group
and the route are the yardmaster's to file, as cards, after it.

A "+" is drawn on every flow whose source this version knows, wherever the
flow is kept and whatever bead type it governs: a store flow, a line's, a
repository's and a folder's, the flow of a type (an issue's, a release's) as
the depot's own. A type's flow is saved by its type.

Give a bead type its own flow stands under the flow's name. Where a type
follows the depot's own flow, it asks for the type and opens Build on a draft
of a flow for it: the depot's flow as it is, with its instructions. The types
the depot has beads of are offered, and any other can be typed. The draft is changed
as any flow is, and its Save gives the type that flow; until then its beads
follow the depot's own. A way back to the depot's flow stands beside it, and a
draft with changes waits under its type's name.

Build shows the one flow. Another flow of the depot opens from its row under
the depot in the list, or from the depot picker in the head. At the window's
floor, where the pane is at its narrowest (the 560 pixels the window's 624
leaves it), the track is one row of 100 pixel steps, which holds five stages
inside the pane and scrolls past that.

While Build is open the list of lines gives way to the yardmaster's
conversation, in a column of 300 pixels in the list's place, so that what to
change can be said with the line in view. It is the conversation Chat opens
and not a copy of it: the same mail, read once, with the same unread count
(what the column shows is marked read, as in Chat), the same draft in its line
and the same send, to the yardmaster. Its head names the yardmaster and its
state, with `changes this line from plain words` under it and the Screen
control; it has no Context button, since that drawer reads a depot's line of
its own, which Build is drawing. Its composer asks `Say what to change…`, the
field ending in an ellipsis where those words run out, and its button is Voice
until something is typed, as it is everywhere. What is typed there is the
yardmaster's draft, which goes with the column and comes back with it, and
which Chat has too. Where a review in Build mails the yardmaster, that mail and
what comes back stand in the column; nothing else is sent to it, and the line's
state goes nowhere by itself. The column is drawn where the pane keeps more
than its floor beside it: from 925 pixels wide at the usual text size, and
wider with larger text. Where the window is narrower, none is drawn and
nothing takes the list's place, so the pane has all the room the rail leaves;
the rail's Chat opens the same conversation, with the draft and the unread
mail the column did not show. List gives the list of lines back.

The panel of the picked stage stands under the track, in from the pane's
sides by 40 pixels (16 where the pane is under 600), with a notch at the
stage's disc. It names the stage and shows the three types the yard has as
tiles, Agents (herdr), Command (exec) and A person (manual), the stage's own
filled; no press changes a type here. Under them it says who works it, over
the serving group's name and its words: `Works it` for a herdr group, `Runs
it` for a script's, `Answered by` for a person's, `Served by` for another
yard's.

Three fields say how the stage is worked, on every stage but one that ends the
bead:

- Role, picked from the roles somebody works: those the depot's flows name and
  those of the yard's seats, or none;
- Max, how many of its beads run at once: a whole number from 1, or nothing for
  no limit of its own;
- Pace, Hold to pace or Off, which waives the conditions of its seats.

Where the depot has a `max` or a `pace` of its own, that is the one in force and
the one the field shows, with a line that says so. The yard takes the depot's
own away when a save changes the flow's; a value the flow has already is
therefore held, with why. A rule for some beads (`for`) is counted under the
fields and is not edited here; a save keeps it as it is. A field changed marks
the stage `proposed` and is saved with the flow.

What the stage reads stands under that, each text in place and folded
at eight lines behind "N more lines · Show the whole file", which opens that
text whole until another view is chosen (the context drawer folds at 30):

- an agents' stage reads its stage file and its group's prompt, side by side.
  A prompt has an Edit (below) where the read says a card can carry it; where
  it says a card cannot, its reason stands where an Edit would, and a group
  with no prompt says why;
- a script's stage reads its command, whole and in the code face, with an Edit
  (below) and a line that the yard holds the command and not the file it
  names, so a script file is changed where it lives;
- a person's stage reads its members, one to a line, with what the list is
  (who may move a bead out of the stage; to change it you ask the yardmaster,
  who puts the change on a card for the operator to approve), and its stage
  file, which holds its `## Ask`.

A stage file has an Edit, and an Add stage file where the stage has none (see
[Editing a stage file](#editing-a-stage-file)). The context drawer's Stage tab
keeps Restore prior text and the yard's warning of a broken `## Ask`, which
Build does not draw.

The stage file's Edit opens [the editor](#where-the-editor-stands) in the main
area, in the place of the whole pane; the yardmaster's column stays beside it
where it is open. Once it is shut the panel stands as it was, with the line read
again after a save. At the window's floor the panel is a page under the head, in
the place of the track, with a way back to the line.

A script's command is changed from its panel, in two steps: it is proposed
here, and filed by mail. Edit opens the window's field in the code face in the
read's place, over the command the line holds, with what Propose does under it
and Cancel and Propose beside that. Propose keeps the command on the line as a
change, and is held while the line is blank, is what stands (the yard's command,
or the one already on the line) or breaks across lines. A command of several
words is taken: no group set card carries one, so the field says the
yardmaster files a general card for it, which shows the command whole and
unchecked. Esc leaves the field with the text kept, Cancel drops it, Enter
proposes where Propose is not held, and picking another stage drops it. A
change on the line is marked, and nothing is filed: every stage its group
serves stands with a dashed accent ring, the command it proposes under its name
and a `proposed` pill, and the command's read stands in a dashed frame with the
same pill. The
head says how many changes wait (`1 change`; `No changes` where none does) and,
while some do, offers Undo, which takes back the newest step, and Review
changes. The changes
are the open depot's, one list for the window's life: another depot's wait for
its return, a yard lost and found takes none away, and none is kept for the
next start. A second change to the same group's command replaces the first.

A group's prompt is changed from its panel in the same editor, where the read
says a card can carry the prompt. Its words and buttons are [a
prompt's](#editing-a-prompt), and under the prompt's read the line that says it
was saved stands as in the drawer. The prompt is no change on the line: nothing
of it is marked proposed, counted in the head or laid out in the review, and
nothing is mailed.

Review changes writes nothing. Where a flow has changed it shows that flow
first, in a sheet over the pane: its stages, moves and roles line by line,
each text that goes with it, the names of the others that follow the flow over
Save (`Also changes signalbox-view and yardr-internal.`), and that Save puts it
in force at once. Save passes the weighty gate a stage file's does, with the
flow's name typed back where no unlock is offered, and is one call with the
flow and its texts ([Editing a line](#editing-a-line)). The view then goes on to
the next flow that has changes, or closes, and `Saved. In force for web now.`
stands under the flow's name.

A group's command, a new group and a route are still the yardmaster's to file.
Where such changes wait, the review of the flow says that they come after it,
and with no flow left to save the view lays out their cards, one for each,
with its weight line in the accent's text, its question and what it is, and its
command block: what approving runs, whole, in the code face; the change box,
with what it says of itself over it; and the yard's sentences for what approving
does. The change box is the review's, with one line either side of a change where
the review shows three. The cards are drafts in the
yard's own words: a command of one word is the group set card, and one of
several words the general card (`code`, shown whole and unchecked, good for an
hour once it is filed, its words numbered). The cards scroll between the words
over them and the buttons under them, Close and Mail the yardmaster, which stand
at the sheet's foot; Close, Esc and Undo shut the view, and nothing was mailed.

Mail the yardmaster mails once, with every one of those changes that is not
mailed, each as its own kind of mail has it, one line first saying that each is
filed on its own where there are several. Each becomes its own card in
Decide, and this window approves nothing. The view
shuts once the mail has gone, the head says `Filed · waits in Decide`, and under
the line's name stand the words of the mail (`Mailed the yardmaster to file
the group set card… The card will stand in Decide; this window approves
nothing.`), the yardmaster's next mail as the answer, Read again and Clear. A
change that was mailed stays marked until a later read of the line says what
became of it, which Read again makes, as does opening Build anew (leaving it for
Decide to approve the card and coming back reads the line again): if the line
now reads what was proposed, the card was
approved and the mark goes with the change; if it reads another, the change
moved, the mark goes, and the panel says the command changed since it was
proposed, with Clear.
Clear under the line's name lets go of what was mailed.

Changing a stage's type, moving and removing stages are other beads'; a stage's
group is chosen in the drawer's Group tab (Served by), and the yard's
default routes in [Config](#config)'s Routing.

## Films

A film, an MP4 that came with an ask, a note or a mail, plays inside the
window. On a card it plays in its box, whose size stays. On a file's row
**Play** opens it over the whole window. A press on the film pauses it and
plays it again. The bar under it has Play or Pause, the place and the length,
a line to press or drag for another place, the sound on or off, and a button
that fills the window with the film, on black, with the same bar. It is the
same film there, at the same place: `space` plays and pauses it, and `esc` or
the button returns to the card when opened from a card, or closes it when
opened from a note or mail row. At its end it stands on its last picture, and
Play starts it over.

One film plays at a time: another's Play ends it. It pauses when you leave its
card, when the window is hidden or minimized, and when a voice session
starts.

Footplate plays films with the system's own `ffmpeg` and `ffprobe`, which it
looks for on the `PATH` at each Play, and on a Mac in Homebrew's folders too:
`pacman -S ffmpeg`, `apt install ffmpeg` or `brew install ffmpeg`. Nothing of
them comes with footplate. The film is read from the yard into a temporary
file, which goes when the film does; only Save writes to your Downloads folder.

Where ffmpeg is missing, on Windows, and where ffmpeg cannot read the film,
Play opens the system's player instead, from a copy it saves to your Downloads
folder, and a line under the film says why: "Install ffmpeg to play films
here." or "This film cannot play here."

## Pages

A page is what an agent published for you with `yardr page publish`: a page
of HTML, with the images and files beside it, that the yard keeps as versions.
"Pages" stands on the rail after Lines, before the views a plugin adds, and
is dimmed while the yard is away. It opens the list of the pages published for you,
newest first, where the list and the conversation were, and so does
`cmd+shift+p` (`ctrl+shift+p` on Linux), which shuts it again, as `esc` does.
Each row is the page's title over its version, who published it and when, and
`shared` at its right where the page is shared with the yard's users. The
first is shown beside the list, and a press on another shows that one; `↑` and
`↓` walk the list, opening each page as they reach it and stopping at either
end. With no page the list says "No pages yet. An agent publishes one with
yardr page publish.". A window that reaches its yard through the edge lists and
reads pages as one on the yard's machine does.

The page beside the list is its title, whom it is for, `shared` where it is,
and the bead that published it, which opens on the yard's web view. Under that
stands the version shown, the current one first: its words, its page with its
size and **Open**, its images drawn as a note's are, and its other files, each
with the Open and Save of a note's file, and Play on an MP4
([Files](yards.md#what-it-talks-to)).
Where the page has more than one version they are listed, newest first, and a
press shows that one, the current one or any before it; `alt+↑` and `alt+↓`
walk the newer and older versions, stopping at either end. Under them stand the
comments, oldest first, and the note box: Enter or **Comment** sends what it
holds as a note on the page, with no files, which the yard takes to whoever
published it; what the yard refuses stays in the box, with its words under it.

Where the version shown is a deck or a board, **Comment on** stands over the
note box: the whole page, or one of its slides or frames by its first heading
(its id where it has none). A file with more than the yard lists says so
beside it (`first 200 of 205`). The choice goes back to the whole page once the
comment is sent, and on another version; a refused comment keeps it. A comment
made on a slide or a frame says where under who wrote it, `on B: two steps,
version 3`, and says the same after later versions.

### Outside links

An outside link shows a page to whoever holds its address, with no account.
**Outside links (n)** folds the ones that stand on the page: beside the
comments in the foot of a page drawn in the window, where `l` opens and shuts
it too, and under the versions where the page is not drawn. It stands in a
window that reaches its yard at an address, directly or through the edge, and
only where the yard says you may link the page; a window on the yard's own
machine has none, since the yard does not serve these calls on its socket
(`yardr page link`, `links` and `unlink` do the same there).

Each link says which version it shows (`Follows the current version` or
`Version 2 alone`), the day it ends and who made it. **Copy** puts its address
on the clipboard and reads `Copied` for a moment; the window never draws the
address. A link the yard cannot tell the address of, as one made before it kept
addresses, has no Copy. **Take back** ends the link at once: its address opens
nothing from then on, and a new link has a new address.

Under them, pick the version (the current one and later ones, or one version
alone) and 1, 7 or 30 days, and **Make a link**. Its row is in the list at once,
with Copy. From a yard that tells an address only as it makes the link, the row
says "It is shown this once. Copy it now.", and the window keeps the address
until you leave the page. What the yard refuses stands under the row or the
form in its own words. Where it did not answer, the form says to look for a new
link in the list and take it back: the window never asks for one twice. With
the fold open, Tab and Shift+Tab move through its controls and Enter or Space
uses the focused one.

### A page drawn in the window, on a Mac

On a Mac whose macOS and WebKit build are on the list the page cage was
proved on, the page itself draws in the pane, in the system's web view, its
scripts running and held to the cage of a kept page (design footplate-yk75):
ordinary fetches and page loads outside the kept document are blocked, with no
storage, no window of its own and no access to the app's data. Two network
paths remain: a page can send small WebRTC packets to addresses it chooses,
showing those servers the reader's address and slowly carrying data the page
can read; and activating a link opens one empty connection. Public hosts for
that connection reach only a dead proxy, while a numeric local address can
reach the Mac. It is the version's page as the yard keeps it, read as any file
is, so it draws the same on the yard's machine and through the edge, for the
page's owner and for a reader it is shared with. The pane is then three parts:

- **The head**, 52 high: the title over the line of whom it is for, `shared`
  and the bead it came from, each cut short where the pane is narrow, and at
  the right the versions as small buttons, `v1` to `vN`, the one shown picked.
  The head holds the newest six; past them, and at a narrow pane past as many
  as leave the title its room (two at the window's floor), **older…** opens
  every version in the foot. `[` and `]` show the version before and after.
  Where the yard gives the page's host under the edge, which it gives its
  operator alone, **Open ↗** stands last and opens the page there in the
  system browser. When the note box is not focused, the key bar names `⌘O`
  (`Ctrl+O` on Linux and Windows); a reader it is shared with has neither
  the button nor the key.
- **The page**, filling the pane between head and foot: `reading…` while its
  bytes are read, and a version with no page says so there. Another version,
  or another page, is drawn afresh: nothing carries from one to the next.
- **The foot**: **Comments (n)** and the version's words and files (`v3's
  words · its files (2)`) folded to their counts, either opening upward over
  them as the page shrinks (`c` and `f`), the note box always shown, and the
  keys that act on the page now.

The page stands over whatever the window would draw in its place, so it is
hidden, not unloaded, while anything stands over it (the cheatsheet, a menu,
a picture full size, the switcher, About or Feedback) or another sheet is
open, and shows again after. A press in the page gives it the keyboard; a
press anywhere outside it gives the keyboard back to the window.

A page never leaves the window by itself: whatever starts it, a page's move
to another address is refused. Where that address is a web or mail address
(`https:`, `http:`, `mailto:`), a line under the head says "This page wants to
open <the whole address>" with **Open in browser** (`o`) and **Dismiss**
(`x`). Open in browser takes no press until the address has stood a second,
so that a page cannot change it under a press meant for the one before; a
later request replaces the line and stands its own second. That press, and
nothing else, hands the address to the browser. Where WebKit ends the page
(one that ran away, or a crash), "The page stopped." stands in its place with
**Reload** (`r`), which draws it again.

### A page drawn in the window, on Windows

On [Windows](windows.md) the same pane draws the page in the Microsoft Edge
WebView2 Runtime, held to the same cage. Only `158.0.4370.61` is on the list
of proved versions. Even a patch update takes the page back to the browser
until the new version is proved and listed.

### A page drawn in the window, on Linux

On Linux whose WPE WebKit build is on Linux's list (below), or has passed
footplate's own check on this machine (below), and once WebKit has shown, in a
check footplate runs once as it starts, that it can start its sandbox, the
same pane draws the page, held to the same cage (design
footplate-fpfs). Its head, its asked line with its one-second hold, its foot
and "The page stopped." with **Reload** are the Mac's. What differs is how it
is drawn: WebKit paints the page into memory on a thread of footplate's own,
and the window draws each frame as a picture in the pane, at the window's
scale (a fractional one too). WebKit paints the next frame only once the
window drew the last, so a page paints no faster than the window draws. A
page that asks for the reader's colour scheme is told the window's look, light
or dark (a Mac's web view tells it the system's appearance instead).

Because the page is a picture the window draws, nothing hides it: the
cheatsheet, a menu or About draws over it as over the rest of the window.
WebKit stops painting it only while the sheet is away (another sheet, or
Pages shut), the page stopped, or the platform hides the window. A hidden
window unmaps the page when its visibility changes; frames are not acknowledged
while it is away, and painting resumes when the window returns.

What you do in the page goes to it:

- **The pointer and the wheel** over the page, at the page's own
  coordinates: a press, its release and a drag begun in the page (wherever
  the release falls), a double-click as one, and the wheel in pixels or in
  notches. The pointer takes the page's shape (a hand over a link, the text
  cursor over text), the arrow where the window has no such shape.
- **The keys**, once a press in the page gave it them: each key as the
  system's key (its keysym), and a key that types a letter, accented or
  composed (`é` from the compose key), as that letter. The window's keys
  that answer everywhere still answer first: `ctrl+shift+p` shuts Pages with
  the page holding the keys. The Pages keys that are letters (`c`, `f`, `o`,
  `x`, `r`, `[`, `]`), `esc`, `tab` and `ctrl+c` are the page's while it
  holds them; `↑` and `↓` still walk the Pages list, and `alt+↑` and
  `alt+↓` still walk its versions. A press
  anywhere outside the page takes them back.
- **Text an input method commits** with no key of its own goes into the
  page's text field, and **the text it shows while you compose** stands in
  the field as you compose it, underlined (the part the input method
  selects underlined on its own), until it is committed or let go. The input
  method's candidates stand by the page's caret.
- **Copy and cut** (`ctrl+c`, `ctrl+Insert`, `ctrl+x`, `shift+Delete`):
  what the page copies while it handles that key, up to a second after it,
  goes to the system's clipboard, as text. The page's own copy at any other
  time (a script's `execCommand('copy')` from a timer or as it loads, or one
  after another key) stays in the page and never reaches the system's
  clipboard.
- **Paste** (`ctrl+v`, `ctrl+shift+v`, `shift+Insert`): just before the
  key goes to the page, the system clipboard's text is put in the page's
  own clipboard, so the page pastes it. The page reads the system's
  clipboard at no other time: a script that asks to read the clipboard is
  refused, as every permission a page asks for is.

Left out for now: anything but text on the clipboard (an image or a page's
formatting is not carried either way), the page's `event.code` (gpui gives
no hardware key, so a page that reads it sees none), the text around the
caret that some input methods read, WebKit's context menu (a right press
shows none, so there is no Copy or Paste in a menu), and dragging into or
out of the page.

### Open in the browser

Where the pane cannot draw the page, Open hands it to the browser for the
yard's operator. On a Mac whose WebKit build is not on its list, a sentence
over Open says so: "This Mac's WebKit
(<build>) has not yet been checked to keep a page off the network, so the page
opens in your browser. A footplate update may add it.". On Windows the
sentence names the WebView2 runtime ("This computer's WebView2 (<version>) has
not yet been checked…"), or, where the computer has none, says "This computer
has no Microsoft Edge WebView2 Runtime to draw a page in, so the page opens in
your browser.": footplate installs none. On Linux footplate looks for the
system's own WPE WebKit (Arch's `wpewebkit`, an optional dependency of its AUR
packages) as it starts, loads it without linking it, and names its build by a
hash of the files that hold a page off the network. Among them are the programs
WebKit starts, which footplate looks for where WebKit was built to start them: a
folder beside the library on Arch and Debian, one in `/usr/libexec` on openSUSE.
footplate's log keeps a line of what it found (the version, whether WPEPlatform
is there, the system, the sandbox and the hash). Two builds are on Linux's list
(Arch's on x86_64 and Debian sid's on aarch64, each named by its packages), and
where the page does not draw, the sentence says which of these holds, the first
that does:

| Where | The sentence |
|---|---|
| No WPE WebKit | "This system has no WPE WebKit, so the page opens in your browser." |
| WPE WebKit without WPEPlatform (Debian 13's 2.48.3) | "This system's WPE WebKit (<version>) is too old to draw a page here, so the page opens in your browser." |
| `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` set where footplate runs | "WebKit's sandbox is turned off where footplate runs, so the page opens in your browser." |
| `WEBKIT_INSPECTOR_SERVER` or `WEBKIT_INSPECTOR_HTTP_SERVER` set where footplate runs | "WebKit's remote inspector is turned on where footplate runs, so the page opens in your browser." |
| WebKit's sandbox could not start | "WebKit could not start its sandbox on this system, so the page opens in your browser." |
| WebKit needs a library the system does not have | "WebKit needs <library> to draw a page, and this system does not have it, so the page opens in your browser." |
| WebKit stopped for another reason, or drew nothing in time | "WebKit stopped when footplate tried it on this system, so the page opens in your browser." |
| A build whose files could not all be read | "This system's WebKit build (WPE <version>) has not yet been checked to keep a page off the network, so the page opens in your browser. A footplate update may add it." |
| A build not on the list, while footplate checks it | "footplate is checking that this system's WebKit build (WPE <version>) keeps a page off the network; until it has, the page opens in your browser." |
| The check cannot run here | "footplate could not check this system's WebKit build (WPE <version>): <why>, so the page opens in your browser.", where why is one of: "the kernel allows no user namespace (kernel.unprivileged_userns_clone or user.max_user_namespaces is 0)", "AppArmor gives footplate no user namespace it can use (kernel.apparmor_restrict_unprivileged_userns is 1)" (Ubuntu 24.04 and later), "the computer needs a restart to finish a system update" (the update replaced the running kernel's modules, and that kernel has no packet sockets left to count on) |
| The check ran and did not pass | "This system's WebKit build (WPE <version>) did not pass footplate's check to keep a page off the network (<the check's first failing line>), so the page opens in your browser." The line names what got out, or, where the check could not count every packet, "the sink lost <n> packets, so its count is not whole", or, where this WebKit is laid out otherwise than footplate expects, such as "this WPE calls WPEViewClass.render_buffer otherwise than footplate's copy has it" |

The sentence stands over Open also for a page with an address of its own, in
any window, and Open goes to that address. On Debian the library most likely
missing is `libGLESv2.so.2`, of the package `libgles2`, which its WPE package
does not bring.

**footplate's own check.** Arch updates its packages as they come, and a new
`wpewebkit`, `libsoup3`, `glib2`, `bubblewrap` or `xdg-dbus-proxy` build is a
build the list does not name. Where the build is neither on the list nor
already passed here, footplate runs the page cage's proof on it itself, once a
run, in a process of its own (`footplate --page-proof`), as it starts: the
same proof, fixture, counts and
layout check that `scripts/test-page-cage-linux.sh` runs (docs/building.md),
in a user, network and mount namespace of its own whose every route ends at a
counter. It takes about 20 seconds; until it ends, the pane says the build is
being checked and Open stands, and the log says how it ended. Where the build
passed here before, the log says that instead, and no check runs. It needs what the proof needs: unprivileged
user namespaces and packet sockets in the kernel (Arch, Debian and openSUSE
have them in their default state). A check
that cannot run or does not pass is said in the pane and in footplate's log,
and nothing of it is kept: the next run of footplate checks again.

A pass is kept in `proved-wpe` in footplate's state folder
(`$XDG_STATE_HOME/footplate`, else `~/.local/state/footplate`, beside the
log), one line for each build: the format (`wpe1`), the build's hash, the hash
of the check that passed (its fixture, its code, the code of the cage it
checks and footplate's version), the day, the link's residue at its listeners and at the
dead proxy, and the packages. From then on the page draws on that build with
no check, until footplate's version or the check changes, when it checks
again. A line that does not parse counts for nothing. The kept pass is a cache,
not a wall: a page cannot write it, having no file access in the cage, but
anything already running as you could. To take passes back, remove
`proved-wpe` from that state folder, or remove the build's line in it; the
next run checks the build again. With the default folder, remove it with
`rm ~/.local/state/footplate/proved-wpe`.

A window that is not the yard's
operator's has no way to a page with no address of its own in a browser there, so its sentence says
that the page cannot be shown here until a footplate update adds that build or
runtime, or until the check passes while footplate checks it (or, where
neither would, that it cannot be shown here), and no Open stands.

Open hands the browser the page on the yard's web view (`<view>/blobs/<hash>`),
and only where the view acts as you: the window reads the view's `/health`
as the list opens, and its `view.as` (the user `yardr web serve --as` started
the view as) must be your own user. The view serves a page to that user alone,
so the window opens none for another, and makes no token and no signed
address. Where the view acts as another user, Open stands disabled with "Open
this as <user> in the yard's view"; where it acts as none (a view of logins,
one started without `--as`, or no view at all), with "Start the view with
yardr web serve --as <you> to open pages". Where it opens, the line under it
says "The first time, open the address yardr web serve printed.": a browser
that has never had the view's cookie is answered a missing page, and that
address gives it the cookie.

Where the page is a deck (it declares so itself), its row says `deck` before
its size, and Present stands after Open: it opens the same address at the
deck's first slide (`#s1`), and is disabled whenever Open is.

A page the yard does not list for you is not shown, and one opened by its id
that is not yours to read says "This page is missing.". Share, unshare and
erase are the command line's (`yardr page`), not the window's.

## Config

In every window with a yard open, answering or away, "Config" is the first row
of the menu at the yard's chip ([The rail](#the-rail)). It opens the open yard's own
sheet, and so does `cmd+shift+y` (`ctrl+shift+y` on Linux), which shuts it
again: what is the open yard's and not the window's, built as the modes are:
a list column of entries, 220 pixels wide where the modes' list is 288, and
the chosen entry's content beside it, where the conversation was. For the
operator, on a yard that serves the call and answers, the first four are an
overview of the agents that work in the yard, who provides them, which
programs run them, which groups run those and where beads go: "Providers",
"Harnesses", "Agent groups" and "Routing". Then,
for every window, "Agents & you": how the yard's agents work with you, and the
yard's three switches, Shell cards, General cards and Upgrade notices
(below); "Connection": where this machine reaches the yard's web view and its live pages (below); for the operator on a yard
that serves the calls to the window, "Telemetry": the yard's opt-in telemetry
switch (below); and, last, for a yard of this machine on a system with a
service manager, "Start at login" (below). An entry is listed where at least
one of its rows is drawn for the window; while the yard is away that is only
what needs no answer from it, Agents & you, Connection and Start at login,
and the view shows
the first entry listed
where its own is not, the one chosen coming back with the yard. No entry is
there before a yard is, on the first run, and neither is the row. The
list column starts, under the status row, with a head for the open yard: a
dot in the yard's colour, as the chip and the switcher's rows have it, the
yard's name as the switcher lists it, and under it how the yard is reached
(`by this run's socket`, or its address with the account signed in). A
window that is not the yard's operator would read a third line, `you are not
its operator`. The head holds no control; the settings have none, since they
are across yards, so it is what tells the two apart at a glance. While
it shows no tile of the rail is lit, and the yard's chip has a ring.

Like Pages and the settings, Config is drawn as a sheet. You leave it just as
you leave a mode. Click any other item on the rail or use its key to go
straight there. If you opened Config from Chat, one click on Chat takes you
back to the same conversation. `esc` also returns to the last mode, even
if you went from one sheet to another.

Each entry's name in
the list has what it holds counted under it in quiet words, once the yard has
answered (`6 accounts · 2 need you`, `3 on the yard's machine`, `17 groups · 5 paused`, `the yard default ·
9 routes`, `Show me · shell cards off`, `off`, `on`). The content stands as a mode's pane does (Decide's Grants): from
the list column to the window's right edge, a head with the entry's name and
its counts as pills at the right, and under it a body that scrolls, with no
button of its own or foot. Each page draws its pieces as bands, full width,
one under another: a raised ground in a hairline, its fields each read as a
small caption over its value. A band that only reads keeps the room at its
right end that an agent group's ⋯ and switch take. A press on an entry chooses it, and `tab` and
`shift+tab` move to the next and the previous listed, around the ends, without
stepping a row of the mode under the view or shutting the view; on "Agent
groups", "Providers", "Harnesses" and "Routing" they walk its bands first (below). The view opens
on the entry last shown in this run of the window, "Providers" the first
time; the choice is not written to the settings. The settings are across yards
and this is one yard's, so it stands apart from them, and the two never stand
together. It shuts as they do: `esc`, its key again, a press on
the gear, `cmd+,`, a mode or a row opened, and another yard shown; a yard
that goes away leaves it standing on what needs no answer. Of the yard it
changes one thing itself,
an agent group's limit by its switch (below): the Providers entry's steps ask
the yard for a card, which is answered in Decide, and every entry is drawn
from what the yard last answered.

Where something of the yard's providers needs you, the chip carries a small
dot in the accent at its upper right, with no count, and Config's row in the
menu one at its right end. The tooltip of either names the key and says how
many (`Config (cmd+shift+y): 1 needs you`). Three causes need you: a harness kind whose
sign-in was lost, a usage window that is used up, and a kind that a group or
a crew member runs and whose agent could not list its models where the yard
has no earlier list (it is not installed, or the list of someone who runs it
is empty and says why; a list that was not read yet needs nobody). They are
counted by account, each account that needs you once, whatever its causes. At a
yard that tells no accounts each cause counts, and a kind that is signed out
and lists no models counts once, as signed out. A window is used up where its provider says it is used to 100% or
more, or has used all of its limit, and the reset it names is still ahead:
one whose reset has passed stops counting at the next frame, before the yard
tells so. A group that is paused (one that starts agents and has a limit of
0, so it claims no bead) is not a cause: you paused it, and the view shows it
as a state, in a quiet pill of the "Agent groups" head and in its band. The
same dot stands at the right end of the "Providers" entry, where the same is
so; the other entries have none. The dots follow the yard as its events
arrive, with the view shut or open. While the yard is away the row stays
live, since Agents & you and Connection still open, but there is no dot, and its tooltip says the
yard is away after its name and key.

"Connection" is the yard's web view of {yard}, the base address through which
a note's pages open in the browser, and its run base of {yard}, through which
they run, each typed in its field and kept, on Enter or Save, on the yard's
entry in footplate's own settings file: kept on this machine, but each the
open yard's, so it stands here and not in the settings. Each names the
address in effect, the default where nothing is set, with a reset once it is
overridden. A yard behind the JWT edge takes the address its browser enters
it at, `https://my.yardr.dev/y/<name>/` (the edge's root is the account's
own yard), and every link made of the address stands under that path
(`https://my.yardr.dev/y/<name>/blobs/<hash>`). The name is the edge's,
which refuses one it does not take in its own words. Neither address takes a
query: one with the edge's old query is refused with the path the yard is at
now. A yard on this machine that sits behind the edge has a web view that
answers 401 without the edge's token, which a browser opening its own
address cannot carry: the page and file rows of its beads say the web view is
behind a login, and offer no Open, until that browser address is saved. A far
host's login is the browser's own to pass, and its rows offer Open. Of the one yard
`FOOTPLATE_YARD` names nothing is kept, and each row says so. The page's keys
are its fields': a letter typed there is text.

Config's other pages (Telemetry, Start at login, Agents & you and
Connection) stand as Agent groups does, each thing on them a band: a lamp
where it is on or off, its name in the code face with its state under it,
its field or line after it, and what acts on it at the band's right end;
what an act came to stands under the band's face, in the band. Each help
line is under the pointer on the band's name. The consent words stay in
view: each yard switch's sentence on its band, and Telemetry's on the switch's
band and, after the payload, the deletion sentence. None of these pages
counts anything or has keys of its own, so their heads hold no pills and
they have no key hint bar.

"Telemetry" is the yard's opt-in telemetry switch, listed for the operator's
window alone, on a yard that answers and serves the calls to it: a hosted
yard serves them to no request down the link, and a yard from before them
has none. Off, the consent words and Turn on; on, the install id with a copy
of it, the next payload as the yard returns it, and Turn off. Where the yard
takes no change from where the window reaches it, the page stands read-only,
with the yard's web view to change the switch in, and Open where that view
answers. Its count line says `off` or `on`.

"Start at login" is whether the yard of this machine starts at login: its
daemon, and herdr's server, by the one service every yard on the machine
shares. It is listed for a yard of this machine alone, the yard away or not,
and never on Windows, which has none; a system the yardr of the yard's home
says has no service manager to write to lists no such entry. Its switch,
off and on, its help line (under the pointer) and the faint line for what came of a switch are
[Starting and stopping the yard](yards.md#starting-and-stopping-the-yard)'s.
While yardr is asked the page says `asking yardr what starts at login…`, and
where it could not be read, that it could not, with why in the faint line.
Its count line says `off` or `on`.

"Agents & you" is how this yard's agents work with you, one of four styles,
and the line they know about you, both read through the yardr of the yard's
home when the entry shows (`asking yardr how agents work with you…` while it
reads, and what came instead, with try again, where it could not be read) and
saved by Save or Enter in the line, for the next session. On a yard at an
address, and for a window that is not the operator's, the style and line are
the operator's there, read-only: `Set by the operator on {yard}.`, and they
are changed on that machine. Under them, on the operator's window alone and
not while the yard is away, are the yard's three switches, each with a
sentence on its band. Shell cards is whether the yardmaster may ask you to
run a shell command on the yard's machine. General cards is whether it may
ask you to run a `yardr` command that has no card of its own. For both you
see the whole command before you approve it, and the yard cannot check what
it does. Upgrade notices is whether the yard mails you when a new release of
yardr is out; it installs nothing. Each stands as the yard tells it. Turning
Shell cards or General cards on asks first, in a popover at the switch with
the same sentence, Cancel and Turn on, and only Turn on changes it (esc or a
press outside sends nothing, and the view stays). Turning either off, and
Upgrade notices either way, goes at once. What the yard refused is said under
the switch in its words; a yard from before `SetSwitch` says so there, with
the command to run on its machine (`yardr settings set shell_cards true`). A
switch nobody has set on a yard of this machine stands at the yard's default:
Shell cards off, General cards on, Upgrade notices off. A yard at an address
that does not tell General cards or Upgrade notices is from before the switch
and has no row for it; Shell cards keeps its row there, read-only, with a
`Changed on …` tip. On a yard at an address, over the edge or paired direct, a
live switch turns the same way for the operator's window, with the same
confirm, since the yard serves the change to a device of its operator; the
style and line above them stay read-only there. The page's keys are its line's: a letter typed there is text.

"Providers" is the yard's sign-ins and keys, its accounts, as the yard last
answered `Providers` and `ProviderStatus`, drawn as yardr-design's frames of
`directions/7-accounts.html`: a band for each provider, who is paid, and in it
a line for each account there. Its head has three count pills, each a lamp and
a number: the accounts whose lamp is green, red and hollow, in that order. A
provider with one account is one line, the account's name under the
provider's; with several, the provider's name stands on a line of its own with
no lamp, and the accounts under it with a hairline between.

- An account's line reads: its lamp; its name in the code face as the yard has
  it (`jo@example.com`, `ada's key`, `your sign-in`, `env file of drafts`) with
  its plan after it in grey, which gives up its room first; its usage windows;
  "Harness" over the harness; who runs on it (`4 groups`, `1 group · 1 crew`,
  `1 crew`, with `1 paused` where some of its groups are and not all); its ⋯
  and its switch.
- Under the name stands the one line that needs saying, or none: `off`, or
  `off · yardmaster still runs on it` where crew are on it; why the yard cannot
  tell its login; `choose a model, or set provider` under a band headed
  `Provider not known`; `nothing runs on it yet`; or what turned the lamp red
  where its limits do not say it (`over pace`, `5h used up until 02:21`).
- The lamp is red for a lost sign-in, a window used up or past its pace, or a
  refused act; hollow where the account is off or nothing runs on it, whose
  pace turns nothing red; ringed in rust where its harness lists no models for
  those on it, counted with the hollow; green otherwise. A band with a red line
  has a red edge.
- Its windows are the rows of the yard's status that one of its sources
  answered for its provider and its login, and no other account's: each a label
  over a grey bar 72 pixels long, with a 2-pixel tick where the yard would have
  it by now, and the percent. The bar is never coloured. When it resets, and
  when the yard was last told of it, are under the pointer. Where two sources
  answer, each window's label begins with its source's name.
- Where there is no window, "Limits" stands over why, and the pointer has the
  rest: `billed by use` (`A key: it costs money as it runs, and nothing here
  will stop it.`), `usage not read` (the source's name and its own words), or
  `limits not known` (`No source of this yard reads zai's limits.`, or
  `codexbar answered with no limits for zai.`). None of the three needs you. A
  source that has told nothing yet leaves the place empty.
- A lost sign-in stands there in red, in place of the windows: `sign-in lost 2h
  ago`, with `Sign in again` beside it where the yard can lead that sign-in
  (the machine's own, or the operator's key). Any other has no button and says
  what to do, whole: `sign-in lost 2h ago. Set by the env file of nightshift:
  sign in again on the yard's machine`.

The switch is on until every group of the account is paused. A pull turns the
account off or on at once (`ProviderStep` `off` or `on`, with the names of the
groups on its line and no other's): the yard pauses those groups, or gives each
its earlier limit back. Crew go on. No card, no question, no Undo: pulling it
back is the undo. An account that no group runs on has no switch. A refused
pull springs back, with the yard's words in a popover at the switch under where
it went back to (`jo@example.com stayed on`), until the next act, `esc`, or the
view shut.

The ⋯ menu has `Show its groups` (G: Agent groups, walked to the first of the
account's groups, or the page alone where only crew run on it) and, where the
yard can lead the sign-in, `Sign in again…`, whatever the yard believes of it:
it asks for the step's card (`ProviderStep` `sign_in`), which opens in Decide,
and reads `in Decide →` while that card is open. Installing, signing in to a
harness not in use and Remove sign-in are on "Harnesses".

The page's foot is the key hint bar: `tab switch`, `space pull`, `. menu`,
`G its groups`. Tab walks the accounts, the walked one edged in the accent, and
past either end goes on to the next entry. Where no account has a switch the
bar says `tab account` and no `space`. Where the pane has no room for the
line, as at the window's least size, it wraps to three: the name with the ⋯ and
the switch, the windows, and the harness with who runs on it (`Claude Code · 4
groups`). A yard with no account has one quiet sentence, `No account yet. Sign
in to an agent under Harnesses.`, no pills, and `no account yet` in the list.

**A yard that tells no accounts** (yardr 0.28 and older) has a band for each
provider instead, with the kinds not in use under them, drawn as yardr-design's
held Providers frame (585f, `directions/6-held.png`). The rest of this part is
that page. Its head has three count pills, each a lamp and a
number: the bands whose lamp is green, red and hollow, in that order, which
add up to the bands. Under the head, with no line of words, key or names of
columns over them, stands one band for each provider that a group or a crew
member burns, each one line of the frame's cells: a lamp; the name in the
code face with its plan under it; the usage windows; "Harness" over the
harness; how many groups burn it; its ⋯ and its switch. A band wraps its
cells to lines of their own only where the pane has no room for the line, as
at the window's least size.

- The bands come in the order the provider's first such kind comes, each named
  by the provider's maker (Anthropic for `claude`, as the yard's own table of
  makers says; a word the table has no maker for is shown as it comes). A
  harness may reach several providers, as pi and opencode do, which bring
  others' models and leave a group to say which it burns, so a kind in use
  stands in the band of each provider its groups and crew members burn. A
  group or crew member that names no provider leaves its kind where it stood
  before the yard named any: under the harness's own maker, or, for a harness
  with none of its own, in a band of its own under its label.
- A lost sign-in, a window used up or past its pace, or a refused act turns
  the lamp red. If the agent could not list its models and the yard has no
  earlier list, the lamp has a rust outline, counted with the hollow lamps
  unless something turns it red. Otherwise the lamp is hollow where every
  kind is off and green where any is on.
- Under the name stands the plan, where the yard gives one, then `over pace`
  or the first cause that needs you. A lost sign-in or a used-up window reads
  in red (`Claude Code sign-in lost 2h ago`, `5h used up until 02:21`).
  A missing model list reads in rust with the yard's reason
  (`Claude Code lists no models: list timed out`). Hold the pointer over the
  name for all the causes in full, or when the yard last told of the
  provider (`as of 5m ago`). A sign-in lost
  and a kind that lists no models stand in each band the kind stands in, a
  window used up in the band of its provider. What stands in no provider's
  band (a kind not in use, or that the read has not, a provider no use burns)
  has a band of its own after the providers' bands. No list of needs stands
  above them.
- The usage windows, after the name, each its label over a grey bar 72 pixels
  long with a 2-pixel tick in the ink where the yard would have it by now (the
  share of the window that has passed, where the provider says), and the
  percent after the bar. The bar is never coloured, used up or over its pace:
  the lamp says so. When it resets is under the pointer, with the whole label
  (`weekly: resets 4 Dec 01:53`, `5h: used up until 02:21`). What a provider
  leaves out is left out. A band of two answers (two logins of one word) names
  each window by its login. Where a band has no window to draw, "Limits"
  stands over why: `usage not read` (the source's own words under the
  pointer), `no limits known`, or `no source of this yard reads Muse Code's
  limits`, none of which needs you; in a narrow band the line wraps inside
  the cell.
- "Harness" stands over the labels of the kinds that reach the provider.
  Hold the pointer there for each agent's models. If the yard kept the last
  list when a read failed, the models stand as usual with a quiet line below
  them (`models from an earlier read: list timed out`). This raises no need.
  A yard that keeps a list for each login has the models of all who run the
  harness there, each once, with a quiet line where one login's has none
  (`not listed for every login: not signed in`), and says `models not read
  yet` until one was read.
  After the harnesses comes `7 groups`, or `4 groups · 1
  paused` where some of them are paused and not all; `1 crew` where crew alone
  burn it.

Under the bands in use, a "Not in use" heading stands over a band for each
kind the yard can bring in and does not run: one installed on the yard's
machine, or with a file the yard can fetch for it, that has a way to sign in.
Each is quieter, in a dashed edge on the window's ground, with a hollow lamp
(red where its sign-in was lost), the maker in faint words and how the kind
signs in; three lamps, `installed`, `signed in` and `in use`; and at its right
end its chip and at most one button, the next step: `Sign in again`,
`Install` or `Sign in`. There is no step that makes a group.

Install and Sign in ask the yard for their card (`ProviderStep`), which it
files on its providers journal, or answers with the one that stands for the
step already. The card is opened in Decide, current, as soon as the queue
holds it; the view shuts as for any band opened. While a step's card is open
its button reads `in Decide →`, and a press opens that card again and asks
nothing. While the yard is asked, every step is inert.

A band that holds one kind has a switch at its right end, on while the kind
is in use and off while every group of it is paused. A pull turns the kind
off or on at once (`ProviderStep` `off` or `on`, with the names of the groups
that band counts from the yard's last read): the yard pauses those groups, or
gives each its earlier limit back. A yard from before the names is asked once
more, by the kind. The crew goes on: while the kind is off and a crew member runs
it, the band says so under its name (`off · yardmaster still runs on it`, with
the kind's label before it where the band has several kinds). No card, no
Decide, no question, no Undo: pulling it back is the undo. The switch stands
as pulled until the yard answers, and the status is read again. A band of
several kinds has no switch; its ⋯ menu has `Turn off <kind>` or `Turn on <kind>` for each,
acting at once the same way.

A refused step springs the switch back: the band's lamp and edge turn red and
a popover stands at the switch (or the ⋯, or the band's end) with where it
went back to in red (`Codex stayed on`, `stayed off`, `stayed signed in`),
the yard's words under it (`group reviewers: not found`; for a sign-in to be
removed, `Codex is run by crew porter: move them to another harness first`),
and a button for the sign-in or install the kind needs where it needs one. It stands until the next act, `esc`, or the view shut.

A band's ⋯ floats its menu over the page under it, nothing under it moving.
The kit menu does not show shortcut hints beside its press-handler items:
`Show its groups` (G: Agent groups, walked to the first of its groups),
`Ask its limits again` (⌘R, Ctrl+R elsewhere: the status read again), then
under a rule the turns of a band of
several kinds, `Sign in again…` for each kind the yard can sign in
(installed, with a way to sign in; `Sign in to Codex again…` on a band of
several kinds), whatever the yard believes of its sign-in, since a sign-in can
end in words the yard does not know and its band then offers no step: it asks
for `ProviderStep` `sign_in` as the band's own button does, the card opens in
Decide, and while that card is open the item reads `in Decide →` and opens it;
a refusal stands at the band as for the button. Then, in red, `Remove Kimi's
sign-in…` (⌘⌫, Ctrl+Backspace
elsewhere) where the kind is signed in and off (every group of it paused, or
none running it; a band under "Not in use" has it as its one button). That
asks first, in a popover at the ⋯: `Remove Kimi's sign-in?` in bold, and under
it `This deletes your key and signs Kimi out on the yard's machine. Accounts
set by an env file stay.`, with Cancel and Remove in red, which acts at once (`ProviderStep` `remove`, weighed). Cancel,
`esc` and a press outside shut it, asking nothing; the band neither grows nor
moves. A press outside a menu, a second press on the ⋯, `esc`, an item, the
other entry and the view shut it.

The page's foot is the key hint bar: `tab switch`, `space pull`, `. menu`,
`G its groups`. Tab walks the bands (and past either end goes on to the next
or the previous entry), space pulls the walked band's switch, `.` opens its
menu, and G, ⌘R and ⌘⌫ do its menu's items.

A kind signed in and on that no stage uses (no group of it, or none a route
names) says `no stage uses it yet`, in quiet words that go nowhere: under "Not
in use" after its lamps, in place of a button, and in a band in use under its
name (with the kind's label before it where the band has several kinds). A
kind turned off (every group of it paused) says nothing of it, since no bead
would reach it either way. A band in use whose kind's
sign-in was lost carries the same `Sign in again` at its right end, which asks
for the same step, whether the session was a crew member's or a group's. A
yard from before these fields offers no step and no band under "Not in use".

Under the bands one quiet line names the kinds not in use that the yard cannot
bring in, by label: `Not brought in by this yard: Grok, Kiro, pi.` Where the
pane has no room for a band's line (about 900 pixels wide at the usual text
size, as at the window's least size), the name and the windows take what the
line leaves, and the rest wraps to lines of their own.

"Harnesses" is the programs the agents run in, from the same answer: a band
for each under one of two headings, `On the yard's machine` and `Not on the
yard's machine` (one with nothing under it is not drawn), which the head's two
pills count, green and hollow. A band reads the harness's name in the code
face with its maker under it, and the name people know it by where its own
does not hold it (`OpenAI · ChatGPT` for Codex; `many providers` for one with
no maker); three lamps, installed, signed in and in use; how many models it
lists; and at its right end its ⋯. It has no switch: turning off is a
provider's or a group's. Where the harness is not installed, Install stands in
place of the ⋯, and where it is installed, not signed in and the yard can lead
the sign-in, Sign in does: each files its card and opens it in Decide, as on
Providers. A harness that is installed and signs in on its own screen alone
says `signs in in a terminal` where the last two lamps would be, and how under
its maker (`start opencode in a terminal, and sign in on its own screen`). The
kinds the yard cannot install are the quiet line under the bands, `Not brought
in by this yard: Grok, Kiro, pi.` Below about 900 pixels of pane a band wraps:
its name with its right end, then the lamps, then the models.

A press on `3 models` opens them in the band, under a hairline, and the bands
under it move down; one band's stand open at a time, and a second press shuts
them. The yard is asked for the harness's lists as they open, each once. First
stands when they were read, and why the last read failed where it did (`list
read 4m ago · the last read failed: …`), then a line for each model: its name,
its id in the code face, and its efforts, where there is one to choose. Where
the sign-ins of a harness list different models there is a part for each,
headed by the names of its accounts (`jo@example.com`, `jo@studio.example ·
ada's key`), with its own line where its read failed, and `the lists differ by
account` stands after when they were read. A yard that tells no accounts has the
groups and crew members on each in their place (`builders · yardmaster`); the count is of the models of all the
parts, each once. `models not read` stands until the yard has read a list.

The ⋯ menu has `Its models`, `Sign in again…` where the harness is signed in
and the yard can lead it, and, apart and in red, `Remove sign-in…`, which asks
in the popover above. The yard refuses to remove the sign-in of a harness that
a crew member or a group that is on runs, and says so at the band as any
refused step does. The page's keys are `tab harness`, `⏎ its models` and
`. menu` (or what stands in its place: `. install`, `. sign in`), with ⌘⌫ for
Remove sign-in…; while that asks, `esc cancel` and `⏎ remove`. A yard from
before it said what is installed has one quiet line in place of the bands.

"Agent groups" is what works the yard's stages, as the yard last answered
`Groups`: one band for each group an agent runs in (its runner `herdr`), in
the order the yard's store has them (by name), one under another. A person's
group (`manual`), a script's (`exec`) and a peer's are not listed or counted
here. A band is 48 pixels high with 6 between (look.md's bands as rows), and
reads the group's name in the code face, with a lamp before it (green, hollow
where the group is paused, red after a pull the yard refused), then its fields,
each a small caption over its value, every value in the code face at one size
on one line, in columns every band shares, and at its right end its ⋯ and its
switch:

| Field | Says |
|---|---|
| Harness | the label of the kind the group runs: the one its config names or, where it names none, the one `Providers` lists it under (the yard's default kind); the runner where no kind is known |
| Account | the sign-in the group runs on, by who is paid and the yard's name for it: `Anthropic · jo@example.com`, `Anthropic · ada's key`, `OpenAI · your sign-in`, `zai · env file of drafts`. `not known` where the yard cannot tell it, with why under the pointer; `Provider not known` for who is paid where nothing says |
| Model | the group's model, typed as the yard's config has it; "harness default" where it names none |
| Prompt | the file its role prompt is read from, by its name (`builder.md` for `roles/builder.md`), the whole path under the pointer; `none` where it names none |

How many sessions of the group may run at once, its limit, is its switch's
tooltip (`3 at once`; `paused · 2 at once when on`). A yard too old to tell its
accounts (`accounts` in `Providers`) has bands without that field. A crew
member's band has the same fields but the prompt. Where its sessions run on
several accounts it shows its main session's, as the yard says it
(`crew_main`), and the others stand under the pointer. A yard that tells
accounts and not that has it worked out: of the member's accounts the
operator's, one of its own before the machine's login. The names
stand in one column, as wide as the page's longest name needs, so that no name
is cut while the band has the room; where it has not (a long name beside the
list in a window of 1200), the column is the room the fields leave, and a
longer name ends in an ellipsis, its whole under the pointer. An agent group
is paused where its limit is 0, as the yard counts it, whatever it remembers
of the limit before. A paused group's band keeps its raised ground with its
words quiet, its lamp hollow, and `paused` stands under its name.

The switch, 30 by 18 and in the accent while the group runs, pauses or resumes
it at once: no question and no card, and pulling it back is the undo. It moves
the moment it is pulled and the window writes `PutGroupSettings` with the
group's limit alone (0 to pause; to resume, the limit `yardr provider off`
remembered, or 1 where it remembers none, since a pause by the switch
remembers nothing), over the limit it was read at, and stands the group the
yard answers. A pull the yard refuses springs back: the band's lamp and edge
turn red and a popover opens at the switch, which says where the group went
back to (`kimi-builders went back to paused`), the yard's words under it,
and, where the group's harness needs a sign-in or an install, a button (`Sign
in to Kimi…`, `Install Kimi…`) that takes the step its Providers band offers,
filing its card and opening it in Decide. The popover stays until the next act
on the page or `esc`. A pull whose answer was lost may have run all the same:
the edge sent it down the link and heard nothing back (`no_answer`), the wait
ran out after it was sent, the connection went, or what came back could not
be read. It springs back and turns the band red too, but the popover's first
line says `kimi-builders may not have changed; reading it again`, with the
error's words under it, while the groups are read again and the switch comes
to stand as they say. The edge's `away` and `busy` (answered before the call
was sent) and a connect that gave up (which sent nothing) are refusals too:
the popover says where the group went back to, and nothing is read again.

The ⋯ opens a menu that floats over the page under it, nothing under it
moving, with each item's key at its right: Edit… (`⏎`, below) and Copy
command (`⌘C`, `Ctrl+C` on
Linux and Windows) puts `yardr group show <name>` on the clipboard. A press
outside it, a second press on the ⋯ or `esc` shuts it.

Edit… floats a panel under the band, over the bands below, which stay where
they stand; while it stands the band's ⋯ is filled, as for its menu, and the
key hint bar holds the panel's keys alone: `esc cancel`, and `⏎ save` once
something changed. It holds the group's Model (a Select of `harness default` and the
models its harness's agent lists, or its harness file offers where the agent
lists none, the group's own first where the list lacks it), its Effort,
At once (a stepper, 1 or more), and two lines to read: its Account, as the band
says it, with `set by its env file`, `the yard's own` or why it cannot be told
under it, and the prompt's path (the context drawer and Build edit the prompt).
An account cannot be picked here, and a `login_for` set in a terminal is left
as it is. A yard too old to tell its accounts has no Account line. The models are the group's own list, with their names,
providers and the line that says when it was read, as in [a crew member's
menu](#switching-what-a-crew-member-runs-on), and the Effort is a Select of
the levels of the model picked, gone where there is nothing to choose. On a
yard too old to keep these lists the Effort is a field: a level of the
group's kind, empty for the harness's own; the yard refuses a level the kind
lacks, naming those it has. A Select's list floats over the panel, so the panel and
its foot stay where they stand while it is open; `↑` and `↓` walk it from
the choice, `⏎` picks, and `esc` or a press outside it shuts the list
alone, so that a second `esc` or press shuts the panel. The Model's list ends
with `Other model…`, whose field takes the id of a model that no list names as
[the crew member's](#switching-what-a-crew-member-runs-on) does: the foot shows
the change while it is typed, `⏎` takes the id and a second `⏎` saves, Save
does both, and the key hint bar holds `esc back to the list` and `⏎ use this
model`. Its foot lists each setting changed as it was → as it is,
and where more than an effort alone or a limit alone changes, the line `code:
changes what each session the group starts runs`; then Cancel and Save, which
stands disabled while nothing changed. Save writes at once, with no card, no
review and no unlock: `PutGroupSettings` with the changed keys alone, held to
the values the panel read (`expect`), and `weighed` where that line stands.
The panel shuts and the band reads the group as the yard answers it. A
refusal (the group changed since it was read, a bad value) keeps the panel
open with the yard's words in red in its foot; a call that got no answer (it
timed out, or the edge sent it and heard nothing back) says it may or may not
have saved, not in red, and the groups are read again. Cancel, `esc`,
a press outside the panel and any other act on the page shut it with nothing
saved; `⏎` in it, or in its Effort field, saves. After a save the key hint
bar adds `⌘Z undo <group>` (`Ctrl+Z` on Linux and Windows): `⌘Z` writes the
settings it changed back as they were, once, held to the group as the save
left it, and the key goes. A read of the group that differs from what was
saved drops it. An undo the yard refuses, or that gets no answer, is said in
the popover at the band's switch (`<group> was not put back`); one that got no
answer reads the groups again.

The keys: `tab` and `shift+tab` walk the bands in order, the band walked to
edged in the accent, and past the last or the first go on to the next or the
previous entry; coming to "Agent groups" by `tab` the walk stands on the first
band, by `shift+tab` on the last. `space` pulls the walked band's switch,
`⌘C` copies its command and `⏎` opens its Edit, as the
menu's items do. The page's foot is a key hint bar, `tab switch  space pull
⏎ edit`, with `⌘Z undo <group>` after a save. A value longer than its column
ends in an ellipsis, and the whole is under the pointer. Where the pane has no
room for the fields in one line, as beside the list at the window's least
size, they wrap to lines of their own. The head has two counts at its right,
each a lamp and its number: the green lamp with the agent groups running and
the hollow one with those paused (`● 7  ○ 4`). Under the groups a "Crew" heading counts the crew members that run a
harness kind, as `Providers` lists them, one band each with its harness and
the model it asks for ("harness default" where it names none). A yard with no
agent group says so in one line.

"Routing" is where beads go, as the yard last answered `Routes`: the routes of
stages (a seat's, which names a role and no stage, is not drawn or counted) of
the yard's own, those with no depot, which every depot that has none of its own
with the same filters follows, and of those the ones a link of which names an
agent group (or a group the yard's groups do not have): a route to a person's
group or a script alone is not drawn or counted. A depot's own routes are not
drawn: a stage's group is chosen in the context drawer's Group tab. While the entry shows, its stages stand
under it in the list column, in the code face, each with its count of routes
at the right: in the order the flows serve them (`Flows`: the depots in their
order, each flow's stages in travel order, each stage once) and then the
stages no flow has, by name, each with a lamp before its name: who takes a
plain task there now, as the page's head says it below (green where a group
takes it, red where it waits, hollow where that is not known or no route
takes it; no lamp from a yard that says nothing of now). The page shows one
stage's routes, the first stage's until another is pressed, which the window
keeps for its run and writes nowhere. The pane's head names the entry, the
stage in the code face and, in one pill, who takes a plain task in the stage
now (a bead the stage's first route that sets no filter takes): `a plain
task: → builders` with a green lamp, `a plain task: waits` with a red one
where the route's chain ends at its `wait` or runs out with no group taking,
`a plain task: not known` where it ends at a link the yard cannot judge, and
`a plain task: no route` where no route of the stage sets no filter, both
hollow. At the head's right, `10 routes`. Then the routes, in the order the
yard tries them, each a band:

- Its number in that order, then "Takes" over what it takes, in the yard's own
  words (those of `route list` and `group show`), in the code face, joined by
  a middle dot: `type task`, `label eyes` or `labels difficulty:3,
  size:large`, `P0-P1 beads` for a bead priority of 1 and `P0 beads` for 0,
  `originator sam`; `a plain task` where it sets none. A route that names no
  originator takes the operator's beads alone, as every such route does, and
  one that takes `any` originator takes every bead it could see; neither
  says anything of it. The column is as wide as the stage's longest words
  need, from 150 to 260 pixels, and words longer than that end in an ellipsis
  with the whole under the pointer. The route's note is not drawn.
- Its links, left to right with a `›` between: the route's group and each of
  the groups tried after it, each the group in the code face with a lamp and
  what the yard says it would do with a bead now under it (`Routes`' `now`,
  matched to the links by place): `takes now` (green), `held · Weekly over
  pace`, `held · 5h 95%` or `held · machine load 82%` (red; the condition
  that failed in short words, the first where several did), `paused`
  (hollow), `used up until 02:21`
  (red, the time as the Providers entry says it) and `not known now`
  (hollow). The links after the last the yard judges stand quiet, with no
  lamp and no line. Under the pointer a link says its condition as typed
  (`Weekly<target+10`) and what the yard said of it now (`now: Claude's
  Weekly window is 57% used, the route asks under target 37.9% + 10`). The
  yard's own `wait` ends a chain, anything after it is never tried, and it
  is no link of its own. A yard from before `now` draws the links with no
  lamp and no line, and the head with no pill.
- At its right end its ⋯, whose menu floats as Agent groups' does: Show its
  group (`G`: "Agent groups" at the band of the route's first group that is
  an agent group's, walked to), Copy command (`⌘C`: `yardr route list
  --stage <stage>`), Edit links… (`⏎`) and, over a separator, Delete route…
  (`⌘⌫`, in red).

A route is changed at once, as a group's Edit… changes a group, with no card
and no unlock: every change of a route moves where the stage's beads go and
what they cost, so each goes `weighed`, the panel or the popover being the
person's gate, and each is held to the route as the page read it.

- Edit links… (or `⏎` on the route walked to) floats the Edit panel under the
  band's ⋯, 600 pixels wide, nothing under it moving: each link of the chain
  a line of its own, its group a Select of the yard's groups ("Group" for the
  first, "Else" for each after it), its condition a field in the code face
  (`always` where it has none), and its remove mark (`×`; the first link
  stays while it is the only one). Under them the chain's end, `wait` or
  `nothing` (a bead no link takes then goes to the next route that matches),
  with `+ else` beside it, which adds a link before the end with its picker
  open. A link's list floats over the panel and walks by keys, as the group
  panel's do. The foot says the chain as it was and as it will be (`Links
  builders › wait → builders › muse-builders › wait`), the weight line
  `code: changes where the stage's beads go`, and Cancel and Save, which
  stands disabled while nothing changed or a link has no group. Save sends
  `PutRoute`'s `set` with the new chain, the chain read as `expect`; the
  panel shuts on the answer and the band shows the new links. A refusal (the
  route changed since it was read) stays at the foot in the yard's words, in
  red, with the panel open; a call with no answer says it may or may not
  have saved, and the routes are read again. A route's filters are not
  changed here: the yard refuses that, and Delete and New route… do it.
- New route… (the button at the head's right, or `n`) floats the same panel
  under it for the stage shown, with Type, Label and Priority fields over the
  links (each empty for none; the priority a number, `1` taking P0 and P1).
  Save sends `add`; the band stands where the yard's next read of the routes
  puts it.
- Delete route… (or `⌘⌫` on the route walked to) floats the popover that asks
  before what cannot be undone, at the ⋯: "Delete this route? Beads it takes
  go to the next route that matches.", with Cancel and Delete in red. Nothing
  is sent until Delete, which sends `rm` with the chain read as `expect`;
  Cancel, esc and a press outside send nothing. A refusal stands at the ⋯ in
  the yard's words until the next act.

While the panel or the popover stands, its band's ⋯ stands filled and the key
hint bar holds only what acts there: `esc cancel`, and `⏎ save` once Save
takes a press (or `⏎ delete` in the popover). After a save, an add or a
delete the bar adds `⌘Z undo` (Ctrl+Z on Linux and Windows), and ⌘Z makes the
one call that puts it back, once, from the yard's answer: a `set` of the chain
it was over the one it is, an `rm` of the route an add made, an `add` of the
route a delete took (under a new id). The undo is Routing's own, beside Agent
groups' one: a newer change replaces it, and a read of the routes that differs
from what it left drops it, with its hint.

The keys: `↑` and `↓` walk the stage's routes, the one walked to edged in the
accent, and stop at either end; `tab` walks them too and goes on to the next
entry past the last. `.` opens the walked route's menu, `G` shows its group,
`⌘C` copies its command, `⏎` edits its links, `⌘⌫` deletes it after asking and
`n` opens New route…. The page's foot is a key hint bar, `↑↓ route  . menu  G
its group  ⏎ edit links  N new route`, and `⌘Z undo` while a change can be put
back. A yard with no default route says so in one line.

It is read in four calls, and writes in three, `ProviderStep`, an agent
group's `PutGroupSettings`, above, and a route's `PutRoute`. `Providers`
is read when the window becomes the operator's, when the yard is read whole,
and each time the view opens. A yard that keeps lists of models answers it
from what it keeps, and is asked for one list as a menu or a panel shows it; it
is asked again when a group is set, removed or renamed, a crew member set or
removed, a login led, or a harness stopped at its login screen, a burst once and
once more. An older yard runs its agents for each answer, for up to 20 seconds,
and no event or clock asks it: what is read stands until the next of those. `ProviderStatus` answers from the yard's store and runs nothing: the
plans and windows, the groups paused and the sign-ins lost. It is read with
`Providers`, and again on each event that changes what it says, so that both
dots and the pane follow the yard as it happens, with the view shut or open:
a limits answer told (`limits_read`), a group set, removed or renamed, a login led, and
a harness stopped at its login screen (`session_harness_error` of the reason
`not_logged_in`). A burst of those reads once, and once more when that read is
back, never once for each event. `Groups` and `Routes` answer from the store
too, and are read wherever `Providers` is (and so, with the view's list
counting them, whichever entry shows), and again on the events that change
them: `group_set` reads the groups, `group_removed` and `group_renamed` both,
since the routes that name the group change with it, and `route_added`,
`route_set` and `route_removed` the routes; a burst reads once and once more,
as the status does. Choosing an entry asks nothing.

While the yard is asked the pane shows what it last read with one quiet line,
"asking the yard", or that line alone before any read; the same line stands
over any entry, for the read that entry draws. What `ProviderStatus` says stands before `Providers` has
answered, so that what needs you shows at once, in rows of its own, and the
providers' bands follow. A read that
fails says so in plain words over what was last read, in no red: `Providers`
is tried again when the view opens, and `ProviderStatus` by the next read,
which clears the words. A yard from before `Providers` says it has no such
method: the item is not drawn, in no notice, until the yard is read whole
again. A yard from before `ProviderStatus` shows the view as it was before it,
with no plans or windows and no cause but a kind that lists no models, and no
event asks it again until the yard is read whole. A yard from before `Groups` or `Routes` says it has no such method: the entry
says that the yard's yardr is older than the read and from when it needs one
(`this yard's yardr is older than the Agent groups read (it needs yardr from
2 Dec 2026 or later)`), in plain words and no red, and no event asks again
until the yard is read whole or the view opens; any other failure is said over what was read
(`the groups could not be read: …`), and the next read clears it. A window
that is not the operator's draws no item and asks nothing.

It leaves out what comes after it: every edit (a provider's steps as the
band's own, a group's model, prompt, limit or login, a route's links), choosing
the limit a group has when its kind is turned on again (the yard's card gives
back what it remembered), uninstalling a harness, usage windows on a group's
band, usage for a kind that no source of the yard reads, a depot's or a line's
own routes, and sorting or filtering the bands.

## Settings

`cmd+,` opens the settings as their own sheet, with the sections down the
left side and the file they are kept in as a footer, with what opens its
folder. A change is drawn at once and kept for the next start:

- This window: the text size, 11 to 20 pixels, a pixel a step; 14 is the
  usual size. Everything that goes with the text goes with it: the left
  column, the rows, the logo. And the menu bar item, on Linux the tray's,
  which [Closing the window](#closing-the-window) has, with its mark.
  And "about footplate", which opens [the About card](#about).
- Appearance: light, dark or auto. Auto is the desktop's look, and follows
  it when it changes while the window is open.
- Notifications: what the system tells of, which
  [Notifications](#notifications) has.
- Yards: the yards the window keeps, each as a card with its name, its
  kind, how it is reached, whether it is open and what waits in it, with
  Open and a … menu holding pair again, rename and remove; which
  [A yard at an address](yards.md#a-yard-at-an-address) has. No card carries
  a setting of the yard: start at login is in its [Config](#config).
- Voice: talking with the yard by voice, off until it is switched on,
  which is the opt-in. The key is your own OpenAI project's, typed
  into its masked field and kept in `voice.key` beside the settings,
  for you alone, never in the settings file; where
  `FOOTPLATE_OPENAI_KEY` is set it is read first and the file is not
  read. Under the field, one plain line says what a voice session
  sends to OpenAI and what is kept of it. The section's `voice` picker
  chooses which of OpenAI's voices speaks: a field with a chevron, which
  opens, floating over the section and walked by `↑` `↓` and `⏎`, the list
  of the thirty-one the Live reference gives, with a note of
  language and accent on each OpenAI's guide describes, and `default` first,
  which leaves the choice to OpenAI (marin at present) and keeps nothing in
  the settings file. OpenAI fixes a session's voice when it starts, so a pick
  is heard from the next session, and one that stands is left as it was; a
  voice OpenAI refuses, from a settings file edited by hand, is refused in
  its own words as a refused key is. The `microphone` picker under it
  chooses which microphone a session hears through, in the same manner:
  `System default` first, which is what a session uses where nothing is
  chosen and keeps nothing in the settings file, then each microphone the
  machine lists, by what the system calls it with its id quiet beside it,
  the name and the id each ended by an ellipsis where it is too long for
  the row. The machine is asked when the section shows and each time the
  list opens, so a headset plugged in since is there. The pick is kept by
  that id, and the devices open as a session starts, so it is used from the
  next session and one that stands is left as it was. A microphone that is
  not plugged in when a session starts is not used: the system's default is,
  and the field says `not found` beside its id until it is back. With voice
  on, the composer of an
  open conversation has one button at its bottom right: Voice while the
  line is empty, and a tap starts a session with whom you are talking;
  Send once the line holds words or a file; and Stop while a session
  stands, whatever the line holds, which a second tap ends without
  sending what you typed (it stays in the line, and Enter sends it).
  While a session stands, quiet words beside the button say what is going
  on (`starting…`, `listening`, `yardmaster is working`, `speaking`), a
  line under the head shows what you have said that no request has taken
  yet (a pause does not clear it; a long one shows its last words), and
  the head's right counts the minutes and what they have cost at OpenAI's
  rate, $0.05 a minute. The voice starts each stretch of speech 300 ms after
  it arrives, so that a piece that comes late over a poor connection does not
  cut a word; a connection worse than that still breaks it up now and then.
  If OpenAI sets a session up with audio that is not PCM at 24 kHz, which
  footplate plays, the session is refused in words in the head and closed, so
  that it does not bill, before the microphone or the speaker is opened. A
  session writes two lines of numbers to the [log](yards.md#a-hosted-yard) as it goes: how
  its audio will be played when it stands, and when it ends how the audio
  arrived (the gaps between pieces, the pace against the clock) and how often
  the speaker ran out of speech, which is what to send with a report of a
  voice that breaks up. When the voice sends something to the yard, it goes
  as your own mail in that conversation, as Enter would send it, once you
  have stopped talking, with the requests and replies it has held since its
  previous send, in the order you said them;
  while the yard is away it is refused, once, and nothing is queued or sent
  when the yard returns. The mail the other side answers with is spoken by the voice
  in its own words, and the written mail stays the record. A decision that comes up in the window is
  never answered by voice: the voice says it waits there. A session ends
  when you tap Stop, open another conversation or yard, switch voice off,
  hide, minimize or close the window, or when nobody has spoken and
  nothing waits for the yard for the minutes the section's `ends after`
  line says, five until you choose another. On Linux, under X11 the window
  manager says when the window is minimized. A Wayland compositor says
  nothing of it, but sends no frames to a window it shows nowhere, so there
  the session ends when two seconds pass with none, and that is so while
  other windows cover this one wholly or it stands on a workspace out of
  view as well: the microphone is off wherever nothing shows, and a talk cut
  short is one tap to start again. The microphone is open only
  while a session stands: no session, no microphone. On a Mac, macOS asks
  once, the first time a session opens it. Where the system refuses the
  microphone (on a Mac at that prompt, or later in System Settings, where
  macOS would give silence and no error), the section and the head say so
  in words, and where to change it (on a Mac, System Settings, Privacy &
  Security, Microphone), and no session stands. On Linux, footplate needs
  ALSA's `libasound.so.2` on the machine ([Installing](../README.md#linux)).
- Plugins manages [signed Lines views](line-views.md). Install from file…
  reviews a package before installing or updating it. The switch shows or
  hides the view below Lines. Remove… asks first. On Apple silicon, the view
  opens in a sandbox. If a view cannot start, its pane and installed row
  say why.
- Updates says which footplate is installed and whether a newer one is out,
  which [Updates](#updates) has.

A settings file kept open on a section that is gone (Agents & you,
Connection or Telemetry, which [Config](#config) holds now) opens on This
window.

They are kept in one file footplate writes on every change:
`$XDG_CONFIG_HOME/footplate/settings.json` when
`XDG_CONFIG_HOME` is set, `~/Library/Application Support/footplate/settings.json`
on macOS otherwise, and `~/.config/footplate/settings.json` on Linux
otherwise; on Windows `%APPDATA%\footplate\settings.json`, and nothing
else. A relative `XDG_CONFIG_HOME` is ignored. Without the file, or
with one footplate cannot read, the window is as it was before there were
settings: 14 pixels, auto.

## Updates

Settings, Updates shows the version that is installed and, where yardr.dev
names a newer one, that version, with "Release notes", which opens its page
on GitHub in the browser. footplate downloads and installs nothing: update it
the way you installed it.

While a newer version is out, the gear at the rail's foot and Updates in the
settings' side list carry a small dot in the accent, and the gear's tooltip
names the version (`Settings (cmd+,) · footplate 0.13.0 is available`).

- What it reads: `https://yardr.dev/releases/footplate/latest.json`, and of
  that file the version alone. The request carries nothing about you or your
  yards.
- When: once the window has drawn its first frame, and then a day after the
  last answer while the window is open. A check that gets no answer says
  nothing, leaves the last answer standing and is made again within the hour.
  "Check for updates" asks at once, and says why where it fails.
- What it keeps: the last answer and its time, as `update_seen` in the
  settings file, so that the dot stands at a start with no network.
- To switch it off: "Check on start and every day" in the same section
  (`"update_check": false` in the settings file). Then footplate asks only
  when you press, and shows no dot.

A debug build asks only when you press, and forgets the answer when it
quits.

## About

The About card says which footplate and which yardr you run. It stands over
the window, and esc, its close button or a click outside it shuts it. Two
doors open it: "About footplate" in the application's menu on a Mac, and
the "about footplate" row under "This window" in the
[settings](#settings), which is the door on Linux and on Windows, where
footplate has no application menu.

- footplate: the release this is, as its build names it (`v0.8.0`).
- yardr: what the yardr on this machine says to `yardr --version`, asked
  when the card opens (`v0.14.0 (cbceebd22919)`: the release, and the
  commit it was built from), and under it its path, found as
  [yardr, a dependency](yards.md#yardr-a-dependency) has it. With none, the card says
  "not installed"; a yardr that will not say gives the reason. The card moves
  and installs nothing. On Windows there is none, and the card names footplate
  alone.

The card looks for nothing newer, of either, and offers no update: whether a
newer footplate is out is in [Updates](#updates).

## Feedback

The Feedback button stands at the foot of the rail, above the settings'
gear, and opens a form over the window: a message, an email if you would
like an answer, and what it sends, said plainly under them: "Sends your
message, the footplate version and this system (OS), and your email if you
add it, to yardr's PostHog in the EU. Nothing else is sent." Enter in either
field, or Send, sends it; Tab moves between the fields, and esc, Cancel or a
click outside the form shuts it, and what was typed goes with it. A message
is required, and the email is not.

A message goes as one answer to yardr's PostHog survey "footplate feedback":
a `survey sent` event, one POST to `https://eu.i.posthog.com/i/v0/e/` with
the project's write key (a `phc_` key, public, which only writes) and
nothing of a yard's: no token, no session, no device. Its properties are the
survey's id (`$survey_id`), the message (`$survey_response`, the form of a
one-question survey), the footplate version (`footplate_version`), the
system (`os`: `macos`, `linux` or `windows`) and your email (`email`) where
you gave one. Its sender is an id made for that one message and kept
nowhere, so that nothing ties two messages of one person together. The yard
hears the answers through the posthog pack's feedback destination, which its
setup has. (The shape is PostHog's, read 28 Oct 2026 in its Capture API,
"Survey", and "Implementing custom surveys".)

It goes once, when you press Send, off the window's thread and with the
usual wait for an answer: nothing is queued, retried or kept, in the
settings or on disk. A send PostHog does not take leaves the form as it was,
with what you wrote in it, and says it could not be sent, why, and to try
again; one it takes closes the fields to say thanks, with Close.

The key and the survey's id are two constants in `src/feedback.rs`. While
either is empty the button is not shown, so that no build offers a form that
sends nowhere, and there is no override at build time: a fork or a build of
the source sends to yardr's project too, on purpose, as the place feedback
goes. The phones are not this footplate.

## Closing the window

On macOS, closing the window hides footplate and does not quit it: it goes
on following every yard, keeps what you typed and did not send, counts
what waits on the dock's icon and notifies as the settings say. Its item
in the menu bar, a click on its icon in the dock, `cmd+tab` to it, or
opening `Footplate.app` again shows the window as it was. `cmd+q` and "Quit
footplate", in the application's menu or the item's, quit, and nothing else
does.

This goes with the menu bar item, a setting that is on to begin with.
Switch it off in the settings (`cmd+,`), under "menu bar or tray item", and
the item is gone and closing the window quits.

On Linux under sway, or i3, closing the window keeps footplate as well,
while [the item in the tray](#the-tray-item-on-linux) is on and a tray draws
it: footplate asks sway, over its IPC, to move the window to the
scratchpad, where it is out of sight and not closed. It goes on following
every yard, keeps what you typed and did not send, and notifies as the
settings say. "Show window", a click on the item, a yard's row in its menu
or a notification you activate brings it back from the scratchpad, as
"Show window" does on a Mac, tiled again where it was tiled. Sway's own `scratchpad
show` brings it back too. `ctrl+q` and "Quit footplate" in the item's menu
quit. Whether a tray draws the item is asked of the session's
StatusNotifierWatcher (`IsStatusNotifierHostRegistered`) as the window
closes; with no watcher, no session bus, no answer within half a second or
sway refusing the move, closing quits. KDE's and GNOME's watchers always
say a tray draws it, which footplate takes as said, but neither runs under
sway.

On any other Linux desktop closing the window quits, whatever the setting
says: gpui cannot hide a window there, and a window closed and opened
again would lose what its fields hold of the first. There the setting
switches the item alone.

### The menu bar item

On macOS footplate has an item in the menu bar: its mark, which is always
there, and beside it the number of things that wait for you, while any do.
It is the number on the dock's icon (mail you have not read and the cards to
decide, over every yard footplate follows; the beads parked for your move are
not in it), and changes as that does. A click opens a menu:

```text
mac · 1 mail
plantime · 1 mail, 1 decision
─────────────
Show window
Quit footplate
```

There is a row for each yard of the settings, in their order, with what the
switcher says waits in it, or that it is not reached and why. A yard's row
shows the window on that yard, as the switcher opens it: on the row you
left it on, or the yard's own where that is gone. The menu opens yards, and
never a card or a conversation by name; nothing is answered from it. "Show
window" shows the window on whatever is open, also when closing hid it.

Unlike the notifications the item needs no bundle: it is there from a bare
binary (`cargo run`) too (`src/tray.rs`).

### The tray item on Linux

On Linux footplate has an item in the desktop's tray, with the same menu,
and it follows the same setting ("menu bar or tray item", on to begin
with). It needs a tray that takes StatusNotifier items, over the session's
D-Bus: waybar's `tray` module under sway, KDE's panel, GNOME with the
AppIndicator extension. Where Telegram or Discord show an icon, footplate
does. Without such a tray, or without a session bus, there is no item and
nothing else changes; a bar that starts later, or again, gets the item
then.

A tray draws the icon and no title, so the count is on the icon:

- nothing waits: footplate's mark alone;
- one to nine wait: the mark with the number on it, white on a red badge
  in its lower right corner. The number is the one of the Mac's item:
  mail you have not read and the cards to decide, over every yard;
- ten or more wait: a white plus on the badge, where the number would
  take two digits. A badge that wide would cover the stem of the Y, so
  the plus has the width of one digit;
- a dot in place of the number or the plus where it would not be read, on
  an icon of 16 pixels.

The icon is offered at 16, 22, 24, 32, 48 and 64 pixels, each with its own
sign, and the tray takes the one it draws. The tooltip says it in words
and has the exact count: "12 wait: 9 mail, 3 decisions", or "nothing
waiting". The beads parked for your move stand in its words after the
decisions ("4 wait: 3 mail, 1 decision, 6 to move") and in no number; with
nothing but them, it says "6 to move" and draws no number. The menu's row
for the yard says how many are to move too.

A click on the item shows the window, as "Show window" in its menu does; a
yard's row shows it on that yard. Whether the window then comes to the
front is the compositor's to say: footplate asks, and under Wayland a
compositor may answer by marking the window urgent and leaving the focus
where it is (sway's `focus_on_window_activation` says which). Under sway
or i3, closing the window keeps it in the scratchpad while the item is
drawn, and the item brings it back
([Closing the window](#closing-the-window)); on other desktops closing
quits, and the item is there while the window is.

It is spoken by the `ksni` crate, in Rust alone, over the D-Bus library
gpui's tree already has: nothing of the system's is built against
(`src/tray.rs`).

## Notifications

footplate can have the operating system show a notification for what
arrives while you do not look at it. It is off until you switch it on: in
the settings (`cmd+,`), under "notifications", choose "on", and then what it
tells of: mail to you, decisions (a new ask, or one you put aside that
comes back), the yard's notices. Mail and decisions are chosen to begin
with; the notices tell of every bead that moves, so they wait to be chosen.
Beside each kind you chose is "sound": with it, a notification of that kind
plays the system's own sound. Decisions have it to begin with, since they wait
on you; mail and the notices are silent until you choose it. The choices are
kept with the other settings.

What you get:

- A notification names who it is from and the first line of what they
  wrote. Several things that arrive within three seconds are one
  notification ("3 from yardmaster@mac"), so one is up to three seconds
  late. It sounds once, where any of what it tells of is of a kind with sound:
  a decision is heard also where silent mail came with it.
- With several yards in the settings it names the yard too, first
  ("plantime · yardmaster asks"), of the open yard as of any other: what
  arrives in a yard that is not open is told of by the same kinds. A burst
  from several yards says each yard's part by itself ("3 new in 2 yards",
  "mac: 1 from assembly; plantime: 1 from assembly, 1 decision").
- Nothing while the window is in front and shows the row it belongs to:
  you read it there. In front on another conversation or another yard,
  behind another window, or with the settings, the Work page or anything
  else standing where the row would be, you are told.
- Nothing for what you wrote yourself, and nothing for what was already
  unread or open when the window started. What arrived while the yard was
  away is told of when it is back.
- What is shown is text, whoever wrote it and in whichever yard: nothing of
  it is run or read as markup.

What the system asks:

- **macOS** asks you once, the first time you choose "on": "Footplate
  would like to send you notifications". Allow it. If you do not, or
  switch it off later, the settings say so in a line, and the way back is
  System Settings, Notifications, Footplate. macOS notifies for an
  application and not for a bare program, so this needs `Footplate.app`
  ([Building](building.md#building): `scripts/bundle-mac.sh`); from `cargo run` the
  settings say that instead and nothing is shown. Clicking a notification
  brings the window forward on that conversation, card or the yard row,
  in the yard it told of: where another yard is open, that one is opened.
  One of a yard that is no longer in the settings brings the window
  forward and opens nothing: the row of that name in the open yard is
  another. The sound is macOS's default one; "Play sound for notification" in
  the same place of System Settings has to be on for it. If you allowed an
  earlier footplate, which had no sound, and hear nothing, look there first.
- **Linux** asks nothing. footplate hands the notification to the
  desktop's notification service through `notify-send` (libnotify's), and
  the settings say so when that is not installed. Clicking one opens
  nothing: `notify-send` has no way back into a running program. The sound
  is the one your desktop's sound theme has for a new message
  (`message-new-instant`), and the desktop's notification service plays it.
  With a silent one footplate asks the service to play nothing, also where
  the desktop has a sound of its own for each notification. Some services
  play no sound (mako and dunst among them): there the
  notification shows, and stays silent whatever you choose.
- On another system, Windows among them, nothing is shown and nothing
  sounds, and the settings say so.

**This is not the yard's own telling.** A yard can tell a user on a phone
through a notify source (`yardr user set <user> notify=pushover`, yardr's
`docs/users.md`, "Told outside the yard"). That is sent by the yard's
server, for all that lands in your inbox, your own mail too, whether or not
footplate runs and whether or not you have read it here. footplate's
notifications are this window's alone: they come from the machine it runs
on, only while it runs, and only for what the window does not show. The two
know nothing of each other, so with both on a mail that arrives while the
window is behind another is told twice, once by each. Switch off the one
you do not want: footplate's in its settings, the yard's with
`yardr user set <user> notify=`.

Not in this slice, and in `yardr chat`: a crew member's pane. Nor here:
resizing an image that is over the cap.
