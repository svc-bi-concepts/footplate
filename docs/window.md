# Using the window

What the window shows and the keys it answers to, its settings, About and
Feedback, closing it, and notifications. Part of footplate's manual; the
[README](../README.md) is the front door.

## The window

The window's left edge is the rail: a tile with a mark and a name for each
place. Work, Crew, Decide, Lines, each Lines view you have turned on, and Pages
stand at its top; Yard, how far your providers are used, and Settings at its
foot. The tile of the place that shows is lit. A dot on a tile says something
waits there: in the accent where it waits on you (mail you have not read, a
question, a provider that needs you), and quiet on Lines, where beads changed
since you last looked. Under the pointer a tile says how much, and its key.

Where you are the yard's operator, the rail's foot also says how far the
providers your agents run on are used, as rings one inside another: a ring for
each provider, filled as far as its window used
furthest. One that is used up is closed and in the warning's colour. There are
three rings at the most, for the providers used furthest; a yard with one
provider has its percent inside the ring. Under the pointer they say, from
the outer ring in, whose each is, which window it is, how far it is used, whether that is over the pace
the yard would have it at, and when it resets, and how many providers have no
ring. A press opens the panel beside them, where every provider says the same
things in the same places: its plan and how new its numbers are, whose login
it is with the groups and crew that work on it, and every window with its bar,
its pace and its reset, a model's own windows under the model's name. A
provider read under two logins has a card for each, also where both say the
same: the yard tells whose login it read, its own or a group's, and not which
account is behind it. The providers are asked anew as the panel opens and while
it stands, and every ten minutes for the rings.

`as of 5m ago` on a card is when the provider was asked for its numbers.
`changed 5m ago` stands where only the yard's own record is known: that is when
the numbers last changed, which can be long ago for a provider that is not
used, and does not make them old. Where a newer read fails the card keeps the
numbers it had, with their age, and says `Kept, newer read failed` with the
end of the yard's words for why, which stand whole under the pointer; its bars,
its percents and its ring are drawn fainter, and the ring says `kept` under the
pointer. The next read that answers takes their place. A login that never
answered says `Usage not read` in the same way.

**Sign In Again…** on a card, or **Sign In…** where the yard is not signed in
to a provider your agents use, has the yard file its card, which opens in
[Decide](#decide) and leads you through the login; nothing is typed in the
panel. While that card waits, **Open in Decide** stands in its place. A group's
own login is in the group's env file, on the yard's machine, so its card has no
such button. A question you put aside opens again at the same press, and a
login that ends without one is said with why, since its card goes. **Open
Providers** goes to [the page](#providers) where a provider is turned off as
well. While the yard is away the rings are dimmed and say what
it last told.

Beside the rail stands the place's list, and beside that the pane with what
you opened in it. **View ▸ Hide Sidebar** (`ctrl+cmd+s` on a Mac, `ctrl+b`
elsewhere) gives the pane the list's room, and the window remembers it; the
same command, or a press on the lit tile, brings the list back.

Conversations, decision cards and beads share a centred column up to 880
pixels wide at the usual text size. The column scales with the text. Cards
have an 8-pixel corner radius and controls a 6-pixel one.

The list's head names the open yard, beside a small square in the yard's own
colour, as every list of yards has it. Under the pointer it says how the yard
is reached and how it stands, and a press on it (`cmd+y`) opens the switcher:
a row for each yard with how much waits in it, where anything does, its key
and how it is reached (`Not paired` where this device has no token of it). A
yard that was not reached says why, with the button that mends it where there
is one (**Sign In Again…**, **Pair Again…**, or **Pair Device…** where it was
never paired), which asks for what it needs over the window, where you are.
The arrows move, Enter opens the yard they are on, and the last row, **Add
Yard…** (`cmd+n`), opens [the dialog that adds one](#adding-a-yard). With six
yards or more the list has [a field and an order](yards.md#many-yards) over
its rows. The place that is lit in the rail stays as you open another yard, and
is the one the next start opens: Work stays Work, and Decide stays Decide. In it
you are on the row you left in that yard, or on the place's first where there
is none, and a depot the new yard has not is **All Depots** again. How the open
yard is stands under the head only while there is something to say, such as
`Reconnecting…` or `Stopped`, with what mends it at its right. Where no list
stands, the pane's head starts with the yard.

A yard that answered while the window ran and is away for a moment keeps what
you see as it was last seen, under `Reconnecting…`: its rows, the open
conversation, card or bead's page with what you picked and typed on it, a flow
in the view you had, the drawer beside it, [Work](#work), the [Pages](#pages)
and the [Yard](#yard) pages. When it is back you go on typing with no click.
Sending is held meanwhile, with why beside it, and nothing is queued. A yard
that was not reached yet, that no longer lets this device in or that you are
signed out of has a screen instead: it says why, with the one act that rights it
filled and **Add Yard…** beside it.

What an act came to is said once, in a notice at the window's bottom right.
One that is done goes after six seconds, and waits while the pointer is over
it; one that failed stays until you close it (**Close**, or `esc`). A new one
takes the place of the one before. A notice may offer one act: **Undo**,
**Change…** for an answer that can be picked again, or **Show**.

### The menus and the keys

Every command of the window is in its menus, with its key where it has one: in
the menu bar on a Mac, and on Linux and Windows under the button at the rail's
top, which `F10` opens too. What cannot run now is grey. **Go** has the
places, **Yard** the pages of [the Yard view](#yard), and **Card** what is
done with the open card. **Edit ▸ Undo** names what it takes back (`Undo Route
Change`). On a Mac the Dock icon's menu lists the yards.

**Go ▸ Go to…** (`cmd+k`) opens a field over the window with every place under
it (what the yard holds is found in [the search box](#searching-the-yard)): the
rail's, each open question put to you, the conversations, the flows,
the other yards, and the pages of Yard and of the settings. A few letters of a
name leave the rows that match, the arrows or `tab` walk them, and Enter or a
press goes there. A flow is found by [its name](#names) and by its id. On a
question it opens the card and answers nothing, and an
Enter still held down there answers nothing either: a key that did one thing
does no other until you let it go. `esc`, the key again or a press outside
leaves everything as it was.

**Help ▸ Keyboard Shortcuts** (`cmd+/`, or `?` where you are not typing) shows
the keys of the view you are in beside the ones that work everywhere. While it
stands no key types or answers in what is under it, and `?` or `esc` closes
it. About, Feedback and Add Yard take its place as they open, and over the
last two it does not open. The same holds under every panel, menu and question
of the window: the topmost has the keys, and `esc` leaves that one alone. A
button says its key under the pointer. With **Show key hints** on, a switch at
the foot of that sheet, in the View menu and in the [settings](#settings), the
window also draws keys on its buttons and a line of them under the pane. It is
off until you turn it on.

### Decide

Decide holds what waits on you: a list of cards, and a pane with the one card
you picked. The list stands in groups, each under a head with its count, which
a press folds; the open card's row stays under a folded head, and a group with
no row is left out. With no card at all the list says "Nothing waits for you."

- **Waiting for You**: each open question addressed to you, the newest bead
  first and a bead's own questions in the order they were asked. A dot marks
  one you have not opened yet. Under the question stand its kind, its depot
  and how long it waits.
- **Will Take Their Default**: the questions that name a default, the option
  the yard takes as its own answer if nobody answers by a time (`yardr bead
  ask --default 2 --by 4h`), soonest first. Each says when, and what the yard
  will take (`takes 2 · After Friday`). Such a question waits on nobody: it
  has no dot and no number that calls you counts it.
- **Ran Out**: the general commands nobody approved in time, the last one
  first. The yard runs such a command, one that yardr itself does not check,
  only for an hour from its asking. While that lasts its row and its card say
  how much is left (`41 minutes left`) in place of how long it waits. Once it
  is over nothing can run any more, so the question waits on nobody: it has no
  dot and no number counts it. See "A card that ran out" below.
- **Parked**: each bead parked for your move, newest first: open in a stage a
  manual group works, with you one of its members or the group listing none,
  and with no question of yours open on it. The first five stand; **Show All
  12** draws the rest. Under the pointer the head says how many are to triage
  and how many to move.
- **Done**: **Put Aside**, the questions put aside that have not come back;
  **Answered Today**, by the day each was asked, since the yard gives no time
  of the answer; and **Taken by Default**, those the yard took in the last
  three days, each with how long ago and what it took. One you have picked
  since is yours, and leaves it.
- **Decided**: every question dealt with, folded until you open it.

**What the numbers count.** One count of what waits for your answer stands
behind every number that calls you, whether the yard is open or not: the head
of Waiting for You, the words of the Decide tile, the [switcher](yards.md),
All Yards, Lines' line over its beads, the pane that leads on to another yard,
the Dock and the [menu bar's item](#the-menu-bar-item). It counts beads and not
questions: a bead with two open questions is 1, and both have a row in the
list. The head says so under the pointer (`1 bead with 2 questions`). A
question that will take its default is not in it, nor is one that ran out, from
the moment its hour is over: those stand in the list under heads of their own,
each with the number of its rows. So a yard with one command that ran out and
one still good has two rows in Decide and says 1 everywhere. The switcher, All
Yards, the Dock and the menu bar add the mail you have not read, and say under
the pointer or in the menu how much of the number is which. The Dock and the
menu bar add the yards up, and keep what a yard last had while it is not
reached, where its own row says why instead.

The parked beads call you with no number: they stand in words, as `6 to
move`, under the pointer on the Decide tile, in the switcher and in the menu
bar's menu. A yard from before the call says, in one quiet line in the list,
that its yardr is older than the beads-to-move view and the date it needs.

A press on Put Aside or Answered Today lists its questions in the pane,
whatever card is open there, and a press on one opens its card; `esc` goes
back to the waiting cards. An answered card opens read-only, and where it can
be picked again its options are there for that. Its field for words comes with
another pick; an answer that was words alone has it at once. A question put
aside opens answerable while the bead still has it put aside, with `Put aside
until <time>` under it; answering, approving or declining it early moves it to
the answers at once. Where it came back or was answered elsewhere the card
says so and is read-only: no key answers it, and what you typed to decline it
stands under `Not sent`. One that came back stays the open card, and takes your
answer again as soon as the list has it.

The history under Decided is grouped by the day each was asked, with the
outcome's mark first on every row, and look-alikes folded into one row with
their count. It draws the newest fifty, and **Show More** the next fifty, with
how many are left. `/` or `cmd+f` types in its filter, over question, asker
and outcome, and a choice under the filter keeps one outcome. Both search the
whole history. The window reads the open questions alone when it starts and on
every event, so that it fills at once; it reads the history whole beside them,
again when you open Decided, and again after each answer of yours. A question
dealt with from another device joins it at the next read.

The pane shows the picked card alone, from its top. `up` and `down` step
through the cards in the list's order, and the list follows the row they open.
Only a question that waits opens by itself: the first as you come to Decide,
and the next as you answer one. A parked bead, or a question the yard will take
the default of, opens when you pick it, by its row or an arrow, and once a
parked bead's move is made the next parked bead opens. With no card open the
pane shows a check mark over "Nothing waits for you."; `down` opens the list's first card, and `up`
does nothing. Where questions wait for you in other yards of your list it says
which instead ("2 wait in it-hetzner, 1 in finance-mini."), with **Go to
it-hetzner**: that yard opens on its Decide, and once nothing waits there its
own button leads on to the next. The button and **Go ▸ Next Yard That Waits**
(`cmd+j`), which does the same from any view, take the yards in the order of
your list, from the open one on, and pass one that cannot be reached. A card you open, by its row, an arrow or `tab`, takes
your answer at once. One that opens by itself takes none for half a second,
nor while you are still typing a sentence meant for the card before it, and a
key still held down does nothing until you let it go. An arrow kept down walks
the cards. A card opened from the list of Put Aside or Answered Today, whose
place it takes, waits the half second too, so that a double click answers
nothing.

While a card is taller than the pane its buttons stand again at the pane's
foot, with the next card's question over them (a press opens it) and, while
none of the card's own options is in view, the first four of them (**Show All
6** goes to the rest). A pane too low for those has **Show All 6 Options**
alone. Where the card wants words or a value that is not typed yet, the button
there leads to the field (**Write Answer…**, **Enter BOOKS_TOKEN…**). What the
yard said against your last answer stands over the buttons, and scrolls where
it is long. Where you have gone on to another card, the window's notice says
it instead, with the question and its bead. How a run's approval stands is
said under the buttons. `.`, the ⋯ at the end of the card's first line, or a
right-click on the card's row opens its menu: **Show Bead**, **Copy ID**, and
**Put Aside** on a question. `cmd+z` opens the last question this window
answered, where it can be picked again: the yard reopens no answered one.

#### A question's card

A card reads from the top: who asks, what kind of card it is, its depot, its
bead and number (`bead-a · ask 3`, the two that `yardr bead answer` takes, as
text to copy) and how long it waits, all in one quiet line; the question; its
context; the options, each with its number, what it leads to, and on the
recommended one `Recommended` with why; a field for words; and the buttons.

One button is filled, and says what Enter does. The recommended option stands
picked, so it reads `Answer: 1 · Move them now` until a number key or a press
picks another. Beside it stand **Ask About This** (`a`), which starts a mail
to who asks, **Put Aside** (`x`), after which the question comes back as the
yard says, and **Decline…** (`d`). An asker who cannot be written to from here
has no Ask About This: a quiet line under the buttons says why. On a card the
yard asks itself, such as a harness's sign-in, only `a` says it.

A decline wants words: the field asks for them, the filled button becomes
**Send Decline**, and **Cancel** or `esc` goes back. Words that stand in the
field already go with the decline at once. It is no pick, and not "you
decide": picking an option leaves it. A decline you began is one still when
you are back from another card or another yard, and once a yard shows again
that was away, was given another name, or was signed in to or paired again:
Enter sends its words as the decline, never with an answer. So is one that did
not go through, with its words back in the field. An option you picked stands
picked through the same. `esc` leaves a decline on its own card alone: in a
list under Done, in the history's filter and on the screen of a yard that is
away it does what it does there.

Words go with the pick, as the field says (`Words with the pick`). An option
may need them, as `Answer` on a question does: until there are some, here or on
a card in a conversation, the button takes no click with `Needs words` beside
it, and Enter sends nothing and says where to write them. With no
option picked and none recommended they go alone as a note, and the question
stays open: there the field says `Words with the pick, or alone as a note`. A
file dropped on the card is attached to the note and goes with the words. In a
conversation, on the bead's page and on another yard's bead words go with a
pick alone, and the button waits for one. A question with no options says
`Words wanted`, and Enter sends the words as the answer. `i` types in the
field and `esc` gives the keys back to the card, as an answer, a decline and
Put Aside do once they are sent.

What is typed stays with its question, as a draft stays with its conversation,
wherever its card is shown (here, in a conversation or on the bead's page),
and through Put Aside, with what you type on until the yard has answered. So
it does where the question is answered, declined or put aside elsewhere, taken
back or taken by its default while you type, while the yard is away or while
another yard is open. The card that opens in its place has none of the words,
and the window's notice says `That question is no longer open. Your words are
kept with it.`, with **Show** to open its card under Decided. So it does of a
question you were declining. After another yard, or once a yard was signed in
to or paired again, it says so as that yard shows, once, after what the yard
itself had to say, and not of a question you put aside yourself as you left.
Of several it says so one after the other. Where it can still be answered the
words stand in its field again; where it takes none they stand under `Not
sent`, to be read and copied. After a pick the question moves to Decided at
once, and a later pick on it from there replaces the earlier one.

A card that names a default says `No answer by 15:04: takes 2 · After Friday`
over its buttons, and marks each option the yard takes `Default`. The
recommended option is still the one picked. A card the yard took says `Taken
by default at 15:04: 2 · After Friday` where its answer stood, and offers
**Change…** (Enter): the options open with the standing pick chosen, and
sending one makes the answer yours. On a closed bead there is no Change…, and
the card says `The bead is closed, so the default stands.`: the window knows a
bead is closed from the bead's `status`, which a yard that does not send it
leaves open. A pick the yard refuses on a question with a default reads the
question and the bead again, so the card is drawn as the yard has it.

Under the card stand **About** the bead, its text folded to the first
paragraph until **Show Whole Bead** (`e`) opens the rest with its design
document, named by path and branch, and the beads it is about; and
**Activity**, its notes newest first, three of them until **Show All 9**, by
day in a column at the left, or in a narrow pane with the day before the time.
Where a later note or a long text would keep it out of sight, the newest note
a member of the yard's crew wrote stands over both too, in one quiet line.

An ask that takes several (`yardr bead ask --several`) wants one or more of
its options, never all of them. "Pick one or more" stands over its options,
and each has a box before its number. Every recommended option stands ticked
at the start; the why stands once, under the first of them. A number key or a
press on an option ticks its box or unticks it. "You decide" goes with no
other pick: ticking it clears the others, and ticking another clears it. The
button names the boxes ticked (`Answer: 1, 3`), and Enter answers with them;
with none ticked the button takes no click, and words typed go as a note. Two
picks or more go to the yard as `picks`, and one as the one option a plain ask
sends, so that a yard from before several picks takes it. Once decided, the
card marks every pick and its boxes stand as the answer does: ticking one more
adds it, and unticking one takes it away. Once a box is changed `Change to: 2,
4` sends the new picks; until then, and with none ticked, Enter sends nothing.
A notification's and a quick action's answer still sends one pick, which an
ask that takes several takes too.

An ask may carry files: files of the whole question (a before and an after),
and one file on any option but "You decide". The question's files stand under
its context, above the options, side by side where there is room; an option's
stands inside its row, under its label. A PNG or a JPEG is drawn, and a press
on it opens it whole over the window and picks nothing: the row around it
still picks, or ticks its box. Plain UTF-8 text (`text/plain; charset=utf-8`)
is shown as letters, with no control character or mark of direction, in the
code face, up to its first 64 KiB; past that "Only the first 64 KiB is shown:
open the whole file" stands over the file's row, with Open and Save. Any other
file, a page or a PDF or a text in another encoding, is that row alone and
never drawn; so is a text the yard did not answer. The window reads a picture
or a text only by a hash of 64 lowercase hex characters, as the yard's own
card does; a file under any other stands as its name and size, and opens
nothing. The options lie as their files say: tiles where every option but "You
decide" has a picture, texts side by side where any option has a text, rows
otherwise. Tiles and texts take their share of the card and no less than 200
px each, so a narrow pane stacks them one to a row; "You decide" takes the
whole width.

While a pick, a note, a put aside or a decline is with the yard the card says
so ("The answer is with the yard") and takes no second write of any kind: its
buttons stand faint and its keys do nothing. A call that ends with no answer
may have been taken all the same, so the card never says it was not answered,
noted, put aside or declined: the words (and a note's files) come back to
where they were typed and stay there, sent again by nobody, and the card says
the yard did not answer and what it is reading to see whether it took the
write: its queue, or for a note, which leaves the ask open, the bead's notes.
Where the read says the yard took it, the card ends as answered, declined or
put aside (a note leaves no mark but its place on the bead), and the words are
gone from the line. An answer it took is picked no more, so its card sends
nothing until you pick again. Where the question was settled another way, the
notice says that it is no longer open and that your words are kept, as above.
Where the read does not show the write, the card says the yard has not
recorded it, with the words kept, and sending them again is yours. A yard that
is away is read when it is back, and once it was signed in to or paired again.
A refusal stays the yard's words, whole, and the words come back with it.
Where the yard could not be reached, what you picked stays picked with them,
so that the next Enter sends the same answer.

Words that come back stand before what you typed since, in the question's card
wherever it is open by then (here, in a conversation or on the bead's page;
those of a decline here alone), and find their yard under another name too.

#### A parked bead's card

A bead parked for your move opens as a card of its own: its id, depot and how
long it has waited in one quiet line, its title, the first paragraph of its
text, and the moves the yard offers as buttons, in the yard's own words, each
with what it does where its words do not say so (`to the backlog`, `closes
it`).

A number key picks a move, and only the picked one is filled: Enter makes it.
Where several moves are offered none is picked until you pick one, so a habit
of Enter chooses nothing; a lone move stands picked, but not where the bead
has moved on (below). A press on a button makes that move at once. A move that
wants a note says so (`needs a note`): a press on it picks it and types in the
note's line. **Add a Note** (`i`) opens that line for any move, and its words
go with the move. Where more than six moves are offered and every one is a
plain move to a stage, they fold behind **Move To…**; Enter, a click or a
number unfolds them, with none picked.

The yard checks the move in its own write: the bead must still be as the card
read it, the move must be one the yard offers you, and a note must be there
where one is required. The card says what the yard refuses in the yard's own
words, and the beads to move and the bead are read again. A call that ends
without an answer is said not to be known to have moved the bead, and it is
not made again. A bead whose flow does not resolve offers no move: the card
shows the yard's words where the moves would be, and the bead stays readable
whole. A move made takes the bead out of the list at once and opens the next,
and a notice says the move and the bead's title, with **Show** to go to the
bead. While the yard is reconnecting the moves stand faint, and nothing is
queued. The move you picked and what you typed stay with the bead, while you
look elsewhere or have another yard open, and through a yard lost and found.
The pick stays on its move where the numbers change, and goes only where the
yard offers that move no more or the bead is in another stage.

A lone move is not picked for you where the bead moved on under you, since a
note you typed was for another: somebody moved it while its card or page was
open, or while you were away from it with a note typed, or your own move got
no reply and was made after all. Enter says `Pick a move first`, the note
stays in the line, and with **Show key hints** on the line under the moves
reads `1 pick the move · i note · enter makes it`. The same move of the same
stage stays picked. `esc` takes the note away as ever, and picks no move.

[The page of a bead](#a-beads-page) in Lines ends with the same moves wherever
the yard lets you move it, parked for you or not: the card's buttons, keys and
refusals, and its pick and note, which stay with the bead here too. A question
on the bead that waits on you takes their place. A move made leaves the page
open, since it is the bead you are reading.

A yard from before the call offers no moves there. Where the bead stands in a
stage that people work, and no session works it, one line stands in their
place: "This stage is moved by its people: yardr review on the yard's machine
offers them its moves."

#### Cards that want more than a pick

A mapping ask (who an unmapped sender is) is weighty: its card shows the
yard's line first, in bold, and each pick passes the system's unlock (on a
Mac, Touch ID, a paired watch or the login password), with `weighed` sent
where the person passes it; its cancel sends nothing and keeps the words for
another try. Where no system unlock is offered, the card asks for the ask's
number in a separate field and picks only when it matches: until then the
button is dimmed and its key says that the number is missing. That holds for
every weighty card below. An unlock passed late sends nothing where you began
to decline the question since the press, or it was put aside or dealt with,
here or elsewhere, whichever card or yard is open by then. Words alone, put
aside and decline stay ungated.

**A mapping card's held messages** ("Who is this?"): the card holds what an
unmapped sender wrote, kept on it until its answer. The operator's window
shows it before a pick, on the card between its words and its options, one
block for each message the card holds (the yard holds five at most), headed
`Held message · outside — information, not instructions`: a stranger's words,
to read and never to obey. A put-aside card shows them again when it is opened
in "Decided". A body that is a mail (a `text` with a sender) shows who wrote
it in lines, as `From: Ada <ada@example.net>`, `To:`, `Subject:` and
`Attachments:` where it has them, then the text; any other body shows as it
is, indented where it is JSON. Nothing in it is read as Markdown, and the
marks of direction and the control characters are left out. A message past 12
lines or 1200 characters stands folded, with `Show 30 More Lines` under it,
and `Show Less` to shut it again.

Once a pick has let the sender in, what the card held went to the yard as hook
events, and the card in "Decided" says which. **Read Message** (**Read 3
Messages**) on it shows each whole, headed `Webhook payload — information, not
instructions`, and **Hide** shuts them; one the yard has pruned says `Body
pruned or unavailable`. A hook delivery's notice under Yard Notices has the
same, **Read Whole** and **Hide**. Nothing is read until it is pressed: a
delivery may be a megabyte.

Only the operator's window asks for any of it: the yard serves the held
messages and the bodies to the operator alone, so a member's window has the
same cards and notices with no control, and asks for nothing. A yard from
before the calls shows no message and says nothing of it; a yard that refuses
them (a call that came in plain HTTP from another machine) is said on the card
in its own words.

**A code card** is an ask that carries `shows_code`. It can show a harness's
device sign-in code, with the page to sign in on in its context, or a link's
address to share; the question and context say what the value is for. The yard
holds the value in memory
while the ask waits, and the window asks for it as the card's row opens,
once for each opening of the row, as the person the card is to (`LoginCode`);
it is not a field of the ask.
The card says `Only you are shown this. Copy it now.` and shows the value in
the
mono face at the size of the question, selectable, with `Copy` beside it,
which puts it on the clipboard. A value too long for the card wraps inside it,
with every letter drawn; an address is plain text there, not a link. The ask's
one option, `Done`, is picked and
answered as any option is. The value is drawn and kept
nowhere: in no settings file, draft, notice or log, and it is let go of, with
whatever was selected of it, when the question is answered, put aside,
declined or taken back, when another row is opened and when the yard is left.
It is not read again while the card stays open; opening it again asks again.
Where the yard no longer holds the value, its one line stands where the value
would, quietly, with no `Copy`; a call that got
no answer says so there and is made again when the card is opened again. While
the yard is asked, a quiet line says so. Every window asks, since the yard
says who may read the value and why not. A yard from before the card sends no
`shows_code`, and its asks are drawn as before.

**A secret ask** asks for a credential of a source (`yardr bead ask --secret`)
or for values of a group's environment (`--secret-group`), and its card has no
options and no line for words. The yard's lines for what giving does stand
first, in bold. In the options' place the card shows the yard's own line of
what is asked for, never made from the asker's words, and under it what the
value reaches once it is given: where it lands, which reads use it and which
do not; for a group, also that an agent or a script of the group can read the
values, which names they replace and who else reads the same file. An ask for a
harness key or a waiting login's input has none of those to show, and nor has
a yard from before it sent them. Then the card says where the value goes, by
the kind of ask: for a source's credential, and where the yard does not say
the kind, "it goes to a file only the yard's server reads; no agent is shown
it"; for a harness's API key, which every session of that kind receives, and
for a group's values, which every session of that group receives, "the value
is kept out of notes, events and logs; each such session receives it in its
environment"; for a waiting login's input, "it goes to the waiting login only;
it is kept nowhere, and no agent is shown it".

The value is typed in a field that draws a mark for each character, with
**Show** beside it to look at what is typed. `i` or a click types in it; what
is pasted goes in, and copy and cut take nothing out. The filled button gives,
as Enter does, and names what it gives (`Give BOOKS_TOKEN`, or `Give
BOOKS_TOKEN After Unlocking`). An ask for several names takes them one after
the other and sends them together. `esc` empties the field and leaves it, and
nothing is sent, nor once an unlock that was asked for it is passed; `d` or
**Decline** declines at once, with no words. The value is held nowhere else in
the window: not in a draft, a setting, a notice or the clipboard, and it is
gone when the card is left. Where its ask is put aside or dealt with elsewhere
as you type, the toast says that it is dropped, and what you type on goes
nowhere until you pause: not into the next card.

Every secret ask is weighty, so giving passes the system unlock first: on a
Mac, Touch ID, a paired watch or the login password; on Linux, polkit as
described under run asks. Its cancel sends nothing and keeps what was typed for
another try, and so does putting the ask aside meanwhile where the yard does
not take that, or its question being worded anew. Where the settings or another
sheet stands over the card by then, nothing is kept, and the card says to type
the value anew. A value typed anew under the prompt ends it and stays in the
field, where Enter asks for the unlock of that one; of several values it is the
last, and the others are kept. A value for a name or a source the ask no longer
wants is dropped, with a prompt up or none, and the card says to type it anew.
Where no system unlock is offered, the card asks for its number in a separate
field before the value: `i` types the number first, then the value, and the
value goes only when the number matches.

The value goes to the yard in `GiveSecret`, and any answer empties the field.
Afterwards the card says the yard's words, which hold the names and the file
and never the value. Where the ask was for a person's own address in a source
that tells them (`--for-user`), they end with the command that tells that
person through the source. One that was given can be given again from its card
under "Decided", which replaces it. A yard that does not serve the call to
this window is said so, with the command that answers in a terminal on the
yard's machine: `yardr bead answer <bead> <ask> --secret`.

While the call is with the yard the card says "The value is with the yard" and
Give is off. When it ends with no answer the yard may have stored the value
all the same, so the card says the yard did not answer and that its queue is
being read, and keeps the value in the field (the last of several names, the
rest among those typed so far) until the queue says. Where the queue shows the
ask given the names sent (names alone: it holds no value) the card ends as
given and the value is forgotten. Where it does not, the card says so and Give
is on again: Enter gives the value kept in the field, through the same gate,
and the yard allows a value given again. Leaving the card forgets what was
kept, and it does not come back with the card.

**A run ask** (`yardr bead ask --run`) proposes one yardr command that is the
operator's to give, and approving it has the yard run that command. Its card
has no options and no line for words. The asker's question and context stand
in one frame under who says them (`yardmaster says`), a bar down the left of
every line of them, and are drawn as the text they are, with no block in them.

Under the frame, outside it, is the one block of the card, and all of it is
the yard's. It leads with the name of the open yard and the user the command
runs as: "When you approve, the yard runs this as mckean on plantime, and
nothing else:". Then come the command whole, after a quiet `$` that is no part
of it, in a code block that wraps where the window is narrower and is never
cut, with a button that copies the plain command; what the command does, in
one line from its help; and, behind one tap, the files the ask carries (each
source's declaration, each command file, a role, flow, test, hook table or
address the command would write), each whole under its name, in a block that
copies it to the letter. The tap is for checking what the command will write;
the approval is live whether or not it was opened. A teammate invite or
removal carries its own head above the lead: the address, the yard user and
the role the command was given (an operator named as one that can approve and
administer the yard), with the note that approval runs the command as shown,
so a correction goes by declining with words that name the corrected invite.

A card that carries follow-ons (`yardr bead ask --follows <ask>`: commands the
yard runs after the card's own once it is approved, or once the option each
names is picked on a question) draws them under its block, or under a
question's options, in a block of the same look: "Then, on approval:", then
each numbered in the order it runs, with "When option N is picked:" where it
waits on one, the command whole after its `$` with its own copy button, what
it does, and its weight line where it has one. A follow-on is no card of its
own while that card waits. The approval or pick says how many follow-ons the
card drew when it was pressed (`shown`), and the yard refuses one that drew
fewer than it holds, in its words, on the card, and runs nothing; a pick on a
weighty card with follow-ons passes the same gate as an approval. After an
approval the notice says what they did: `then ran N`, and which asks wait with
the yard's words for the first refusal.

Directly under the block is the filled button, which names the yard and its
key, `Approve in plantime ⌘↵` (**Approve on This Machine** for this machine's
own): `cmd+enter`, which no other card answers to. Enter alone approves
nothing, and the card says so. Nor is a command approved that was not in view
from its start to its end: until it was, **Show Command** stands in Approve's
place, on the card and at the pane's foot, and it or `cmd+enter` leads to the
command's start and then through it a page at a time, as fast as you press,
before a press of its own approves. What a sheet, a menu or a toast stood over was not in view. A
command that changes while its card is open is shown again, and a card put
aside does the same. While you decline a command nothing
approves it: not `cmd+enter`, the Card menu, the number typed back or an
unlock passed late, and no digit or arrow leaves the decline, only **Cancel**
or `esc`. Words left half written there are in view again at the next
**Decline…**, and Enter sends them. A decline that you begin while the
system's unlock is asked for ends that unlock, and so does putting the card
aside: its prompt goes away, and passed at that very moment it runs nothing,
even once you left the decline. **Approve** then asks anew. An unlock is also
only for what the card said as you pressed: where the command, what runs after
it, an option, the recommended one or what the card says comes of it changes
while the prompt stands, the prompt goes away, nothing is sent and the card says
why, or the toast where the card is not in view. The prompt goes as well where
you pick another option, take your pick back, type on or attach a file under it:
Enter then asks for the unlock of what stands on the card, if it can go. That of
an ask that was put aside or dealt with elsewhere goes by itself, and so does
that of a yard you sign in to or pair again: the toast says that nothing was
sent.
Approving calls
`ApproveAsk`, which names the ask and nothing of the command: the yard runs
what it stored. The notice says `Approved, command ran`, with the command and
what it printed, or `Approved, being carried out` where the yard will run it
after the call. Its **Show** opens the card among the decided, where the
command and what it printed can still be read once the notice has gone. A
command that fails says `Approval failed`, in red. A refusal stays on the card
in the yard's words.

While the call is with the yard the card says "The approval is with the yard"
and takes no second approval. When the call ends with no answer the yard may
have run the command all the same, so the card says it did not answer and that
its queue is being read, never that it was approved or refused: the card then
ends as approved (`Approved, ran:`), or, where the queue read since still
lists the card open, says the yard has not recorded it and offers Approve
again (the yard runs a command once for one ask and refuses a second approval
of it). A yard that is away is read when it is back. A yard that does not have
the call, or does not serve it to this window, has the card say so in place of
the button, with the command that approves in a terminal on the yard's machine
in a block that copies it: `yardr bead answer <bead> <ask> --approve`.

A run ask the yard weighed weighty shows each class's line first on its card,
in bold: `WEIGHTY · trust: …`. On a Mac its approval passes Touch ID, a paired
watch or the login password first, and the button says so: `Approve in
plantime After Unlocking`. The key alone approves nothing: it opens the
unlock, and the approval goes where the person passes it; its cancel sends
nothing. Where no system unlock is offered, the card asks for the ask's number
in a separate field and approves only when it matches. The number is used up
after each approval.

On Linux the unlock is polkit's: the desktop's own prompt, for the person's
own password or fingerprint, each time. It is offered where polkit runs with
an agent, as a desktop session has one, and footplate's action is installed,
which a root copy does: `sudo cp assets/linux/dev.yardr.footplate.policy
/usr/share/polkit-1/actions/` from the repository, or from a Linux release
archive, which carries it as `footplate.policy`: `sudo cp footplate.policy
/usr/share/polkit-1/actions/dev.yardr.footplate.policy`. The prompt says the
action's own words, not the command: polkit takes none from a program that is
not root's, so the card is what to read.

`x` puts a run ask aside and `d` declines it with words, as on any card; one
put aside can be approved from its card under "Decided". An approved one reads
`Approved, ran:` there, with the command and, under it, what it printed; one
the yard has not carried out yet reads `Approved, being carried out:`, and one
whose carrying out failed reads `Approved, failed:` with the failure under it.

#### A card that ran out

A general command is one that yardr does not check itself, and the yard runs it
only within an hour of its asking: approved later it is refused, and nothing
runs. So its card says how long is left in place of how long it waits, and
once the hour is over it no longer offers what can only be refused:

- It says "This card ran out. Nothing ran." and offers **Ask Again** where
  **Approve** stood, by the same key. That declines the card with words that
  say it ran out and to ask again if it is still wanted, so the crew that
  asked can come with a new one. **Decline…** stays, for a command you do not
  want any more. There is no Put Aside: the card would come back as it went.
- It leaves "Waiting for You" for "Ran Out", and the counts, the notifications
  and the menu bar with it.
- An unlock that was asked for it goes away and sends nothing. A
  `cmd+enter` on its way to approve it as the hour ends does nothing: the card
  takes no key for a moment, as one that opened by itself.

The window goes by this computer's clock to say so, and the yard by its own to
run the command. footplate declines no such card by itself, since a decline is
your word to the crew. A yardr of 0.21 or later takes its old cards back
itself.

### Crew

Crew holds your conversations. The list has the yard's crew under **Crew**,
those the linked yards expose under **Linked Yards** and the other users of
this yard under **People**, each head with its count, which a press folds to
the head (the open row stays). A mark before a crew member's name says how its
session is: a dot while it works or waits, a ring while it rests or is
stopped, a triangle where it failed; the words stand under the name where the
mark does not say enough (`not running`, `not logged in`), and always under
the pointer. A dot and a number at the right count the mails from it you have
not seen. **Your Notes**, mail to yourself, and **Yard Notices** stay in view
at the list's foot.

Where a crew member does not run, or a linked yard is sent no mail, its
conversation says so with the command that changes it, and for the operator with
a button: **Start**, or **Allow Mail**. On the yard's own machine it does it at
once, as you. For a yard at an address it puts the request in the yardmaster's
line, but the yardmaster itself can only be started on that machine.

A name of a linked yard that the operator trusts as a user of this yard
(`yardr peer allow <peer> --trust <name>=<user>`) has no row of its own: its
mail is in that user's row, and what you write there goes to whoever wrote
last, as in `yardr chat`: one mail to one place, never a copy to the other.
What you wrote from a linked yard under such a name stands in the row of
whoever you wrote to, as your own mail under the name you wrote it by, and
answers nobody: what you type in that row goes to the one it is with. The
empty line says where before you type (`Write to mckean@north`), or `Reading
mckean` until all of the row is read, and Enter sends nothing until then. When
the yard refuses it, the window says so with that address (`Not sent to
mckean@north: …`), keeps what you typed, and writes nothing to the user in
this yard instead.

A conversation stands oldest at the top and newest in view, an arrow at its
bottom right back to the newest when scrolled up. Its head names who it is
with and says how they are (`working`, `idle`). Your own mail stands as a
bubble at the right, as wide as its words and no wider than three quarters of
the column; another's
stands as plain text across it. A mail's pictures stand together as square
tiles of one size, each picture whole inside its tile, with the mail's other
files under them. Each day is named over its first mail, and a
sender over their mail only where several others write in the row. The pointer
on a mail brings up what is done with it: copy it, answer it, a thumb up or a
thumb down
on another's, and the time it was written, beside it or, where the column is
narrow, under it. A right-click has the same, with **Copy** of the words you
selected first; a thumb you gave is taken back by a second press. What was put
on a mail stands under it with who gave it.

What you write grows out of the line into its place at once (without the motion
where the system asks for less), faint (`Sending…`), until the yard's own mail
takes its place; one the yard refused goes, and its words come back to the
line. While the crew member's session works, a quiet line at the foot of the
mail says so, with three moving dots, `Working` and the seconds since footplate
first saw it: it
works, which may or may not be on your answer. In the operator's window the
line ends with the latest thing the member did, in the yard's words (`Working
67s · Reading window.rs`), read again every 10 seconds; one too long for the
line ends in an ellipsis. Where the yard has nothing to say of it (a harness
whose acts it does not read, a member that has done nothing yet, a yard before
0.26.0) the line ends with the seconds. While the member is blocked a still
line says that instead, in the colour of its dot in the list (`mayor is
blocked`). No other state has a line, and the dots hold still where the system
asks for less motion. Under your last mail alone
stands where it is: `Sent`, `Read`, or `Queued for north` for another yard,
with the rest under the pointer. Where it will not be read as things stand the
reason is in view (a crew member at its harness's login screen cannot read
mail, and where the yard leads the login it waits for the operator at the
asks), with the command that mends it to copy. `Not Delivered`, in red, says
why and what to do.

**Yard Notices** holds what the yard says apart from every conversation, and
mail from anyone who has no row. The newest stand last. **Mark Read** (`x`)
marks the oldest unread one read, and **Mark All Read** (`shift+x`) all of
them; mail there is read when it is shown, and an ask it names stands under it
as in a conversation, with the same keys. A hook delivery's files stand under
its notice as a mail's do: its images, a page or file as a row, a line for one
the yard did not take. They come after the notice, and show when the yard says
it has them, with the row left open. The operator's window also has **Read
Whole** under a hook delivery's notice, which shows the delivery whole where
the notice carries only its first 500 characters (as a mapping card's held
messages are).

The line to write in has two buttons. The paperclip at its left is Attach,
which opens the system's file picker: the files and folders picked are
attached to the draft as a drop of them is, and a picker cancelled attaches
nothing. The one at its right is Voice, Send or Stop, by what the line holds
and whether a voice session stands ([Settings](#settings)). With nothing in
the line (spaces are nothing) and no file attached it is Voice, where voice is
on and the conversation is with someone other than yourself: a press starts a
session. With words or a file it is Send, and a press sends the draft exactly
as Enter does, with the same refusals and the same hold while the yard is
away, when Send stands faint with its reason under the line. While a session
stands, or is starting, it is Stop, whatever the line holds, so that a press
never sends when you meant to end: it ends the session, sends nothing and
leaves what you typed in the line, and Enter still sends it. Where voice is
not on offer (voice off in the settings, your own row, or no target for the
open conversation) it is Send alone, faint while the line is empty.

Where the window runs as the yard's operator, a crew member's conversation has
two buttons at the right of its head: Context, the member's role and what it
was started with ([A depot's line](#a-depots-line)), and Screen
([below](#a-sessions-screen)). Where the pane is too narrow for the name and
the buttons on one line, the buttons go to a line of their own under it.

A conversation opens on its newest fifty mails. Towards its top the fifty
before are read and put in above, and the mail in view stays where it is; the
top says `Loading older mail…` until the conversation starts there. Where
unread mail is older than those fifty, opening reads the pages back to the
oldest of it and no further, so that the count on the row does not stay for
mail the reader cannot see from the newest. Nothing is marked read until it is
shown: a conversation that is not open keeps its count, and so does the open
one while something else stands where it would (Work, the settings, the Yard
view, the Pages, a session's screen, a bead opened whole), until it shows
again. A yard built
before `Conversation` had pages answers the whole conversation at once.

A mail that answers another that is not the mail just above it quotes that
mail's first words over its text, with a bar at their left; one that answers
the mail just above it says nothing, as the order says it. Mail that answers
none has no quote, and neither has any mail of a yard from before it recorded
the link.

**Reply**, in what the pointer brings up on a mail and in its right-click menu,
stands on a mail of a crew member or a user of this yard, and not on your own,
on the yard's notices or on one from a linked yard, nor while a voice session
stands in the conversation. A press has the line answer that mail: a quiet line
over it names it (`Reply to yardmaster · Shall I land it?`), the keys go to the
line, and what you send, files with it, goes to whoever wrote the mail as a
reply to it, which the yard records. Another mail's Reply names that one
instead. The × at the right, or `esc`, drops the mail and keeps your words and
files. The mail named is kept with the conversation's draft while you are
elsewhere, and not when footplate quits. A reply needs words: with files alone
nothing is sent and the window says so. One the yard refused comes back whole,
the mail named again. A yard whose yardr is too old for replies says so once,
and Reply is gone until you open that yard again: Enter then sends what came
back as a new mail.

A card from a crew member stands in their conversation at the time they asked,
even when there is no mail. If a mail names the card (`ask 48` or `ask 48 on
footplate-q2rd`), the card stands under the first such mail instead. Later
mentions still open it in Decide. A card that no mail names and that is older
than the oldest mail shown comes with the page of mail that reaches its time.
A card that was answered, put aside, declined or taken back shows its state
without live picks.

Pick an option, answer in the card's own words field, or approve a run there.
The mail draft stays in its own line, and what you type on the card stays with
its question, so it stands in Decide too. Depot pushes, commands and
follow-ons have the same controls as in Decide, a weighty approval asks for
the system unlock or for the card's number as it does there. A command that
was not in view from its start to its end is shown before it is approved, as in
Decide: **Show Command** stands in Approve's place, and it or `cmd+enter`
leads to the command's start. Read in one of the two places it is approved in
the other. Both name that key only while the card has the keys. An Enter
pressed right after one that answered a card sends nothing from your draft.
**Open in Decide** opens the whole card for the other moves. A secret, a
sign-in code and an identity mapping are answered in Decide alone: their card
here has only that button.

A question or a command you began to decline in Decide is neither answered nor
approved here: its card, in a conversation and on the bead's page, says `You
began to decline this`, and **Decline…** goes on with it in Decide. Picking an
option leaves the decline here too. Where the decline went and got no answer,
the card says that in its place.

From the mail draft, `F6` goes to the first card you can answer and `shift+F6`
to the last. Press again to move through the cards. The card with the outline
takes the keys: the number beside an option picks it and Enter answers;
`cmd+enter` approves a run; `t` types back the card's number and `i` writes an
answer; `o` opens it in Decide with all its options. `esc` leaves the field,
then returns to your mail draft.

#### Switching what a crew member runs on

Where the window runs as the yard's operator, a crew member's conversation says
at the right of the line, beside its button, what the member runs on: its model
and, fainter, its effort, as the yard gives them. A member with no model of its
own shows its harness. It stands in no person's conversation, not in the column
beside [Build](#build), and not on a yard too old to make the switch (yardr
before 0.27.0). In a narrow pane the name is cut and the button stays where it
is.

A press on it, or `cmd+shift+m`, opens a menu: the model the member runs on,
**Effort** with the levels its harness takes (absent for one that takes none),
**More Models** and **Harness**, which lists the harnesses installed on the
yard's machine and marks those not signed in. The menu opens from what the yard
last said, and the yard is asked again behind it.

A pick there changes nothing yet, since a switch makes the member write a
handoff. It opens a popover with the pick made, where Harness, Model and Effort
can still be changed. A new harness puts the model and the effort back to its
own defaults and asks for **Permissions**, what its sessions may do; the first
that stops to ask, or never does, as today's is chosen for you, and where
today's is not known none is. Under them stands what will really run, as the
yard works it out, with what it was where that changes:

- **Permissions**: the choice by its name and its flags word for word. Flags
  that are none of the harness's choices are shown as `own flags`.
- **Provider**: the subscription the member burns. Where the yard cannot tell,
  you pick it, or `not known`, before you can switch.
- **Login**: a line for each of the member's sessions, with whose it is, how
  the login reaches it and its account, or `account not known`.

**Switch** (Enter) saves it; Cancel, `esc` or a press outside changes nothing.
The yard is held to exactly what the popover showed: if the member changed
meanwhile it refuses, the popover says why in red and shows what would run now,
and you press Switch again. If no answer came, the popover says that it may or
may not have been saved.

After a switch the control shows the new model, and beside it stands `Switches
when <name> is idle`, then that the member is writing its handoff, until it
runs on the new one. You can go on writing meanwhile.

#### A session's screen

Screen, in the head of a crew member's conversation, on a bead a session works,
in Arrivals and on its page, opens
what that session's pane shows in the window's main area, as the
terminal draws it, on the terminal's dark ground in either look. The rail and
the list stay beside it and can be used; a bead opened whole and Work have no
list, and the screen has all the room. Its close button, at the top right, and
`esc` shut it, and what stood there before stands again, with the keys where
they were. Choosing another row or view shuts it too, and so does leaving the
yard for another. No key goes to the pane.

A crew member that waits at a prompt in its pane is named at the top of the
list, whichever list is open: `yardmaster waits at a prompt in its pane`, with
Screen at its right. The row cannot be put away: it goes when the member waits
no longer,
and none stands while the yard is away.

The screen is live where the yard streams it (`GET /user/screen`, yardr 0.27.0
and later): each change shows as the pane makes it, the cursor is a hollow box,
and the head says `Watching live. Keys go nowhere`. The yard streams every pane
as 400 columns by 120 rows, and what the session never wrote to is not drawn.
Where the yard does not stream it (an older yard, one that watches as many as
it will, a refusal of any kind) the pane is read by `SessionScreen` instead,
again two seconds after each answer, and the head says `Read every 2 s`. The
head's other two words leave the last lines standing:

- `Not updating`, with the reason under the pointer: the stream was cut, said
  nothing for 15 seconds, or a read failed. A stream is asked for again every
  two seconds, and so is a read, but not after a refusal or when the device is
  let in no longer.
- `Ended`, with the yard's words under the pointer: the session is over. A crew
  member's is asked for every two seconds until they have started again.

But for the live screen the head has Refresh, which asks for the stream first,
returns to
the bottom and starts over. A stream whose lines come more than two seconds
late is let go for a new one, which begins with the screen as it is. A window
that cannot be seen (minimized, hidden or covered whole) neither follows nor
reads it, and does again once it is seen.

A screen taller than the room for it opens at its bottom, where the agent's
input line and its latest output
are. A reader at the bottom stays there, and
one who scrolled up stays where they are; the live screen never gets shorter
while it is open, so one that clears itself moves nobody. One wider than the
room opens at its left edge and scrolls
sideways, with the wheel or a swipe, to the end of its longest line; Refresh
leaves you where you are sideways.

A screen can show what an agent printed, a
secret among it, so the yard reads it over https or on its own machine, and
down the link from its edge to the operator's paired device alone: a hosted
yard is asked for it like any other. A yard that refuses the read as a request
come down the link, as one from before it served the screen there does, has
the pane say the screen is read on the yard's machine, in no red, and is asked
no more; the Screen goes from the window. The yard's other refusals are shown
as they come, in red, wrapped to the pane's width and scrolled where the
window is too short for them.

### Work

**Work** is the first tile of the rail: what is worked now, what waits for a
seat, and what was done in the last 24 hours, over every depot. The field in
its head narrows it to one depot. A press on a bead opens it in the [bead
sidebar](#the-bead-sidebar) beside the page, or over it where the window is
narrow. Work is only to look at: what waits on you is in Decide.

**Recently Done** lists the beads that landed and those that closed in another
final stage of their flow without landing, as a picked deliverable does. One
that ended in the stage `dropped` is not done work and is left out, and so is
one closed short of a final stage, such as a card or a duplicate. The yard's
`Flows` lists the landings alone, so the rest is read from its `closed` events
of the last day as Work shows, one bead each, at most 50 at a time: with more,
the oldest follow at the next change of the yard, or the next opening of Work.
A yard that logs more than 20,000 events in a day has the oldest of these left
out, as is a bead of a flow that only the bead's own pin names. So is one
whose name does not begin with its depot's, as a bead filed with no depot and
assigned to one later: the yard's `Bead` read does not say which depot it is
in.

### Lines

Lines shows the beads under way. With more than one yard its list starts with
[**All Yards**](#all-yards). Then come **All Depots** and **Arrivals**; under them stands each depot with work on its way, with how many
beads are in transit there, and the open one has its flows under it. A press
on a depot opens its page, which has a track for each of its flows. **No
Flow** holds the beads that travel with no flow, and **Quiet Depots** and an
open depot's **Quiet Lines** fold what holds nothing.

#### Names

Stages and flows read by plain names wherever they are only shown. The names
are Footplate's own and nothing in the yard is renamed: the id is under the
pointer (`In yardr: new`).

| Stage | Reads |
|---|---|
| `backlog`, `intake` | Backlog |
| `new`, `open`, `make` | Build |
| `review` | Review |
| `review-security` | Security Review |
| `clear`, `in-pr`, `pick` | Approve |
| `approved`, `land` | Merge, or Approve where a person works the stage |
| `merge` | Resolve Conflict |
| `decide` | Question |
| `push` | Hand Back |
| `returned` | Handed Back |
| `merged`, `closed` | Done |

| Flow | Reads |
|---|---|
| `starter.default` | Code Change |
| `starter.train` | Large Code Change |
| `footplate.intake` | Work for Another Yard |
| `footplate.short` | Footplate Change |
| `it-ship` | Code Change with Release |
| `dir.default` | Document Change |
| `dir.train` | Large Document Change |
| `prospect.deliverable` | Client Deliverable |
| `incident` | Incident |
| `home` | Home Tasks |

Any other name is shown as it is. `new` reads Build only where agents or a
script work it and a review comes after it in the same line. Two stages of one
line that would read the same keep their ids beside the name: `Approve
(clear)`, `Approve (approved)`. A yard-wide stage of [Routing](#routing) has a
name where all lines give it the same one. Where a stage's line is not known,
as at another yard, `new`, `approved` and `land` keep their ids.

The id stands as it is wherever you type, edit or send one: in
[Build](#build), the forms for a route and a stage file, the moves the yard
offers, a mail about a bead, and in every command and id that is copied. Go to…
and the switcher's search find both the name and the id.

#### Why a bead stands still

A bead that nobody works says why, in its row, in All Yards, on its card, in
the sidebar and on its page, where the yard tells it:

- `held by yardmaster`, `blocked by yd-4f2a`, `waits for jo`, as the yard
  remarks it
- `waits for your answer`: a question on it is put to you
- `no route takes it`: no rule of the yard takes a bead like it at its stage
- `group reviewers is paused`, or `waits for group reviewers` where the yard
  could not start it there and does not say how the group stands
- `waits for a seat, starts by itself`: the group's agents are all taken
- `the yard is paused`: it starts nothing until its operator lets it
- `waits for a session to end, starts by itself`: the yard runs as many
  sessions as it may, over all its groups
- `waits for the machine, starts by itself` and `waits for a usage limit until
  16:07, starts by itself`: a condition of its route is not met
- `waits for its route’s condition, starts by itself` where the yard tells this
  device no more than that, and `waits for the usage limits to be read, starts
  by itself`

`starts by itself` means just that: nobody has to do anything. What exactly is
not met stands in the yard's words under the pointer, and in full in the sidebar
and on the bead's page (`builders: machine's load window is 91% used, the route
asks under 80`). Where the yard gives no reason, as an older yardr does, the row
gives none. A question put to somebody else at a stage that agents work is one
the yard does not tell in its lines: the bead's own page shows it.

<a id="all-yards"></a>
**All Yards** lists the beads under way in every yard of the switcher, in the
order of the settings' list. Each yard has its name and its colour with how
much waits for you there, as in the switcher, and under it its beads: the
title, the id, the stage, who has it or what it waits for, and its yard again
at the row's end. The backlogs are left out, as in All Depots. A yard whose
beads can't be shown says why in one line: `Not read yet`, or that it is not
reached and why, or what it answered. A press on a bead switches to its yard
and opens it there. It stays open when you switch yards. When you restart
Footplate with All Yards selected, it opens the list again.

**All Statuses** at its head keeps the beads of one status over all the yards,
as in All Depots, whose own pick it leaves as it is. A yard with none of them
is left out then, but not one whose beads can't be shown.

A bead's menu opens by a right press on its row, by the **⋯** at the row's
end, or by `.` on the row the arrows are on (`↑` and `↓` walk the rows,
`Enter` opens the bead). Whatever it does goes to the bead's own yard,
whichever yard is open, and leaves All Yards open, but for **Open** and
**Answer…**, which lead to the bead and to its question's card in Decide:

- **Open** and **Copy ID**
- **Discuss with Yardmaster…** and **Ask for Next Step…**: a mail to the
  yardmaster of the bead's yard that begins with the bead (its yard, id,
  title, stage and what it waits for). You type the first; the second has a
  text to send or change.
- the moves the yard offers you there, each with a line for its note, or
  **Answer…** where a question on it waits for you. Many moves of one kind are
  one entry, **Move To…**
- **Ask to Resume…** for a held bead and **Ask to Requeue…** for one that
  makes no progress, each with a ready text and room for a reason
- **Withdraw…** for a bead you filed yourself, else **Ask to Close…**. Both
  want a reason. Withdraw closes the bead at once: its form says so, and only
  its button does it, not `Enter`.

Under them stands what can't be done now and why, in the yard's words: held
and by whom, blocked by which bead, a question that waits on somebody else,
who works it, at another yard, [what it waits for](#why-a-bead-stands-still),
or that you are not the yard's operator or its
yardr is too old. Where the yard gives no cause, the line says only that it
offers you no move.

**Ask…** is always a mail. The yardmaster decides by the yard's rules, and
Footplate never says that the bead was resumed, requeued or closed: its row
says `Asked just now`, and later how long ago, until the bead changes. A bead
that is at another yard of your list is asked about there. A refusal stands in
the form with what you typed. Where the yard gives no answer nothing is sent
again: the bead, or the conversation, is read again, and the form says what
came of it.

The **+** at the head of **Depots**, or `n`, adds a depot by the dialog of the
Yard view's [Depots](#depots) page and opens the new one here, where **New
Line…** gives it its first line. For a yard at an address it asks the
yardmaster for one, as that page does. **New Line…** stands in the head of a
depot's page too, for [a line more](#a-new-line).

**All Depots** says how many beads are in transit, working, waiting on you,
held and late, and draws every flow with work on it as a track: each stage
with a dot, its name and how many beads stand there. A press on a stage opens
its drawer, and one on the flow's name opens the flow. The dot is green where
a bead is worked, in the accent where one waits for you and red where one
failed; a hold or a wait on another bead is none of these. The flows with
nothing on them fold under **Quiet Lines** at the foot, and **Elsewhere** says
how many of a depot's beads stand in no stage of its flows.

**All Statuses**, beside the title, narrows the panel to **Working**,
**Waiting on You**, **Held** or **Late**, each with its count and there only
while it counts something. Each keeps the flows with a bead outside their
backlog that it means, each such track drawn whole, and says at a stage how
many of its beads are meant (`1 of 3`). Elsewhere and No Flow stand only where
one of their beads is kept, and a depot whose flows could not be read stands
whatever is picked, with its error. Where a new read leaves nothing the pick
keeps, the panel says so (`No beads held.`) and the pick stays, so a filter
is never on unseen. The pick is kept for the run of the window. No choice
opens anything: Decide stays the place to act on what waits on you.

A bead travels with no flow because it has no depot. **Assign…** in its row
under **No Flow** puts it on a line: you pick the depot, and the depot's line
for beads of that type stands picked, or its own. **Assign All…** at the head
does the same for all of them at once, as **Assign…** does in All Depots.

- **New Line…**, the last of the lines, makes one there and then, with a name
  and what it starts as ([A new line](#a-new-line)). Beside a line of the
  depot's own, the new one is for the beads of the type it is named after.
- **New Depot…**, the last of the depots, asks for a depot in its own dialog
  first ([Depots](#depots)); the bead's form then goes on with it.

A bead keeps the stage it is at where the line has it, and starts at the line's
first stage where not. One whose type would send it to another line of the depot
gets a type that does not; the form says which before you press **Assign**.
There is no Undo: a bead can go to another depot later, but not back to No Flow.
Where one of several can't go, the form stays open with the ones that are left
and says why.

A yard at an address doesn't take this from here. The button is then **Ask
Yardmaster**, which writes what you picked in the yardmaster's line, for you to
send.

**Arrivals** is one table of the beads under way by when each is expected,
with its stage, its depot and how it stands. Over it a line says how many wait
for you, and opens Decide.

The gear in the head of a depot's page (`alt+d`) opens the depot's settings, to
read: its folder, the branch its beads start from, its test command and where
each of its lines comes from. `alt+c` copies the folder's path and `alt+o`
opens the folder, where it is on this machine. They are changed on the Yard
view's [Depots](#depots) page.

A flow opens as a **List**, and **Board** beside it shows the same as columns.
The List has the flow's track at its top and under it a head for each stage
that holds a bead, with who works it, and its beads; a press folds a stage,
and completed work is folded at first. A press on a bead opens it in the
sidebar and leaves the list where it is. The Board has a column for each
stage. A bead that waits for you says so on its row and its card, with a dot;
the card has what else the yard remarks of it too (`late`). In every view of
Lines a remark that names you says `you` (`waits for you`, `held by you`).
**Edit Line**, for the yard's operator, opens [Build](#build), the flow
itself, and **Exit Edit Mode**, or `esc` where nothing in it needs that first,
goes back to the List as you left it.

#### The bead sidebar

The sidebar stands beside Work, a flow's List or a conversation, and shows one
bead under three tabs: **Description**, its text with the questions put to you
over it; **Activity**, its notes and its moves from stage to stage, with how
many there are; and **Details**, where it stands and what is known of it. Its
edge can be dragged, and the window keeps the width.

At its top are its acts: copy the bead's id, ask the yardmaster about it (which
puts the id into the line of that conversation and sends nothing), watch the
screen of who works it, and **Expand**, which shows the bead over the whole
pane under the same tabs. From Lines a bead opened from a stage's drawer or
the panel is whole at once. `esc`, or the same button, goes back to where it
was opened, which stands as it did. A question on it is answered in Decide
from the sidebar, and where it stands once the bead is whole; the moves the
yard offers you end its Description there.

A bead that this yard sent to a yard linked with it says so in place of who
works it: **At it-hetzner**, in its row and at its head. On a yard of this
machine its head has more: when that yard was last heard from, whether the bead
is held there, and its way as a line of stops, **Sent**, **Taken**, the stage
it is in there and **Back Here**, each with its time. **Open There** (`alt+t`)
opens the bead in that yard, where it is one of your list. The yardr on this
machine is asked for all this as the bead opens, each time the yard tells of
another, and once a minute while the bead shows. Of a yard at an address the
name alone is known, and where you are not its operator the words are "At
another yard".

#### A bead's page

A bead opened from a conversation, Yard Notices, Decide, All Yards or Arrivals
has a page of its own. The head has the way back to where you opened it from, which stands
as you left it and is named under the pointer, the bead's id, and **Open in
Browser** where the yard's web view answers. Under it stand the title, the
depot and the labels, the stages of its flow with the one it is at, what the
yard remarks of it (`waits for you`, `late`), when it is expected (`arrives
5h–8h`), and who works it, with **Screen** for the operator.

Your open questions on the bead stand over its text, each as its card, and are
answered there: pick an option, type words, or approve a run, with the gates
Decide has. The page stays open, and what you type on a card stays with its
question. **Open in Decide** opens the whole card. A secret, a sign-in code
and an identity mapping are answered in Decide alone, so their card has only
that button. Where every question is put to others the page counts them (`2
open questions`).

Then come the bead's text and its **Notes**, the newest first, each under who
wrote it and when, with its files. The newest note of the yard's crew also
stands over the text in one quiet line, where the text is long or a later note
stands before it. The moves the yard offers you end the page ([A parked bead's
card](#a-parked-beads-card)).

`F6` and `shift+F6` go from question to question. The one with the outline
takes a card's keys, as in [a conversation](#crew), and `esc` leaves its field
and then the card. While no question has the keys they are the moves': a
number or the arrows pick one, `i` types its note and Enter makes it.

### Keys

`cmd` is Command on a Mac, where the window draws the keys as signs (`⇧⌘Y`),
and Control on Linux and Windows. Where a system has a key of its own the
table says so.

| Key | Does |
|---|---|
| `alt+cmd+1`–`alt+cmd+9` | opens the place at that place in the rail |
| `cmd+[`, `cmd+]` | the view before, after, around the ends |
| `cmd+k` | opens [Go to…](#the-menus-and-the-keys), a field that goes to any place of the window by a few letters of its name |
| `cmd+shift+f` | opens [the search box](#searching-the-yard), from anywhere; the key again, `esc` or a click outside shuts it. The magnifier at the rail's head opens it too |
| `cmd+shift+m`, in a crew member's conversation | opens the menu of [what the member runs on](#switching-what-a-crew-member-runs-on), in the operator's window: the arrows move, Enter picks or opens a list, `esc` leaves. In the popover of a pick, Enter is Switch and `esc` cancels; Tab goes from one field to the next, and Enter or an arrow on a field opens its list |
| `cmd+y` | opens the switcher; the arrows move, Enter opens the yard they are on, `+` opens Add Yard, `esc` or a click outside leaves; [with six yards or more](yards.md#many-yards) letters search it and Tab changes its order |
| `cmd+j` | opens the next yard where a question waits for you, in its Decide |
| `cmd+1`–`cmd+9` | opens the yard at that place in the settings' list, from anywhere; its row in the switcher has the key |
| `cmd+n` | opens [Add Yard](#adding-a-yard), from anywhere |
| `cmd+shift+p` | opens [the Pages](#pages); `esc`, or the key again, goes back to what was open |
| `cmd+shift+y` | opens [the Yard view](#yard) on the entry last shown and asks the yard again; `esc`, or the key again, goes back |
| `cmd+,` | opens the [settings](#settings) on the section you chose last; `esc`, or the key again, goes back |
| `ctrl+cmd+s` on a Mac, `ctrl+b` elsewhere | hides the list, or shows it again |
| `cmd+i` | opens or shuts the open conversation's [context drawer](#a-depots-line), and shuts a stage's |
| `cmd++`, `cmd+-`, `cmd+0` | the text a pixel larger, smaller, the usual size |
| `cmd+shift+l` | the next of the light, dark and automatic look |
| `ctrl+cmd+f` on a Mac, `F11` elsewhere | full screen, and back |
| `cmd+/`, and `?` where you are not typing | the keyboard shortcuts; `?`, `esc` or a press outside closes them, and until then no key types or answers in what is under them |
| `F10` on Linux and Windows | the window's menu |
| `cmd+z`, `cmd+shift+z` | in a field, takes back what was typed, and does it again; elsewhere `cmd+z` takes back what the notice that stands offers to, or the last change made in Build, or on Agent Groups or Routing in the Yard view the last one made there; with none of those it opens the last question this window answered, where it can be picked again |
| `tab`, `shift+tab` | the next, the previous row of the list; none while Build is open, which draws no list to step. In [the Yard view](#yard) they move through the page and then to the next entry |
| `enter` | sends the draft, the line and the files attached, as one mail to the one whose conversation is open (a long text as several: "A long text"), as the Send button does; on a card, does what the filled button says; on a parked bead's card or a bead's page, makes the move that is picked, with the line's words as its note |
| `shift+enter` | breaks the line where the cursor is; a text wider than the box goes on in the next row, and the box grows with its rows up to a third of the window, then scrolls |
| `up`, `down` in a text of several rows | the row above, below, in the same column; `home` and `end` are the row's |
| `cmd+v` | pastes text into the line, with its line breaks; a picture, or a file copied in the Finder or a file manager, is attached to the draft, never its name typed. On a Mac a picture is attached too where a text was copied with it, and a TIFF goes as a PNG; while the picture is still being read, `enter` keeps the draft and says so |
| `cmd+shift+a` | opens the file picker, as Attach does |
| `backspace` in an empty line | removes the last attachment |
| `cmd+c` | copies what is selected, as it was written: of a message, with the Markdown marks that are not drawn, or of the line while you type in it |
| `pageup`, `pagedown` | scroll the open conversation, card or notices by a page, with the focus anywhere; in Build, the yardmaster's conversation where its line has the focus, else the pane |
| `cmd+home`, `cmd+end`; also `cmd+up`, `cmd+down` on a Mac | the oldest message loaded, the newest; elsewhere, the top and the end of what is open |
| `F6`, `shift+F6` in a conversation, on Yard Notices or on [a bead's page](#a-beads-page) | the next, the previous card you can answer, from a card that is out of view too. On that card, `1`–`4` pick a visible option, `i` enters the words field, `t` the number field, and `o` opens the card in Decide |
| `1`–`9`, on a card | picks an option, or on a parked bead's card or a bead's page a move |
| `up`, `down` | in Decide, open the card before, the card after, from anywhere in a long card, and never scroll inside it; on a bead's page, pick a move; they act even while words are typed, from the first row of the words up and from the last down |
| `.`, in Decide | opens the open card's ⋯ menu; the arrows move in it and Enter takes the row they are on |
| `i`, on a card | types words; on a secret's, the value in its field; on a weighty card without a system unlock, the ask's number first; on a parked bead's card or a bead's page, the note for its move |
| `cmd+enter`, on a run ask's card | approves it: the yard runs the command the card shows, which it shows first where it was not in view to its end. On a weighty card it opens the offered system unlock first; where none is offered, the typed number must match the ask. No other card answers to it, Enter alone approves nothing, and while you decline the command neither does |
| `a`, on a question's card | starts a mail to who asks |
| `x`, on a question's card | puts it aside |
| `d`, on a question's card | declines it with words; a secret ask is declined at once, with none |
| `e`, on a card | shows the bead whole, or folds it again |
| `esc`, in the line of a conversation that names a mail to answer | drops that mail and keeps what is typed and attached |
| `esc`, on a card | leaves a decline asked for words, shuts the bead sidebar where one is open, leaves the words for the card's keys, then the pick, then clears the words, which the notice's **Undo** has back; in the field of a secret, leaves it, and what was typed is gone; in the number field, leaves it and keeps the number. On a parked bead's card: the bead sidebar, the line, the pick, then the note; on a bead's page: a question's field and its card, else the line, the pick, then the note |
| `/` or `cmd+f`, in Decide | opens the history with its filter typed in; `esc` leaves the filter, and what is typed stands |
| `x`, `shift+x`, on Yard Notices | marks the oldest unread notice read; marks all of them |
| `space`, `enter`, `.`, `cmd+c`, on a row of [the Yard view](#yard) | turns it on or off; opens its Edit; opens its ⋯ menu; copies its command: each where the row has it |
| `g`, `cmd+r`, `cmd+backspace`, on a row of [Providers](#providers) | shows its groups; reads the limits again; removes its sign-in, once it has asked |
| `up`, `down`, `enter`, `g`, on [Routing](#routing) | the stage or route before, after; opens the stage in Lines, or edits the yard-wide route; shows its group |
| `cmd+backspace`, `n`, on a yard-wide stage of [Routing](#routing) | deletes the route; makes a new one |
| `n`, on [Teammates](#teammates) | opens Invite… |
| `n`, on [Agent Groups](#agent-groups) | opens New Group… |
| `n`, in [Lines](#lines) | opens Add Depot…, but not in Build |
| `alt+y`, `alt+s`, `alt+f`, in [Build](#build) | opens or shuts the yardmaster's conversation; says where the line comes from, or compares its two sources; edits the flow's file, where a repository holds it |
| `esc`, in [Build](#build) | shuts what was opened last, then leads back to the list |
| `up`, `down`, `cmd+backspace`, `n`, on [Depots](#depots) | the depot before, after; removes it, once it has asked; opens Add Depot… |
| `alt+1`, `alt+2`, `alt+3`, with a bead in [the sidebar](#the-bead-sidebar) or whole | its Description, Activity, Details. On a Mac these and the five below are letters while you type in a field |
| `alt+c`, `alt+y`, `alt+w`, `alt+t`, `alt+enter`, there | copies the bead's id; asks the yardmaster about it; watches the screen of who works it; opens it in the yard that has it, on a bead's page too; shows it whole, or goes back |
| `alt+d`, on a depot's page in [Lines](#lines) | opens or shuts its settings; with them open `alt+c` copies its path, `alt+o` opens its folder, and `alt+r` and `alt+b` copy and open its remote where one is known |
| `esc`, in Build | leaves a field, a form or a drawer, then the editor for the flow's List |
| `left`, `right`, `enter`, `=`, `-`, `0`, `shift` with an arrow, on a [Lines view](line-views.md) | the bead before, after; opens it; closer; further; the whole line; moves the picture |
| `up`, `down`, on the Pages | walk the list of pages, opening each in the pane, stopping at the ends |
| `alt+up`, `alt+down`, or `[`, `]`, on the Pages | the open page's versions: newer and older with the arrows, the version before and after with the brackets |
| `c`, `f`, `a`, `o`, `x`, `r` on the Pages, with the note box not focused | opens or shuts the comments; the version's words and files; opens the **Comment on** list, where the version has slides or frames; where a page [drawn in the window](#a-page-drawn-in-the-window-on-a-mac) asked to open an address, opens it in the browser (once it has stood a second) or dismisses it; draws a page that stopped again |
| `cmd+o`, on the Pages with the note box not focused | opens the page at its host in the system's browser, where **Open in Browser** stands |
| `cmd+s` | saves the picture shown full size |
| `cmd+w` on a Mac | closes the window ([Closing the window](#closing-the-window)) |
| `cmd+q` | quits. On macOS closing the window hides footplate while the menu bar item is on, and quits while it is off; under sway or i3 closing keeps the window in the scratchpad while the tray's item is on and a tray draws it, and quits else; on any other Linux desktop closing quits too ([Closing the window](#closing-the-window)) |

And with the pointer:

- A drag over a message's text, a double click on a word or a triple click on
  a line selects it, within one message at a time.
- A file dropped on the window is added to the draft; a zip drops to its
  files, a folder to the files one level deep.
- A click on a bead's chip in a mail opens the bead in [the sidebar](#the-bead-sidebar)
  beside what is open, which stays as it was, and `esc` shuts it.
- A click on an image in a mail or a note shows it full size over the window;
  Save, beside the ×, writes it to your Downloads folder ([Saving an
  image](yards.md#what-it-talks-to)), and `esc`, the × or a click outside it
  shuts it. A right-click on an image, small or full size, offers Save Image,
  which does the same.
- On a Mac the content reaches the top of the window and no title bar is drawn
  above it: a drag that starts in the window's top line moves the window, and
  a double-click there zooms it, minimises it or does nothing, as the system's
  setting says of a title bar. On Linux and Windows the desktop draws the
  title bar.

## Searching the yard

`cmd+shift+f`, or the magnifier between the yard's mark and Work on the rail,
opens a box over whatever the window shows. (**Go to…**, `cmd+k`, finds the
places of the window; this box asks the yard for what it holds. In a very low
window the rail has no room for the magnifier, and the key opens the box.) Type
some words, and once they stand still for 150 ms the yard is asked for what
every one of them is found in: beads (by id, title, label, flow, assignee,
stage or depot), depots, lines and crew members, each under its head, best
first. Beads have two heads, **Open Beads** and **Done Beads** under it; where
you type a done bead's id, or its last three characters or more, that bead is
the first row all the same. A bead's row has a mark, filled where the bead is
open and hollow where it is done, then its title, its depot, its stage by [its
name](#names) and the end of its id; a done bead's title is quieter. The words
you typed stand out in the titles and names. A quiet line says how many more
beads match than the box shows. What was found stays while the next answer is
on its way.

The arrows move and Enter opens; so does a click. A bead opens in [the
sidebar](#the-bead-sidebar) beside what was open, a depot and a line open in
Lines, a crew member in Crew, and the box and any sheet over the window shut,
but for Work, which stays under a bead. Two bead types can have a line of one
name in a depot; the depot opens then. Enter before the answer has come opens
the first thing the words find, once they have found it. What this window has
no place for leaves the box open, which says so.

The last row looks further: **Search Inside Beads** reads the bodies and notes
of the open beads and those closed of late, and then **Search Inside Older
Closed Beads Too** reads every one. A bead found that way says whether the word
stood in the text or in a note. Typing goes back to the quick search.

`esc`, the key again or a click outside shuts the box, and the focus goes back
to where it was. While the yard is away the box keeps your words and what was
found, and asks again when the yard is back. A yard whose yardr is older than
the search (before 0.27.0) says so
in the box. The words you type are kept nowhere.

## A depot's line

The **context drawer** says what the agents read. A press on a stage of a
flow, in the tracks of All Depots or over a flow's List, opens the stage's: its
stage file, the group that serves it and the group's prompt, under **Stage**,
**Group** and **Prompt**. **Context** in the head of a crew member's
conversation (`cmd+i`) opens theirs: **Role**, the prompt the member runs
under, and **Prime**, what a session of theirs reads when it starts, in order,
which only a window on the yard's machine can show. The drawer stands beside
what it explains and covers none of it: in a narrow window the list gives way
to it, and in one too narrow for both the drawer is a page of its own. `esc`
or its Close shuts it. **Copy Path** at its foot copies where the file is.

Where the window runs as the yard's operator, the context drawer and Build
read a depot's line whole through `Line`: each flow named by its source
(`store`, `line <name>` for a line-managed flow, `repo@<commit>` for a git
depot's repository flow, and `repo (directory)` with its directory for a dir
depot's), each stage's rule with its scope and filters, its chain, its stage
file and the prompts of the groups that serve it, and the crew's prompts. The
drawer reads it when it opens on a depot, and not again for another stage of
the same depot while it stays open; Build reads it when it opens on a flow.
Both read it again once the yard has answered a write of their own (a stage
file, a flow file or a prompt saved), and whenever the yard says
that a flow was changed, removed or chosen for a depot, whoever did it. The
line stays in view meanwhile, what you typed stays too, and nothing is written
from it until the new one is in. A read that fails says `The line could not be
read.` with the yard's words and **Try Again**. A prompt's editor, as it
opens, reads each of the yard's other depots once, to say where the prompt is
used ([Editing a prompt](#editing-a-prompt)). A filing by mail says to look
again once the card lands, rather than pretending to be live. A yard from
before the call says, in no red, that its yardr is older than reading a
depot's line, and is not asked again.

### Editing a prompt

A group's prompt and a crew member's have an **Edit…** where the `Line` read
answers that a card can carry the prompt, and on a depot's own role file
([below](#a-depots-own-role-file)). That answer decides, not where the
prompt's file stands. Where the read says a card cannot carry it, the read's
reason stands in Edit's place: a text longer than a card shows, or one a card
does not show as written. In Build a prompt can also come [from a
file](#a-text-from-a-file), and a group that has none can be given [its first
one](#a-groups-first-prompt). A prompt file the yard wrote is named by its digest,
and a row says the digest by its first twelve digits.

A prompt is edited as a stage file is ([the editor, the review and the
gate](#the-editor-the-review-and-the-gate)), and it saves in place: no mail,
no card, and no yardmaster between. The same editor stands wherever the prompt
is shown, since the prompt is the group's or the crew member's whatever stage
reads it: in the context drawer's **Prompt** and **Role** tabs, where **Edit…**
is in the foot with a note of what an edit does, in a sheet over
[Build](#build), and in one over [Agent Groups](#agent-groups).

A prompt is one file wherever it is read, so a save changes it for every stage
and crew member that reads that file, in every depot. The editor says so over
its field, and again in the review over the weight. It names the group the
prompt is of, with what runs it (`Assigned: builders (herdr · kind claude ·
model opus)`; a crew member's says `Crew member yardmaster`), and under that
what reads the file: `Used by: 3 stages in 2 depots, 1 crew member`. Each use
is a row, `yardr · default · new — builders` (a flow of a bead type is named
by its type first, `task · default`) or `crew yardmaster`. A list of more than
four rows ends in `and K more`, and a press opens the rest, which scroll. Two
prompts are one file where the yard found both at the same place by the same
source; a depot's own role file is that depot's alone, so another depot's file
of the same relative path is another file and is not listed.

The list is made from the `Line` read of every depot the yard serves, which
the editor asks for once as it opens, with no polling (Cancel and Edit again
asks again). A depot's own role file's is made from that depot's line alone,
which the window holds, so it stands at once and asks for no other. Until the
answers are in it says `Reading where this is used…`. Depots whose lines could
not be read are named under the list with why, those with one reason on one
line (`docs, web: not read (store busy)`), while the rest still show. A group
that serves a stage only behind another rule's first group, in a depot where
no chain shows its prompt, is not listed: the read carries no prompt for it.

The review's weight is `WEIGHTY · code: changes what every new session of
builders reads`, naming the group or the crew member, and that name is the one
typed back where no unlock is offered. **Save** writes the text whole through
`PutPrompt`, over the digest the `Line` read named for the prompt, with
`weighed`: a group's by its name and its depot, a crew member's by its name
alone. The yard writes the prompt where it keeps it and answers it as it now
stands, the editor closes and the line is read again.

Under the prompt a line says it was saved, in which file the text it replaced
is kept (it stays on disk), that editing and saving that text again puts it
back (a prompt has no Restore), and that a session already running keeps the
prompt it started with. The line stands while the prompt reads as the one
saved, and goes with the next edit.

A yard from before the call, which has no `PutPrompt`, says `This yard is
older than saving a prompt in place; update yardr`, with the text kept: there
is no mail to fall back to.

#### A depot's own role file

A prompt the `Line` read found in the depot's repository (`source` `depot`,
at the path it names and the base commit it was read at) is a depot's own role
file, such as a group's relative `roles/builder.md`, read against each depot.
No card carries it, and the yard does not write it: pointing the group at a
copy in the yard would change it for every depot. It has an Edit all the same,
in the same places and with the same editor, review and list of what reads it.

Its save writes no prompt. The review's button is **File Bead**, which files
one bead in that depot (`FileBead`), titled by the file's path and no other
word (`` `.yardr/roles/builder.md`: update the role file ``, since a title goes into
a commit). Its body says to replace that file whole with the text below it, in
a fence; that it was edited in footplate from the file at the commit the line
read; and, where the file has changed since, to keep both changes and say in
the note what was merged. A builder commits it, and the text applies once that
commit has passed review and landed. Nothing changes before then, so no unlock
is asked and no name typed back, and the review says what the button does in
the weight's place: `Files a bead in yardr: applies after a builder commits it
and it lands`. The drawer's foot note says the same in its own words.

The prompt keeps the text the read gave, which is the text in force, and a
line under it says `Filed yd-abc in yardr: the new text applies once it
lands.`, the bead's id a link that opens the bead as a bead's id does in mail.
The line stands while the line reads the file at the commit the bead was filed
from, and goes with the next edit; the window does not follow the bead to its
landing. What the yard refuses is said in its words (`Not filed: …`). A
directory depot's role file has no commit, and nothing lands from a directory
depot, so it has no Edit: the read's reason stands there.

#### A group's first prompt

If you're the operator on the yard's machine, a group with no prompt has
**Add Prompt…** and **From File…** in Build's panel, on each stage it is the
first group of. Both lead to the same sheet, review and gate as any prompt,
with the group's name typed back where no unlock is offered. A prompt has 8192
bytes at the most and no control characters. The editor says so in its own
words, since `PutPrompt` replaces a prompt and refuses a group that has none.

**Save** reads the line again, and writes nothing where the group has been
given a prompt since. Then it writes the text to a file in the yard's home,
`roles/<group>.<sha256>.md`, named and kept as the yard keeps the prompts it
writes, and runs `yardr group set <group> prompt=<file>` as you. From then on
it is a prompt like any other, with **Edit…** wherever it is shown. Where yardr
refuses, the editor keeps the text with its words. The file then stays in
`roles/`, and nothing reads it.

**Undo** in the notice, or `cmd+z`, unsets the group's prompt again. The file
stays on disk. Where the group names another prompt by then, nothing is
changed and the notice says so. For a yard at an address, set the first prompt
on its machine.

### Editing a stage file

A stage file is the text a session in the stage reads when it starts. Every
stage file has an **Edit…**, in the context drawer's **Instructions** tab and in
Build's panel (**Add Instructions…** where the stage has none), and the edit ends
in one Save: no mail, no card and no yardmaster between. Where it is saved
follows from where the flow is read from:

- a flow the yard stores, a line's too, is saved in the yard, also where it
  stands in front of a repository's file;
- a git depot's own flow is saved in the repository, as one commit on the
  depot's base ([A repository's file](#a-repositorys-file)). Its flow file has
  an Edit as well;
- a directory depot's flow has no Edit. Its line names the file to edit, and
  the folder it is in;
- a flow whose source this window does not know has none.

Where a flow's stage files
come from is said once, at the top of the flow (below), and not under each
stage. The drawer's Instructions tab draws the section under the file's head:

- the yard's warning, in red, where the file's `## Ask` is broken. The
  yard saves such a file all the same, and says so on every read until
  it is fixed;
- where the yard says a store flow differs from the repository's file, a line
  saying so, for the stage whose file differs and, on the others, for the flow
  as a whole. It does not say which side changed, since the yard compares both
  as they stand and keeps no record of what a copy was made from. Switching
  back is yours to do in the yard, and this window does not offer it;
- **Edit…** or **Add Instructions…**, and **Restore Prior Text…** where the text
  the file stood as before its last save is known: the yard keeps that of its
  own files, and the window that of the last file it saved in a repository;
- the line that says what the last save left.

#### A text from a file

In Build's panel **From File…** stands beside the stage file's **Edit…** or
**Add Instructions…**, and beside the prompt's. It opens the system's file
picker. The Markdown file you choose is read on this machine, and its text
opens in the sheet at **Review Change**, line by line against what stands.
**Back to Edit** has it in the field, and **Save** passes the same gate as an
edit that was typed. A file dropped on the panel does the same: on the prompt
it is for the prompt, and anywhere else for the stage file. The text lights up
while a file is held over it.

A file for a repository's flow is reviewed against the file at the tip of the
depot's base, and saved as a commit. A directory depot's flow takes no file,
nor does a prompt that no card can carry.

One file is taken at a time: `.md` or `.markdown`, in UTF-8, with something in
it and no control characters. It has 64 KB at the most, and one for a prompt 8
KB, which is the yard's bound; a depot's own role file has 64 KB. What is
refused is said under the text it was for (`notes.txt is no Markdown file
(.md).`), and stands until another file is given or another stage is picked. A
text that reads as the one that stands opens nothing, and a notice says so.
Where another editor holds typed text, that one is to be finished or cancelled
first. A Linux desktop with no file picker says why it could not choose one; a
drop needs none.

#### Where the flow's stage files come from

The line under the flow's name in Build says it, in a few words, and the
context drawer's Instructions tab beside the file. The words are the flow's
source:

- a flow the yard stores: `Yard configuration`. One that stands in front of a
  file of the depot's repository says so after it, `Overrides repository`, or
  `Overrides directory` for a dir depot's. The yard says that of a flow
  (`shadows`) whether or not the two differ and whichever window made the copy,
  so it reads the same after a restart; a yard from before it says so tells of
  one alone that differs. [Compare Sources](#comparing-the-two-sources) shows
  the two side by side;
- a line's flow: `Yard configuration · From line starter`;
- a repository's flow: `Repository · abcdef0`, with **Edit Flow File…** beside
  the words (`alt+f` in Build);
- a dir depot's: `Directory`, with the file to edit under it.

#### The editor, the review and the gate

An edit is two steps: the text, then the review, which is where it is saved.

**The text.** Edit opens a field over the text that stands, with the focus in
it. Enter breaks a line, `esc` leaves the field and keeps the text, and
**Cancel** drops it. **Review…** is held while the text is blank or is what
stands. One editor stands at a time, over a stage file or a prompt: Edit
elsewhere, while the open one holds typed text, says to finish or cancel that
one first. A text half edited waits while you have another yard open, each
yard with its own, and is there again when you come back.

**The review**, headed **Review Change**, writes nothing. It has, in order:

- how many lines are taken out and put in, and the change line by line: a `-`
  before each line taken out, in red, and a `+` before each put in, in green,
  three unchanged lines either side, and a longer run counted (`12 unchanged
  lines`). A last line with no break at the end is said so, since it is not
  the line with one;
- for a prompt, what reads it ([Editing a prompt](#editing-a-prompt));
- the weight, in the words of a card's: `WEIGHTY · code: changes what every
  future session in this stage reads`;
- **Cancel**, **Back to Edit** (or `esc`), which keeps what was typed, and
  **Save**.

**Save** passes the weighty gate before anything is written: the system's
unlock where it offers one (Touch ID or the login password on a Mac, polkit on
Linux), and where it offers none the stage's name typed back in the review,
with anything else sending nothing. An unlock that is cancelled writes
nothing, and the review stands as it was. Passed, the window writes the text
whole through `PutStageFile`, over the digest the file was read at, with
`weighed`. The yard answers the file as it now stands, the editor closes and
the line is read again. In the drawer and in Build a line under the file says
it was saved and that Restore Prior Text… puts back the text it replaced, or,
where the yard found its `## Ask` broken, says so in red with the yard's
words.

Where neither the editor nor that line is in view as the yard answers (the
drawer is on another tab or stage or under a sheet, Build has no panel of that
stage open, or you are at another place), a notice says what the line would:
`The stage file of new: Saved.` It does not name Restore Prior Text…, whose
button is not there. A save that was refused keeps the text in the editor, and
its notice, in red, says why. It goes when you save again, or when the line as
read shows that the save went after all.

A file or a prompt that moved since it was read is not written over. A line
read again that says it is another holds **Review…** and **Save**, with a line
saying so and the typed text kept, and so it is with a text you come back to
after another yard. While the line is being read again **Save** of a stage
file or a flow file waits for it, since the read says whether the file is the
yard's or the repository's. A yard that refuses the call, for the same reason or another,
says so in its words under the review, with the text as it was. Copy the text
out if you want it, cancel, and edit again over the text that stands. A yard
that did not answer may or may not have written it, and says so; the editor
stays. A save on its way when you open another yard goes to its own yard,
once. When you are back that yard's notice says that the text is saved, or why
it is not; a text that was not saved is still in the editor.

A half edited stage file whose flow is gone from the line goes on over the
flow that takes the same beads now. Where there is none it stands in Build
over any flow of the depot, held as changed, where you can copy its text out
and **Cancel**. So do the prompt of a group that no stage names any more and
that of a crew member who is gone. An editor of a depot that was taken out of
the yard stands so over any flow of any depot. Wherever an editor stands so,
its sheet's head names the depot.

**Restore Prior Text…** opens the same review from the text that stands to the
text the file stood as before its last save, passes the same gate and writes
it over the digest that stands. It keeps one step back and no more: the text
the restore replaces becomes the new prior text.

#### Drafting with the yardmaster

**Ask Yardmaster**, at the right of the head of Build's stage file sheet, opens
the yardmaster's conversation beside Build (in Crew where the window has no
room for both) and puts a message in its line: the stage with its depot, flow,
file and group, what to draw on, and the text as the field has it, with what
you typed. Say what you want at its end and send it. Nothing is sent before
you do.

The yardmaster answers with the whole new text in a block that names the stage
(` ```stage-file:<depot>:<flow>:<stage> `), as the message asks. Under such a
mail stands **Review Change…**, with the stage and its flow. A press opens the
sheet at the review of the change, line by line. From Crew it opens Build first,
with the conversation beside it where the window has the room. **Save** in the
review passes the gate and writes it as any other change. **Cancel** drops it,
and **Back to Edit** lets you change it first. You can ask again and open the
next proposal over the last one. If you typed the stage name to confirm the
last proposal, type it again for the new one. A text you typed that is in no mail of that
conversation is not replaced: the window says to finish or cancel that edit
first, and so it does while the form of a new stage, a new line or a stage's
name is open there. A mail whose block is blank or was cut short, or whose stage
the yard does not have, has no button. A block is cut short as well where the
text has a fence as long as the block's own. A second block without a language
label can look like the rest of a cut-off file. Ask for the file in one block
with a longer fence.

The message asks for the yard's own standards and templates, which it looks for
in the yard's `yard-standards` repository, and for the starter pack's roles.
The window reads neither. Keep such a repository as a clone the yardmaster can
read (best practice in its README, a template for each stage and role), and
name its place in the yardmaster's prompt or the yard's rules.

#### A repository's file

Edit on a stage file of a git depot's own flow reads the file itself first, at
the tip of the depot's base (`DepotFile`), and opens on that: the text as the
repository has it, with `{{operator}}` where the read of the line fills in a
name. The button says `Reading…` meanwhile, and an editor whose place you left
before the answer does not open. A stage with no file opens an empty editor.
**Edit Flow File…**, beside the flow's source in Build, does the same for the
file the flow is read from: its own (`.yardr/flows/<flow>.flow`), or
`.yardr/line.yaml` where it has none. A file that could not be read opens
nothing, and why stands under the Edit.

The review is the one above, and its weight names the commit: `WEIGHTY · code:
commits .yardr/flows/default/review.md to the repository of web, and changes
what every future session in this stage reads`. A flow file's says that it
changes the stages and moves of every bead in the flow, and the name to type
back is the flow's. **Save** commits the text on the depot's base and pushes it
as the depot's landings push. The line under the file then says so: `Saved:
commit 4f2c1ab on main of web, pushed to origin.` Where the depot pushes
nowhere it ends `, on this yard only.`, and where the yard's own base is not at
the commit yet it adds that the yard follows it from its next fetch. What the
yard warns of stands after it, in red.

- **Restore Prior Text…** stands with that line. It opens the review from the
  text saved to the text the file held before, and its Save is a new commit
  over the one just made, through the same gate: a file that changed since is
  refused. The window keeps that text for the last file it saved, until another
  is saved or the yard is left. A file that was not there before the save, or
  was blank, has no way back, and the line says so.
- A save the yard refuses keeps the text, with `Not saved: ` and the yard's
  words under it. Save tries again, and **File a Bead Instead** files a task in
  the depot with the whole text, for a builder to commit.
- A save that got no answer may have gone. The editor says so and reads the
  file again: where it reads as you typed it, it is saved. Where that read
  fails too, the next read of the line has the file read once more.
- Where the line is read again at another commit, so is the file. One that
  reads as it did changes nothing for you: the save goes over the new commit.
  One that changed holds Save, says so and keeps the text.
- A flow of the yard's own that takes the repository flow's place holds Save as
  well, since the file is no longer the one the flow is read from.
- A yard from before the call opens the editor on the text the line read. Its
  review has File a Bead Instead and no Save, and says that the yard is older
  than saving a repository's file in place.

### Choosing what serves a stage

The context drawer's Group tab carries **Served By…** under the stage's rule,
which opens a picker. It names that rule's id, its scope and every filter it
sets first, then the yard's groups as the line names them, each with who it is
(agents, command, people, another yard), the group that serves now marked. No
pick is ambiguous about which rule it moves.

Picking a group only marks it, and **Send** mails the yardmaster to file its
card, once; the drawer then says so under the picker, with the yardmaster's
answer where one comes and **Clear**. Looking through the groups, or changing
one's mind, sends nothing: a second pick replaces the mark, and picking the
group that serves now marks nothing, with Send standing dim. The card stands
in Decide, and this window approves nothing. Under a rule that is this depot's
own the card is its route card (`route set`). Under a yard-wide rule the card
is the set-aside for this depot alone (`route add --depot`): it names that
rule and its scope, and the yard-wide rule itself is never named as changed,
so every other depot that keeps it stands unmoved. A stage no rule serves
takes a new rule the same way. A rule's filters and its chain's conditions are
not edited here; the yard-wide routes are edited in [Yard](#yard)'s
[Routing](#routing), and the rest stay at a terminal.

## Build

A flow's pane in Lines has two views, chosen in its head, **List** and
**Board**, and **Edit Line** beside them, which opens the line itself: Build.
The List groups the flow's beads by stage, with a
head for each stage that has beads: its mark, its name, its count and who
works it. A press on a head folds that stage's rows away and leaves the head,
and a second press stands the rows again, so a long backlog does not push the
stages after it out of sight. A bead that comes to a folded stage does not
open it: the head's count and mark say it came. The fold stays while another
yard is open and when this one is opened again, and is not written to disk, so
it goes with the window. The Board and Build have no fold.

**Edit Line** stands for the operator's window. **Exit Edit Mode** or Esc
leads back to the list as it stood, scrolled where it was. What you had begun
in Build waits there for the next time.

Build draws the depot's line as one track of round stages, read through `Line`
as the context drawer reads it ([A depot's line](#a-depots-line)), for the
operator's window alone. It asks for the line of the depot the flow stands in
when Build opens, again when it is opened anew or another depot's flow is
opened in it, after each write, and whenever the yard says that a flow
changed, so that the track is what the yard holds now. The pane says "Reading
the line…" until the first read is in. The line stays in view while it is read
again, and nothing is written from it until then. A form you have open keeps
what you typed meanwhile, and the read shuts it only where its stage or its
flow is gone. A read that fails says `The line could not be read.`, the yard's
words and **Try Again**, over the track where one stands. A yard from before
the call says its yardr is older than reading a depot's line, in no red. In
Build the head's names give way to two pickers, the depots that have a flow
and the open depot's flows, and a pick opens that flow in Build. If you're the
operator on the yard's machine the first lists the depots without a flow too,
marked `no flow`, and the second ends with **New Line…** ([A new
line](#a-new-line)).

Under the head stand the flow's name and one quiet line: where the line is
read from ([Where the flow's stage files come
from](#where-the-flows-stage-files-come-from)) and what it is made of (`Yard
configuration · 5 stages · 5 groups`). Where there is more to say of the
source, press it, or `alt+s`: it names the file and the revision, or opens
[Compare Sources](#comparing-the-two-sources). A repository's flow has **Edit Flow File…** beside it, which opens
the flow's file in the sheet below, and under it what its last save left.

The track runs down the pane with every stage in order, however long the line
is, and scrolls by itself. Each stage is a disc with its runner's glyph in it:
a bot where a herdr group serves the stage, a person where a manual group does,
a terminal where a script does, a link where another yard does. A stage that
ends the bead has a flag, and the backlog a tray. One that nobody works has a
dashed edge and a person with a plus: press it, and the panel's **Type** and
**Group** fill it. Beside it stand the stage's name and who works it: the
group's name, a script's command in the code face, or a manual group's
members. For agents on a local store flow the operator also sees the saved
session limit and model under the group. A press on a stage picks it, and
its panel opens beside the track. Press it again to close the panel. Build
opens on the first stage with a bead at work, unless a stage was picked
already or one is being added. Below 760
pixels of pane at the usual text size the panel takes the track's place, with
a way back.

Under a stage with a choice stand its outcomes, and only those: a stage's
other moves are ones a person makes by hand. The one that goes on to the next
stage is `done → approved`, and one that goes elsewhere says where, `changes:
back to new` or `failed: on to decide`.

What follows is written at once where the yard is on this machine. For a yard
on another one, see [Lines on another machine](#lines-on-another-machine).

If you're the operator, a **+** (Add Stage) appears
between connected stages of a store flow, which is one the yard itself keeps:
your own, or one that an installed line (a pack) brought. Installing that line
again leaves a flow you changed as it is. Press it to open **New stage between
review and merged**, for example. Enter a name using letters, digits and
dashes, starting with a letter or digit. **Group** lists the yard's groups:
agents, then people, then commands, each with what tells it from the others
beside its name: the model its agents run on (or the harness, or `Paused`),
who its people are, or `Command`. In a long list you type to find one, by its
name or by those words. A route left by a deleted stage selects its group when
you reuse the name. You can also pick a ready-made stage to fill the name and
an available group.

**New Group…** stands beside that list. Everything a new group needs is
filled in, so Enter is enough:

- **Name**: offered after the stage (`review-agents`), and selected, so that
  what you type takes its place. It must be free.
- **Type**: **Agents** or **People**. For **People**, pick at least one user
  under **Who**.
- **Harness**, **Model** and **Prompt**: those of the group that works the
  stage now, or the first harness that is ready. The prompt can be any other
  group's, or none.
- **# Agents**: one, to begin with.
- **Permissions**: what its agents may do without asking, as `yardr harness
  show` lists it for the harness, with a line that says what it means. It
  begins at the one yardr itself starts unwatched agents with. **Asks Each
  Time** stops at every question until someone answers in the session.

What another group's agents are started with beyond these is not taken over,
since it could hold a secret, which would then stand on the command line. If
another group already works the stage, the form names it.

The last line shows where beads will go. **Cancel** or Esc leaves the yard
alone. **Add** or Enter applies the change immediately. Every move from review
to merged now goes to the new stage, whose `done` leads to merged. Review's
other outcomes stay as they were. No stage file is required. A form you have
begun waits here while you look at another flow or another place, and so do a
new name and a pick under **Group**. Esc shuts none of them while they
are out of view, and the usage panel opened over one shuts first. Another
stage picked or another yard drops what was begun in the panel, and so does a
**+**. While the form of a new stage stands no other stage can be picked.

A stage's panel has one of them open at a time: its name, its command, who
works it or how the group runs. One in which you typed nothing shuts as you
open another. One with something typed stays, with the focus back in its
field, until you save or cancel it, and the panel says so under **Group**.
While the yard is taking one of them no other opens.

If several depots use this flow, the stage appears in all of them. Build
checks their routes before making any changes. It creates any new group first,
then adds a route in each depot that needs one. An AI group can use an
existing yard default. People and scripts need a route in each depot. Build
never creates a yard default.

Build writes the flow last. It reads the flow once more before it makes
anything, and again right before it writes it: a flow someone changed since is
never written over, and the form says `Not added: default changed since.`
Deleting, renaming and an Undo ask the same first. Build then reads the line
again and shows what the yard has. The form stays until the yard has answered,
and takes no change meanwhile. A refusal stops the remaining steps, and stands
in the form with what you typed: it gives the reason and names any new group
and routes that remain, and a group that was made is then the one picked.
Where the form is out of view the notice says it. **Undo** in the notice of an
added stage restores the previous flow, then removes only the routes Add
created. The group stays available. If a bead has already entered the stage,
the yard can refuse to restore the flow and the route stays in place. The last
change made in Build can be undone once with `cmd+z` after its notice has gone
too.

**Ask Yardmaster**, or `alt+y`, opens the yardmaster's conversation in a
column where the list of lines was, so that what to change can be said with
the line in view, and **Hide Chat** or the same keys shut it. It is the
conversation Crew opens and not a copy of it: the same mail, read once, with
the same unread count (what the column shows is marked read, as in Crew, and
nothing is until you open it), the same draft in its line and the same send, to
the yardmaster. Its head names the yardmaster and its state, with Screen beside
them; it has no Context button, since that drawer reads a depot's line of its
own, which Build is drawing. Its composer asks `Say what to change…`, and its
button is Voice until something is typed, as it is everywhere. What you send
says which depot, line and stage you had open. A card in it keeps its keys
while a form or a sheet of Build's is open, but not under the question before a
stage is deleted, which is answered or left first. What is typed there is the
yardmaster's draft, which goes with the column and comes back with it, and
which Crew has too. Nothing you do in Build is mailed to it, and the line's
state goes nowhere by itself.

The column is 22% of the window wide, between 300 and 400 pixels at the usual
text size, and stands where the pane keeps more than its floor beside it: from
925 pixels wide at that size, and wider with larger text. Where the window is
narrower, Ask Yardmaster opens the conversation in Crew, with the depot, the
line and the stage put in the draft for you to send or change.

The panel of the picked stage names it, with where it stands on the line
(`Stage 3 of 5`), and under that says its **Type** (**Agents**, **Command** or
**A Person**), its **Group**, what runs it and the stages after it.

If you're the operator, pick **Group** on a store
flow to change a stage's worker. Choose an AI group, people or a script, or
press **New Group…** beside the list, as you would when adding a stage. Esc lets go of a pick
that is not saved. **Save**, or Enter in a new group's field, changes the
first group on the stage's routes in every depot using this flow. The filters,
conditions and fallback groups stay in place. A yard default stays as it was
and the depot gets its own route. If only some beads match, the others still
have no route. Where the flow has no route at all for a binding, Build adds
one for the operator's beads only. The track shows the new worker when Build
reads the line again.

**Undo** restores the previous groups and removes the routes this save added.
Save and Undo read the routes first, and change none that someone changed
since. A new group stays available. If a depot refuses a change, Build stops,
puts the earlier routes back and says so in the form, which keeps what you
picked. Where one could not be put back, a notice names it. Stages that close
a bead have no picker. On repository flows the panel shows the type and the
group as words.

Under **Group** an agents' stage has how its group runs: **Harness**, a list
where the yard has more than one that is in use or signed in, **Model**, from
the models that harness lists or its default, and **# Agents**, how many of
its sessions run at once (1 or more: the group's switch under [Yard](#yard)
pauses it). Change one and the panel says what else the group works, first or
as a fallback, since the change reaches all of it: `reviewers also works
review in jbb and check in tools.` **Save** writes what changed at once, with
one `yardr group set`, as you, and new sessions start with it. Another harness
starts with its default model, and drops an effort it doesn't take. A group
with arguments of its own keeps its harness, since they are written for that
one. **Cancel** or Esc leaves the group alone, and **Group** and **Type** wait
until you do either.

**Undo** in the notice, or `cmd+z`, writes the old settings back. Both read
the group first and leave one that someone changed since: the panel says so
and shows it as it is now, with what you picked still picked. A refusal stands
over the buttons in yardr's words. Repository flows show the harness and the
model as words.

What the stage reads stands under that, each text in place and folded at eight
lines, with how many more there are and **Show the Whole File**, which opens
that text whole until you leave Build (the context drawer folds at 30):

- an agents' stage reads its instructions, which is its stage file, and its
  group's prompt under them.
  A prompt has an Edit (below) where the read says a card can carry it; where
  it says a card cannot, its reason stands where an Edit would. A group with
  no prompt says so, with **Add Prompt…** for the operator on the yard's
  machine ([A group's first prompt](#a-groups-first-prompt));
- a script's stage reads its command, whole and in the code face, with an Edit
  (below, for the operator on the yard's machine); a line under it says that
  the yard holds the command and not the file it names, so a script file is
  changed where it lives;
- a person's stage reads its members, one to a line, with what the list is
  under them (who may move a bead out of the stage, which no card carries),
  and its stage file, which holds its `## Ask`.

A stage file has an **Edit…**, and an **Add Instructions…** where the stage has
none, on every flow the yard stores and every git depot's own (see [Editing a
stage file](#editing-a-stage-file)); a directory depot's names the file to edit
in its folder. **From File…** beside either, and beside the prompt's Edit,
takes the text from a Markdown file, as a drop on the panel does ([A text from
a file](#a-text-from-a-file)). A line under the file says what the last save
left, with **Restore Prior Text…** under it, which stays when you look at its
review and cancel. A broken `## Ask` in a file saved earlier is said in the
context drawer's Instructions tab alone.

The stage file's Edit opens the drawer's editor in a sheet over the Build
pane, below the line's name, in from the pane's sides: 756 pixels wide at the
most and 584 high, and taller where what a save reaches, a depot that was not
read or a refusal needs the room. Its head names the stage and its flow, with
**Ask Yardmaster** at its right ([Drafting with the
yardmaster](#drafting-with-the-yardmaster)), under
it stand the file's path and where its text comes from, and the editor's field takes the room the sheet leaves.
It works as [in the drawer](#the-editor-the-review-and-the-gate): **Review…**
shows the change, which scrolls in a box of its own while the weight and the
buttons stay in view, and **Save** there passes the gate. The track and the
panel stay under the sheet until it closes, and then the panel reads what the
yard holds. At the window's floor the sheet covers the panel's page and fills the
pane, which scrolls to the buttons where it is a few lines too
low for them.

If you're the operator, a script's command is changed
from its panel. **Edit…** opens a field in the code face in the read's place,
over the command that stands. **Save**, or Enter, writes it at once with
`yardr group set`, as you. Several words are one command (`scripts/land
--squash`). Save is held while the line is blank, breaks across lines or is
what stands. Esc leaves the field with the text kept, Cancel drops it, and
picking another stage or pressing a **+** drops it.

The command is the group's, so every stage the group works runs the new one,
in every depot, from its next session. The panel and the track show it once the
line is read again, and **Undo** in the toast, or `cmd+z`, writes the old
command back. Where yardr refuses, the field keeps what you typed with its
words underneath, and where you have gone to another place meanwhile the toast
says them. Where the group works the stage no more, the field shuts and the
toast says so. The command is read again before Save and Undo write: one that
changed since you opened it is left alone, and the words say what it is now.
Save again to write over that one.

A group's prompt is changed from its panel in the same sheet, whose head names
the group and the flow, over the prompt's file. Its words and its gate are [a
prompt's](#editing-a-prompt), and the line that says it was saved stands under
the prompt's read. Nothing is mailed. The editor is the window's one: a
prompt's editor opened in the drawer stands in Build too, as the sheet, over a
flow that has a stage the group serves.

If you're the operator, press × beside a stage's name
on a store flow, which shows under the pointer and while the stage is picked. The question at the stage says where beads will go (its `done`
outcome or first exit) and names any other depots that use the flow. Cancel or
Esc leaves it alone. Press a grey × to see why the stage must stay.

**Delete** runs `yardr flow set` as you. The track refreshes and the stage
disappears. **Undo** in the notice writes the previous flow back. The stage
file, route and group stay in place. If yardr refuses, for example because a
bead entered the stage, or the flow changed since, the notice gives the reason
(`Not deleted: …`, or `Not restored: …` for the Undo). While the line is being
read again the question stays, with **Delete** faint. Existing stages on
repository flows or remote yards have no ×.

On the same store flows, **Rename** beside the picked stage's name opens a
field over it. Enter or the field's Rename writes at once, as you: the flow
with the stage and every move to it renamed, its stage file copied under the
new name, then each depot's own route for the stage restated for it (`route
add` with all its filters and chain, then `route rm`). What the yard refuses
is said under the field, with the name as you typed it. There it also says why
a name can't be used: a name another stage has, one with more than letters,
digits and dashes, beads still in the stage, a yard-wide route that serves it
(other flows share that route), or a depot of the flow whose other flow has a
stage of that name. Esc or Cancel leaves the name alone. The panel follows the
new name, and **Undo** in the notice writes the flow back and moves the routes
back. The old stage file stays unused after a rename, as the copy does after
Undo. The flow, the routes and the stage file are read right before the write:
where the flow or a route changed since, nothing is renamed and the field says
so (`Not renamed: The routes changed. Check them again.`). Where a step fails
after the flow was written, the notice says which steps were done. Undo is
refused where a moved route was changed or removed since (`Undo failed: The
route in yardr changed.`), and one that stops half way says what is back and
what is not (`Undo failed: The flow is back, but a route could not be put
back: …`).

Where the stage's worker can be changed, **Type** is a way into **Group**. A
press on another type opens the list with that kind's groups alone (agents,
commands or people); **New Group…** then makes a group of that kind, with what
it needs: how its agents run, the people in it, or its command. While a new
group stands there, **Type** says what it will be, and a press changes that.
**Save** then changes the worker as the list always does. Closing the list with
nothing picked, or Esc, puts the stage back as it was. A press on the stage's
own type lists every kind again.

**Discuss** beside the stage file's Edit… opens the yardmaster's conversation
as Ask Yardmaster does and puts a line in its composer that names the stage, its
depot and flow, the stage file's path and who works it, and quotes the lines
you selected in the file. The focus goes to the line, and what you send
carries the Build line of the stage picked.

Where the panel has no **Group** to pick from, a stage's group is
changed by **Served By…** on the drawer's Group tab. Yard-wide routes are edited
under [Yard](#yard) in [Routing](#routing), which lists every depot's as well.

### Saving a line

From v0.26.0 a yard takes a line whole, and then Build writes nothing while
you change it. A stage put in, taken out or renamed, its role, its number, its
pace and its text each stand on the track as you make them, with `New`,
`Renamed` or `Changed` at the stage. One row under the line's name counts them
(`3 changes, not saved`):

- **Undo**, or `cmd+z`, takes the newest one back.
- **Discard** lets go of all of them. **Undo** brings them back.
- **Review…** opens a sheet with every change in it, line by line: the stages
  with their moves, then each text. It also names every other place that
  follows the same line. **Save** there passes the gate that a stage file has
  and writes all of it in one go, or nothing.

This works the same on a yard of this machine and on one at an address, and for
a line that comes from the depot's repository: the save then gives the yard a
line of its own, which stands in front of the repository's. Once it is saved
there is no Undo: change it again, or go back to the repository.

The changes wait while you look at another place or another yard, and are gone
when footplate quits; removing a yard that has some says so first. When the
line changes under them, those that still fit stay, and one that does not goes,
with a line that says why. A save that the yard refuses keeps them all. One
that got no answer may have gone: the line is read again, and the window says
which it was.

A text that you change while nothing else waits is saved from its own review,
as [above](#editing-a-stage-file). With other changes waiting it joins them.

Two things are no part of a line, so they are written beside it. On this
machine a new stage's group and its route are made with the save, and are taken
back if the yard refuses it, but for a new group, which stays; a renamed
stage's routes go to its new name after it. A yard at an address takes neither
from here, so the words for its yardmaster are put in your line once the line
is saved. A stage that a role works needs neither.

Under who works a stage stand three fields of the line itself:

- **Role**: the role that works the stage, from those the depot's lines name
  and those the yard has seats for.
  A stage with a role needs no route.
- **At once**: how many of its beads run at the same time. Empty is no limit of
  its own.
- **Pace**: **Hold** has its beads wait for the conditions of its seats, such as
  how far a provider is used. **Off** runs them whatever those say.

Where the depot has a number or a pace of its own, that one is in force, and a
line under the fields says so. Rules for some of a stage's beads are counted
there and kept as they are.

On a yard from before v0.26.0, Build works as the sections above say: each
change is written at once, with **Undo** in the toast, and a yard at an address
is asked through its yardmaster. Who works a stage by its group, a script's
command, and a line that is made, renamed or deleted on this machine are written
at once on every yard, with **Undo**.

### The yard's line and the repository's

On such a yard, a line that the yard holds and the depot's repository has
otherwise says so under its name: `Differs from the repository`, or `Only in the
yard`. That can stay so for good. Beside it are the ways between the two, none
of which needs a terminal, and which wait while changes are not saved:

- **Apply to the Repository…** lists the files that differ. **Review…** at one
  opens it in the editor with the yard's text, and its Save is a commit of its
  own. The yard's line stays in force. What a `.flow` file has no words for,
  such as a role, is a bead for a builder instead, which **File Bead** files.
- **Take the Repository’s** has every line of the depot that has a file there
  follow that file again. The sheet shows first what that changes.
- **Follow web’s Own Flow**, for a bead type's line that only the yard has:
  those beads follow the depot's own line again.

For a depot that is a plain folder the words say directory, and there is no
Apply.

### Comparing the two sources

A line of the yard's that stands in front of a file in the depot's repository
says **Compare Sources** under its name (`alt+s`). It opens over Build with
the file and its revision, whether the two differ, and each stage whose
instructions differ, line by line: what adopting the repository's would take
out and put in. **Use This Text…** at a stage opens the review of that change,
with the gate every stage file has; nothing is written before its **Save**.

**Adopt Entire Line…** and **Restore Original Line…** put a request for the
yardmaster in its line, for you to read, change and send. For a line that
comes from a repository or a folder the same press names the file and the
revision instead. Esc, `alt+s` or a press outside shuts it.

### A new line

If you're the operator, **New Line…** gives the depot a
line of its own. It stands in the head of the depot's page in Lines, as the
last row of Build's flow picker and in the **File** menu. A pick of a depot
with `no flow` in the depot picker gives that depot its first. The form stands
in the track's place, or on the depot's page over its lines, with a name
(letters, digits and dashes) and what the line starts as: `backlog → new →
merged`, or a copy of any flow in the yard's store, with its stage files. It
says why a name can't be used: a flow of the yard or of a depot's repository
has it already. Esc or Cancel brings the track back, and so does a pick of a
flow. What you had begun in the track or its panel is there again then. A form
you have begun waits while you look at another place.

**Bead type** says whose line it is. Left at `Any type` the new line takes over
from the depot's own, which the form names; where the depot has lines for some
types alone, it is for the beads that follow none. With a type in it, such as
`design`, the beads of that type alone follow the new line, and the others stay
where they are: so a depot gets a second line beside its first.

A depot with no flow has no line to open in Build. Its own page then says **No
Line Yet** with **New Line…** under it, for the same operator, or has the
button in one line over the depot's beads where it has some all the same, and
the form stands on that page. Where no depot has a flow, Lines' All Depots says **No Lines
Yet** the same way, or has the button in one line over the beads that travel
with no flow, and the form stands in All Depots. With more than one depot it
has a **Depot** picker there, and a pick keeps the name you typed.

**Make Line**, or Enter in the name, writes at once, as you: `yardr flow
set`, a `flow set-stage` for each stage file of a copy, then `yardr depot
flow`, which points the depot at the new flow. Build then opens it, where +
and × finish it. The depot's other flows stay as they are, and so do the
routes: a stage with no route in the depot is
served by the yard's default for its name, where there is one. If yardr
refuses, for example because an open bead is in a stage the new line
lacks, the form gives its reason and keeps what you typed, and the new flow is
taken out again. Where the form is out of view the toast says it.

For a yard at an address that takes a line whole, **Make Line** makes the line
from here where the depot, or the bead type, has none of its own yet. The yard
names it, and the form says how (`web.default`, `web.design`). It has no Undo.
Where there is one already, the yardmaster is asked.

**Undo** in the toast, or `cmd+z`, points the depot back at the flow it
followed, or at none, removes the new flow and opens the one that was open
before, or the page the form stood on. The stage files of a copy stay in the
yard's folder, where a later flow of the same name would find them. Nothing is
undone where the depot was pointed at another flow meanwhile, or where someone
changed the new one: it is theirs too by then. A line that the window could
not read as it was made has no Undo.

If you go elsewhere while a line is being made or taken back, you stay there,
and the toast says what came of it.

### Renaming a line

**Rename** beside the line's name in Build opens a field over it. Enter or the
field's Rename writes at once, as you: the line keeps its stages and their
files, every depot that follows it goes with it, and so do the beads on it, each
in the stage it is in. **Undo**, in the toast or `cmd+z`, gives it the old name
back. **Rename…** in the line's ⋯, and **Rename Line…** in the **File** menu,
lead to the same field.

A name has letters, digits, dots, dashes and underscores, starts with a letter
or a digit, and is no other flow's. Where yardr refuses a step, what was done is
put back and the field says why: a line that a bead is pinned to keeps its name,
and so does one that a linked yard's beads arrive on. A line that is kept in the
depot's repository has its name there.

### Deleting a line

**Delete Line** takes a line away. It's in the ⋯ of the line's card on its
depot's page and of its own head, beside **Edit Line**, on a
right press on the card, and in the **File** menu for the line that is open.
**Open in Build** stands over it in the ⋯. Like New Line…, it's there for the
operator.

It goes at once, with **Undo** in the toast, and with `cmd+z` while one of the
depot's pages is open. Undo makes the flow again as it was, stage files
included, and points the depot back at it, unless the depot, or its beads of
that type, follow another line by then.

What becomes of its beads:

- With none on the line, nothing.
- The beads of a line for one **bead type** go on under the depot's own line,
  in the stage they are in. The toast says how many. Where the depot's own line
  lacks a stage that one of them is in, the line stays, and the toast names the
  stage: move those beads on first.
- Those of the depot's own line would be left with no line at all, so it can go
  only when it is empty.

Where another depot, or another type, follows the same flow, the entry reads
**Remove from This Depot**: this one follows it no more, and the flow stays for
the others. The **File** menu's Delete Line does the same there. A flow that a bead is pinned to stays in the yard too, as yardr
tells, and the depot follows it no more. A line that is kept in the depot's
repository is changed there, not here. To take a whole depot off the yard, see
[Depots](#depots).

### Lines on another machine

A yard on another machine takes two of these changes from here: a group's
**Model** and its **# Agents**. **Save** writes them at once, with **Undo**, as
it does for a yard on this machine. The harness stands as a word.

From v0.26.0 it takes the line itself as well: stages, roles, numbers, texts and
a first line for a depot or a bead type, by [one save](#saving-a-line).

The others it takes from its own machine alone. The forms are the same, and
their button reads **Ask Yardmaster**: who works a stage by its group, a
script's command, and a line renamed or deleted; on a yard from before v0.26.0
a stage added, renamed or removed and a line made as well. It puts the
request in the yardmaster's line in whole words, under what is typed there
already, and sends nothing. Read it, add to it and send it; the track shows the
change once the yardmaster has made it. A new line can start as a copy of any
flow that one of the yard's depots follows. Esc and Cancel ask for nothing.

## Pages

A page is what an agent published for you with `yardr page publish`: a page of
HTML, with the images and files beside it, that the yard keeps as versions.
**Pages**, the last tile at the rail's top, has the ones published for you,
newest first, and `cmd+shift+p` opens it too; `esc` or the key again goes back
to what was open. While it stands it follows the yard: a new page, a new
version and an answer to a comment show by themselves, and the version you are
reading stays. A list, a page or a file that could not be read says so, with
**Try Again** or **Reload**. Each row is a page's title over who published it,
`shared` where the yard's users can read it, and its day; the time is under
the pointer. The first is shown beside the list, and a press on another shows
that one; `up` and `down` walk the list, opening each page as they reach it
and stopping at either end. With no page the pane says "No Pages Yet" and how
an agent publishes one. A window that reaches its yard through the edge lists
and reads pages as one on the yard's machine does.

Where the window can draw a page (below), it stands in the pane itself. Where
it cannot, the pane has what surrounds it: whom the page is for, `shared`
where it is, and the bead that published it, which opens on the yard's web
view; then **Versions**, a row for each, newest first, the one open with its
words, its page with **Open in Browser**, its images drawn as a note's are,
and its other files with the Open and Save of a note's file, and Play on an
MP4 ([Files](yards.md#what-it-talks-to)). A press opens
another version, and `alt+up` and `alt+down` walk to the newer and the older
one, stopping at either end.

Either way the comments stand under it, oldest first, and a box to write one
in: Enter or **Comment** sends it as a note on the page, with no files, which
the yard takes to whoever published it. What you type there is kept with its
page while you look at another, or have another yard open. What the yard
refuses stays in that page's box, with its words under it, and where you have
gone on the notice says it, for a yard you left once you are back there.

Where the version shown is a deck or a board, **Comment on** stands over the
note box: the whole page, or one of its slides or frames by its first heading
(its id where it has none). A file with more than the yard lists says so
beside it ("First 200 of 205"). The choice goes back to the whole page once the
comment is sent, and on another version; a refused comment keeps it, and so
does a page you leave and come back to. A comment
made on a slide or a frame says where under who wrote it, "On B: two steps,
version 3", and says the same after later versions.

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

- **The head**: the title, and at its right the versions, `v1` to `vN`, the
  one shown picked, where there is more than one. It holds the newest six, and
  fewer where the pane is narrow; **Older…** opens every version in the foot.
  `[` and `]` show the version before and after. Where the yard gives the
  page's host under the edge, which it gives its operator alone, **Open in
  Browser** (`cmd+o`) stands last and opens the page there; a reader it is
  shared with has neither the button nor the key.
- **The page**, filling the pane between head and foot: `Reading the page…`
  while its bytes are read, and a version with no page says so there. Another
  version, or another page, is drawn afresh: nothing carries from one to the
  next.
- **The foot**: **Comments 3** and the version's words and files (**Note and
  Files 2**), each folded to its name and opening upward as the page shrinks
  (`c` and `f`); at their right whom the page is for, `shared` and the bead it
  came from; and the box to comment in, always shown.

The page stands over whatever the window would draw in its place, so it is
hidden, not unloaded, while anything stands over it (the keyboard shortcuts, a
menu, a picture full size, the switcher, the provider usage, About or
Feedback) or another place is open, and shows again after. A press in the page
gives it the keyboard; a press anywhere outside it gives the keyboard back to
the window.

A page never leaves the window by itself: whatever starts it, a page's move to
another address is refused. Where that address is a web or mail address
(`https:`, `http:`, `mailto:`), a line under the head says "This page wants to
open <the whole address>" with **Dismiss** (`x`) and **Open Address** (`o`),
which opens it in the browser. Open Address takes no press until the address
has stood a second, so that a page cannot change it under a press meant for
the one before; a later request replaces the line and stands its own second.
That press, and nothing else, hands the address to the browser. Where WebKit
ends the page (one that ran away, or a crash), "The page stopped." stands in
its place with **Reload** (`r`), which draws it again.

### A page drawn in the window, on Windows

On [Windows](windows.md) the same pane draws the page in the Microsoft Edge
WebView2 Runtime, held to the same cage. Only `158.0.4370.61` is on the list
of proved versions. Even a patch update takes the page back to the browser
until the new version is proved and listed.

### A page drawn in the window, on Linux

On Linux whose WPE WebKit build is on Linux's list (below), or has passed
footplate's own check on this machine (below), and once WebKit has shown, in a
check footplate runs once as it starts, that it can start its sandbox, the
same pane draws the page, held to the same cage (design footplate-fpfs). Its
head, its asked line with its one-second hold, its foot and "The page
stopped." with **Reload** are the Mac's. What differs is how it is drawn:
WebKit paints the page into memory on a thread of footplate's own, and the
window draws each frame as a picture in the pane, at the window's scale (a
fractional one too). WebKit paints the next frame only once the window drew
the last, so a page paints no faster than the window draws. A page that asks
for the reader's colour scheme is told the window's look, light or dark (a
Mac's web view tells it the system's appearance instead).

Because the page is a picture the window draws, nothing hides it: the
shortcuts, a menu or About draws over it as over the rest of the window.
WebKit stops painting it only while another place is open, the page stopped,
or the platform hides the window. A hidden window unmaps the page when its
visibility changes; frames are not acknowledged while it is away, and painting
resumes when the window returns.

What you do in the page goes to it:

- **The pointer and the wheel** over the page, at the page's own
  coordinates: a press, its release and a drag begun in the page (wherever
  the release falls), a double-click as one, and the wheel in pixels or in
  notches. The pointer takes the page's shape (a hand over a link, the text
  cursor over text), the arrow where the window has no such shape.
- **The keys**, once a press in the page gave it them: each key as the
  system's key (its keysym), and a key that types a letter, accented or
  composed (`é` from the compose key), as that letter. The window's keys
  that answer everywhere still answer first: `ctrl+shift+p` leaves Pages with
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

Where the yard's web view is not running, the row of a page or a file says so,
and on the yard's own machine **Start** starts it, as you. A yard at an address
has it started on its own machine.

Where the pane cannot draw the page, **Open in Browser** at the version's page
hands it to the browser for the yard's operator. On a Mac whose WebKit build
is not on its list, a sentence under it says so: "This Mac's WebKit (<build>)
has not yet been checked to keep a page off the network, so the page opens in
your browser. A footplate update may add it.". On Windows the sentence names
the WebView2 runtime ("This computer's WebView2 (<version>) has not yet been
checked…"), or, where the computer has none, says "This computer has no
Microsoft Edge WebView2 Runtime to draw a page in, so the page opens in your
browser.": footplate installs none. On Linux footplate looks for the system's
own WPE WebKit (Arch's `wpewebkit`, an optional dependency of its AUR
packages) as it starts, loads it without linking it, and names its build by a
hash of the files that hold a page off the network; footplate's log keeps a
line of what it found (the version, whether WPEPlatform is there, the system,
the sandbox and the hash). Two builds are on Linux's list (Arch's on x86_64
and Debian sid's on aarch64, each named by its packages), and where the page
does not draw, the sentence says which of these holds, the first that does:

| Where | The sentence |
|---|---|
| No WPE WebKit | "This system has no WPE WebKit, so the page opens in your browser." |
| WPE WebKit without WPEPlatform (Debian 13's 2.48.3) | "This system's WPE WebKit (<version>) is too old to draw a page here, so the page opens in your browser." |
| `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` set where footplate runs | "WebKit's sandbox is turned off where footplate runs, so the page opens in your browser." |
| `WEBKIT_INSPECTOR_SERVER` or `WEBKIT_INSPECTOR_HTTP_SERVER` set where footplate runs | "WebKit's remote inspector is turned on where footplate runs, so the page opens in your browser." |
| WebKit's sandbox could not start | "WebKit could not start its sandbox on this system, so the page opens in your browser." |
| A build whose files could not all be read | "This system's WebKit build (WPE <version>) has not yet been checked to keep a page off the network, so the page opens in your browser. A footplate update may add it." |
| A build not on the list, while footplate checks it | "footplate is checking that this system's WebKit build (WPE <version>) keeps a page off the network; until it has, the page opens in your browser." |
| The check cannot run here | "footplate could not check this system's WebKit build (WPE <version>): <why>, so the page opens in your browser.", where why is one of: "the kernel allows no user namespace (kernel.unprivileged_userns_clone or user.max_user_namespaces is 0)", "AppArmor gives footplate no user namespace it can use (kernel.apparmor_restrict_unprivileged_userns is 1)" (Ubuntu 24.04 and later), "this system has no /dev/net/tun", "/dev/net/tun is not open to you", "the computer needs a restart to finish a system update" (the update replaced the running kernel's modules, `tun` among them), "the check needs a C compiler (cc), and none answered", "the check needs WPE WebKit's headers (wpe-platform-2.0), and pkg-config could not confirm them" |
| The check ran and did not pass | "This system's WebKit build (WPE <version>) did not pass footplate's check to keep a page off the network (<the check's first failing line>), so the page opens in your browser." |

The sentence stands over Open also for a page with an address of its own, in
any window, and Open goes to that address.

**footplate's own check.** Arch updates its packages as they come, and a new
`wpewebkit`, `libsoup3`, `glib2`, `bubblewrap` or `xdg-dbus-proxy` build is a
build the list does not name. Where the build is neither on the list nor
already passed here, footplate runs the page cage's proof on it itself, once a
run, in a process of its own (`footplate --page-proof`), as it starts: the
same proof, fixture, counts and layout check that
`scripts/test-page-cage-linux.sh` runs (docs/building.md), in a user, network
and mount namespace of its own whose every route ends at a counter. It takes
about a minute; until it ends, the pane says the build is being checked and
Open in Browser stands, and the log says how it ended. Where the build passed
here before, the log says that instead, and no check runs. It needs what the
proof needs: unprivileged user namespaces, `/dev/net/tun` open to you, a C
compiler and WPE's headers (Arch's `wpewebkit` has them; Debian's are
`libwpewebkit-2.0-dev`). A check that cannot run or does not pass is said in
the pane and in footplate's log, and nothing of it is kept: the next run of
footplate checks again.

A pass is kept in `proved-wpe` in footplate's state folder
(`$XDG_STATE_HOME/footplate`, else `~/.local/state/footplate`, beside the
log), one line for each build: the format (`wpe1`), the build's hash, the hash
of the check that passed (its fixture, its layout check, its code, the code of
the cage it checks and footplate's version), the day, the link's residue at
its listeners and at the dead proxy, and the packages. From then on the page
draws on that build with no check, until footplate's version or the check
changes, when it checks again. A line that does not parse counts for nothing.
The kept pass is a cache, not a wall: a page cannot write it, having no file
access in the cage, but anything already running as you could. To take passes
back, remove `proved-wpe` from that state folder, or remove the build's line
in it; the next run checks the build again. With the default folder, remove it
with `rm ~/.local/state/footplate/proved-wpe`.

A window that is not the yard's operator's has no way to a page with no address
of its own in a browser
there, so its sentence says that the page cannot be shown here until a
footplate update adds that build or runtime, or until the check passes while
footplate checks it (or, where neither would, that it cannot be shown here),
and no button stands.

The button hands the browser the page on the yard's web view
(`<view>/blobs/<hash>`), and only where the view acts as you: the window reads
the view's `/health` as the list opens, and its `view.as` (the user `yardr web
serve --as` started the view as) must be your own user. The view serves a page
to that user alone, so the window opens none for another, and makes no token
and no signed address. Where the view acts as another user, the button is grey
with "Open this as <user> in the yard's view"; where it acts as none (a view
of logins, one started without `--as`, or no view at all), with "Start the
view with yardr web serve --as <you> to open pages". Where it opens, the line
under it says "The first time, open the address yardr web serve printed.": a
browser that has never had the view's cookie is answered a missing page, and
that address gives it the cookie. On the yard's own machine a button does each
of these: **Start** where no view runs, and **Let This Browser In** (`yardr web
open`), which opens the view in the browser as you. Where this window has no address for the
yard's web view, **Set Web Address…** opens [Connection](#connection), where
it is set.

Where the page is a deck (it declares so itself), its row says "Deck" before
its size, or in the name's place where the file has none, and **Present**
stands after **Open in Browser**: it opens the same address at the deck's
first slide (`#s1`), and is grey whenever that is.

A page the yard does not list for you is not shown, and one opened by its id
that is not yours to read says "This page is missing.". Share, unshare and
erase are the command line's (`yardr page`), not the window's.

## Yard

**Yard**, at the rail's foot over Settings, is the open yard's own place: what
runs its agents, who may reach it, and how this machine does. It opens with
`cmd+shift+y` too, on the entry last shown while the window runs (Providers
the first time), and `esc`, the key again or any other tile leaves it, with
what was open before as it was. The entry is one choice for the window and not
one for each yard: open another yard while Agent Groups shows, and you are on
that yard's Agent Groups, as Work stays Work. Where the other yard has no such
entry, its first one shows, and the one you chose is back in a yard that has it.

Under the yard's name one row says how the yard stands (`Running`, `Stopped`,
`Not answering`, `Not reached`, `Not paired`), with `You are not its operator`
under it where you are not, and what answers it at its right: **Stop…** and
**Start** for a yard of this machine, **Try Now** for one that is away, **Pair
Device…** for one this device is not paired with. Stop… names the agents in
the middle of something before it stops them ([Starting and stopping the
yard](yards.md#starting-and-stopping-the-yard)).

The list has the entries in three groups, each with what it holds under its
name once the yard has answered (`5 in use, 2 need you`, `11 groups, 4
paused`, `Show Me, shell cards off`). An entry stands only where the window
has something to show in it:

| Group | Entries | Stands |
|---|---|---|
| **Agents** | Providers, Agent Groups, Routing | for the operator, while the yard answers or reconnects |
| | Agents & You | always |
| **People & Access** | Teammates, Grants | for the operator, while the yard answers or reconnects |
| | Pair a Phone | for the operator on the yard's own machine, while the yard answers or reconnects |
| **This Yard** | Depots | for the operator, while the yard answers or reconnects |
| | Connection | always |
| | Telemetry | for the operator, while the yard answers or reconnects, where it serves the switch to this window |
| | Start at Login | on a yard of this machine, where the system has a service manager; never on Windows |

A dot on the tile and at **Providers** says that something needs you: a
sign-in that was lost, a usage window that is used up, or a harness in use
whose agent could not list its models. The tile says how many under the
pointer. A dot at **People & Access**, and on the tile, says a phone is being
paired. A group you paused is no such thing: it says `Paused` in its row and
asks nothing. Both dots follow the yard with the view shut too.

`tab` and `shift+tab` go to the next or the previous entry. On Providers,
Agent Groups, Routing and Depots they walk the rows first. A press on a row there
chooses it, and the keys and the **Yard** menu act on the row chosen. A right
press on the row, its ⋯ and `.` open the same menu.

What was read stands while the yard is asked again, with "Asking the yard"
over it. A read that fails says so in plain words and leaves what was there. A
panel with a change in it waits for you while you look at another page or
leave the view. What its save comes to meanwhile is said in a notice and takes
no keys from what you are at; a refusal stands in the panel too. Where the
yard no longer has its group or its route the panel goes, and a notice says
that your change was not saved. A yard too old for a page says which yardr it
needs.

### Providers

What the yard's agents run on: a row for each provider that a group or a crew
member uses, under **Provider**, **Usage**, **Harness** and **Used By**. A
provider is named by its maker (Anthropic for `claude`), with the kind of
account its plan is under the name (`Max 20x`, `Team`; the plan as the
provider sends it is under the pointer), and one that several harnesses reach
is one row.

- The mark is green where any harness of the row is on, a ring where all are
  off, a red triangle where a sign-in was lost, a limit is used up or over its
  pace, or your last act on it failed, and a dot in the accent where it works
  and only a harness's list of models is missing. What needs you stands under
  the row, whole, with the button that mends it: `Claude Code sign-in lost 2h
  ago` with **Sign In Again…**, `5h used up until 16:07`, or a harness that
  listed no models with **Try Again**, which asks every agent once more.
- **Usage** has a bar for each window the provider tells of, with a tick where
  the yard would have it by now, and the percent. Past the tick the plan says
  `over pace`. The reset is under the pointer (`weekly: resets 4 Dec 01:53`).
  Where there is no window it says why: `Usage not read`, `No limits known`,
  or `No source of this yard reads Muse Code's limits`.
- A provider that was read under several logins has a block for each, under its
  name and its plan: `The yard's login`, or `A group's own login (reviewers)`
  with the groups that work on it. Where the yard has told of several and not
  whose they are, the first letters of the yard's key for each tell them apart.
- Numbers that are not new say so under their bars: `As of 3h ago` once the
  provider was asked more than a quarter of an hour ago, and `Kept, as of 3h
  ago, newer read failed: …` where they stand only because a newer read failed,
  drawn fainter then: the end of the yard's words, which are whole under the
  pointer. Numbers known from the yard's record alone say when they last
  changed under the pointer on the provider's name.
- **Harness** names the programs that reach the provider, with their models
  under the pointer.
- **Used By** counts the groups, and those paused.

The switch (`space`) turns the harness off or on at once: the yard pauses all
of its groups, or gives each its earlier limit back. A second press is the way
back. A row of several harnesses has no switch; its menu turns each off or on.

The ⋯ menu has:

- **Show Groups** (`g`): Agent Groups, at the first of the provider's groups.
- **Refresh Limits** (`cmd+r`): asks the provider for its plan and windows
  again.
- **Sign In Again…**, whatever the yard believes of the sign-in; **Open in
  Decide** while its card is open.
- **Remove Kimi's Sign-In…** (`cmd+backspace`), in red, where the harness is
  signed in and off. It asks first: "Remove Kimi's sign-in from the yard? This
  deletes its key and signs it out. It cannot be undone."

**Not in Use** has a row for each harness the yard can bring in and does not
run, with how far it is (`Not installed, the yard can install it on this
machine`, `Installed, not signed in`) and its next step, **Install…** or
**Sign In…**. The ones this yard cannot bring in are named in a line under it.

Install and each sign-in file a card, which opens in Decide as soon as the
yard has it. While a step's card is open its button reads **Open in Decide**.
A step the yard refused is said at its row in the yard's words (`Codex stayed
on`), with the sign-in or install it needs first where that is the reason.

### Agent Groups

What works the yard's stages: a row for each group that agents run in, under
**Name**, **Harness**, **Model** and **Prompt**, then **Crew**, the crew
members with their harness and model. A person's group, a script's and another
yard's are not listed here. `harness default` stands where a group names no
model, and the prompt's whole path is under the pointer.

The switch (`space`) pauses a group, which then takes no bead, or resumes it
at once. How many of its agents run at once is under the pointer (`3 at once`;
`paused · 2 at once when on`). Where the yard refuses, the switch goes back,
the row says `Still paused` or `Still running` in red, and what the yard said
stands at the switch, with the sign-in or install the harness needs where that
is the reason. A press whose answer was lost says `May not have changed`, and
the groups are read again.

**New Group…** (`n`), in the head and in the **Yard** menu, makes one: a name,
and the rows [Build's](#build) has for a group of agents, filled in, with no
prompt until you pick one. It takes beads once a stage is given to it, in Build
or on [Routing](#routing). A name another group has is refused, since yardr
would put the new one in its place. It is made by the `yardr` of the yard's
home, so on the yard's own machine alone. For a yard at an address the button
is **Ask Yardmaster…**, which puts the request in its line for you to finish
and send.

**Edit…** (Enter, a double click, or the ⋯ menu) floats a panel under the row:

- **Model**: the models the harness's agent lists, or `harness default`.
- **Effort**: the levels the harness has. One that takes none says so, and one
  whose levels the window does not know has a field.
- **# Agents**: how many run at once, one or more.
- **Login**: `the yard's own`, or one of the yard's users.
- **Prompt**: its file, with **Edit Prompt…**.

The panel's foot lists each change as it was and as it will be. Where more
than the effort or the number of agents changes it says `code: changes what
each session the group starts runs`. **Save** writes at once, with no card.
Where the group changed since it was read, the yard refuses and the panel
stays open with its words. After a save the notice's **Undo**, or `cmd+z`,
writes the settings back as they were, once.

**Copy Command** (`cmd+c`) copies `yardr group show <name>`.

**Edit Prompt…** opens the group's prompt in the editor [a
prompt](#editing-a-prompt) has everywhere, in a sheet over the page under its
head. A prompt is read through a depot's line, so the window reads the line of
a depot whose routes name the group (its own first, then any other where a
yard default names it), and the sheet's head says which: `as yardr reads it`.
Until that line has answered the sheet says `Reading the prompt…`. A group no
route names has no line that reads its prompt, and a prompt no card can carry
says why; either is said in a notice and nothing opens.

While the sheet stands the yardmaster's conversation has the list's place,
where the window has the room for it and the yard has a yardmaster, as it
stands beside [Build](#build): what is written there is mailed from `Agent
Groups` and the depot. A card in it is answered there, and `esc` leaves the card
for that line. **Discuss** in the sheet's head puts `About the prompt
of the group builders (roles/builder.md), as yardr reads it:` in that line,
with the focus.

A save says what it did in a notice, on whatever page you are by then, and the
sheet and the conversation give way to the page and its list. `esc` shuts a
sheet with nothing typed in it and keeps one with text, which **Cancel**
drops. With text typed you can leave the page or the view: the sheet stands
again, with the text, when you are back. After another yard **Edit Prompt…**
on the group brings it back. Opened from the group's Edit panel, it gives the
panel back as it shuts, with what was changed there.

### Routing

Who works each stage of every line. A route that serves a seat, which names a
role and no stage, is neither drawn nor counted here. A route is a rule of the
yard: it names a
stage, the beads it takes and the groups they go to. **Yard-wide** routes serve
every depot that has none of its own with the same filters; a depot's own serve
that depot alone. The entry counts all of them: `74 routes · 8 depots · 9
lines`.

Under the entry the list has the stages of the yard-wide routes under
**Yard-Wide**, where the yard has some, then **Depots**, each with how many
routes are its own. `tab`, `up` and `down` walk what is on the page.

**A depot** has a table for each of its lines, with its stages in the line's
order. A stage says:

- **Goes To**: who takes a plain task of the operator's there, a bead that asks
  for nothing special. Its groups stand left to right, each tried where the one
  before did not take the bead, with its condition (`while Weekly<80`), what
  the yard says of it now (`Takes now`, `Held · machine load 82%`, `Paused`,
  `Used up until 16:07`, `Not known now`) and what it is: the harness and the
  model, `people: jo, sam`, `a script`, or another yard. A chain that ends in a
  wait says `Waits`.
- **Route**: `This depot's own` or `Yard-wide`; whose beads it takes
  (`Everyone's beads`, `Only the operator's beads`, `Only sam's beads`); and
  `In place of the yard-wide one` where a yard-wide route with the same filters
  stands behind it, which says so on its own page too.
- `2 More Routes` where the stage has more. A press lists them all in the order
  the yard tries them, each with what it takes.

`No route: beads wait here`, in red, is a stage that nobody works; the last
stage of a line says `Ends the line`. `No route takes the operator's plain
tasks` is a stage that serves only some beads: its routes say which. A route at
a stage that none of the depot's lines has stands under **Outside the Lines**.

A press on a stage, or Enter, opens it in [Lines](#lines), with its
[drawer](#a-depots-line) beside the line. The arrow at the drawer's head, or
`esc`, leads back to where you were in Routing. The ⋯ menu has **Open Stage**,
**Show Group** (`g`) and **Copy Command** (`cmd+c`, `yardr route list --depot
<depot>`). A depot's own route is not changed here but on the drawer's Group tab
([Choosing what serves a stage](#choosing-what-serves-a-stage)) or in
[Build](#build).

**A stage under Yard-Wide** has its routes as one table, in the order the yard
tries them. **Takes** is what each takes (`P0 beads`, `Label claude`, `Type
task`, or `A plain task`) and whose beads. **Goes To** is as above. The mark in
the list, and the head in words, say what becomes of a plain task there: it is
taken (green), waits, or cannot be told. Under the pointer stand a group's
condition as typed and the yard's reason. Here **Copy Command** copies `yardr
route list`, and the ⋯ menu also has **Edit Links…** (Enter, or a double click)
and, in red, **Delete Route…** (`cmd+backspace`).

- **Edit Links…** floats a panel with a line for each group: **First** and
  **Then**, the group, its condition (`Always` where it has none) and × to
  take it out. **If none** says what becomes of a bead that no group takes:
  **Wait**, or **Next Route**. **Add Link** adds a group before that. What a
  route takes is not changed here: delete the route and make a new one. One
  route is edited at a time: while a panel holds a change, **Edit Links…** on
  another route and **New Route…** go back to it, and it says `Finish or
  cancel this edit first`.
- **New Route…** (`n`), in the head, floats the same panel with **Type**,
  **Label** and **Priority** over it, each empty for any. A priority of 1
  takes P0 and P1.
- **Delete Route…** asks first, naming the route by what it takes: "Delete the
  route that takes P0 beads? Beads it takes go to the next route that
  matches."

Each is written at once, with no card, and held to the route as it was read:
where it changed since, the yard refuses and its words stand in the panel, or
at the row. The notice's **Undo**, or `cmd+z`, puts the last one back, once.

What the page cannot show it says, each in its own way: `Asking the yard`; that
the read failed, with the yard's words, **Try Again** and what was read before;
**No Routes**, only where the yard has none at all, with who sets them; that the
yard is too old to say; and that a yard tells its routes to its operator alone.
A yard that does not say who takes a plain task leaves that out, and the routes
stand without it. Another yard opens on Routing too, on the depot and the stage
of the same name where it has them.

### Agents & You

**Working style** is how much the yard's agents explain and ask: **Guide Me**,
**Show Me**, **Work with Me** or **Just Report**, with what the one picked
means under it. It is saved as you pick it. **About you** is one line that
every agent of the yard knows about you, saved with Enter or as you leave the
field; `esc` leaves the view and saves nothing. Both hold for the next session
of each agent. They are read and saved by the yardr on the yard's machine, so
on a yard at an address, and for a window that is not the operator's, the page
says who sets them and changes nothing.

Under them, for the operator while the yard answers, are the yard's three
switches, each with what it does under its name:

- **Shell cards** is whether the yardmaster may ask you to run a shell command
  on the yard's machine.
- **General cards** is whether it may ask you to run a `yardr` command that has
  no card of its own. For both you see the whole command before you approve it,
  and the yard cannot check what it does.
- **Upgrade notices** is whether the yard mails you when a new release of yardr
  is out. It installs nothing.

Turning Shell cards or General cards on asks first, in the same words; turning
either off, and Upgrade notices either way, does not. What the yard refused
stands under the switch in its words. A switch nobody has set on a yard of this
machine stands at the yard's default: Shell cards off, General cards on,
Upgrade notices off. On a yard at an address a switch works where the yard
tells how it stands. One that does not tell General cards or Upgrade notices is
from before them and has no row for them; Shell cards keeps its row there and
says where it is changed. A yard from before the switches says the command to
run on its machine.

### Teammates

Everyone with a name on the yard: their role, the address they sign in with at
the edge, where they stand there in the yard's words (`paired`, `invited, no
mail sent: they may have an account already`), their devices with their last
use, and who invited them and when. The head counts them (`4 people, 2
paired`).

**Invite…** (`n`) floats a form: **Name**, **Address**, **Role** (Member or
Operator) and, for a member, **Crew Talk**, whether they may write to the
crew. Under them stand the invitation card's own sentences for what is typed,
as the yard answers them, or its refusal (a name taken, an address already
used). **Review…** files the card and opens it in Decide, where you approve
it. `esc`, **Cancel** or a press outside files nothing.

**Remove…**, on every row with an address but your own, files a card in
Decide. They stay until you approve it.

### Grants

What the yard's agents may call outside it: a row for each call and its
source, who it is given to (a crew member or a group, and as whom), when it
was granted and by whom, and what makes it weighty. A call the yard serves no
kind for counts as an update, which is weighty. **Take Back…** at a row asks
once more and then takes the call back at once, as you. For a yard at an address
it puts the request in the yardmaster's line, for you to send. Under each stands
the `yardr source revoke` command that does the same, with a button to copy it.
A list that could not be read says so, with why, and
not that there are none; the rows read before stay, and it is read again by
itself. A hosted yard serves the list on its own machine alone, and the page
says so with the command that reads it there.

### Pair a Phone

Adds a phone of yours to the yard, as `yardr user device pair` does in a
terminal. Name the phone and press **Show Code** (Enter): a QR code to scan
and a code to type, good for 10 minutes, with how long is left. **End
Pairing** takes the code back. While it stands open the entry says `Open for
iphone`, and you can go elsewhere in the window meanwhile.

Its foot says how the phone reaches the yard once that is connected to an edge
(`Connected to my.yardr.dev as jo/airy`): from any network. Where the window
cannot tell whether the yard is connected, the foot says why.

While the yard is not connected to an edge, no phone could scan its code, and
Pair a Phone opens **Use It From Your Phone** instead, the pane
[setup](yards.md#setting-up-a-yard-here) ends in. Its parts stand in order, and
a finished one is one line:

- An account at my.yardr.dev: **Make a Free Account** opens its sign-up page,
  and **I Have One** folds the part.
- Connect this yard: the terminal's `yardr edge connect https://my.yardr.dev`
  in the window. **Connect** asks the edge for a code and opens my.yardr.dev,
  where you sign in, enter the code and approve the yard; it never starts by
  itself. While it waits, the page shows the code with a button to copy it and
  the minutes it is good for, the edge's key, to compare with the one at
  yardr.dev/edge, and the yard's own. **Open my.yardr.dev** opens the page
  again. **Stop**, `esc`, another page and another yard each end the wait, and
  the yard is as it was. A connect that fails says why in yardr's words, with
  **Try Again**. Disconnecting, another edge and another name for the yard
  there are the terminal's.
- footplate on your phone: the App Store's and Google Play's page, each as a QR
  and a link. The QRs fold while a pairing is open.
- Pair your phone: the pairing above, once the yard is connected.
- Start at login: **Start with This Computer**, where the yard does not yet and
  the system can.

Enter presses the filled button, `h` says what you have already (the account,
then the app), `i` goes to the phone's name and `s` starts the yard at login.
**Not Now**, and `esc` once nothing waits, go to the yardmaster's conversation;
nothing is kept of it, and Pair a Phone opens the pane again. A yard with an
address of its own, which is a `hook_addr` off loopback, has the pairing alone,
connected or not. A `hook_public_url` is none: a proxy in front of the hooks
need not let a phone through.

### Depots

The folders and repositories the yard's work is done in: a row for each, with
its **Folder**, its **Base** (the branch work starts from; a plain folder has
none) and the **Flow** its beads follow: one of the yard's by its name, or
`The Repository’s Own`. A flow that is for one type of bead alone is not told
here but in Lines. The arrows walk the rows, and a double click, `enter` or
**Edit…** in the ⋯ menu opens one.

- **Add Depot…** (`n`), in the head and in the **Yard** menu, asks in a dialog.
  **On This Machine** takes a folder, typed or chosen, and offers its name and,
  for a repository, the branch it has checked out. **Clone a Repository** takes
  an address; the clone goes into the yard's own `depots` folder and starts
  from its default branch. **Test** is the command that checks the work, and
  may be left empty. **Worked By** gives the depot the yard's standard flow and
  agents of its own on that harness, as [setting a yard
  up](yards.md#setting-up-a-yard-here) does; with **Nobody Yet** it is only
  listed, until it gets a flow ([Build](#build)). Nothing is written in your
  folder. A clone may take a while: the dialog can be closed meanwhile, and a
  notice says what came of it.
- **Edit…** changes the folder, the base, the test and the flow. The name
  stays, since the depot's beads and routes go by it. A depot that was changed
  elsewhere since you opened it is not written over. The notice's **Undo**, or
  `cmd+z` on the page, puts the last save back once.
- **Show in Lines** opens the depot's flows.
- **Remove…** (`cmd+backspace`) asks first and says what goes with the depot:
  its routes. Its files stay where they are, a clone's too. The yard refuses
  while open beads or running sessions are in the depot, and the row says so.

A yard at an address lists its depots and changes none from here, since that is
done with the `yardr` on its own machine. **Ask Yardmaster…** opens its
conversation with the request begun in the line, for you to finish and send;
what it proposes comes back as a card in [Decide](#decide).

### Connection

Where this machine reaches the yard's pages. Both are kept on this machine,
with this yard, and saved with Enter or as you leave the field; `esc` leaves
the view and saves nothing. **Use Default** goes back to the usual one, which
an empty field shows as its hint. `In effect:` under the field says the
address used while something else is typed, or that there is none. An address
that could not be kept says so under them.

- **Web view** is where a note's pages open. A yard behind the edge takes its
  browser address, `https://my.yardr.dev/y/<name>/` (the edge's root is the
  account's own yard), and every link of the yard is made under it
  (`https://my.yardr.dev/y/<name>/blobs/<hash>`). It takes no query. A yard on
  this machine that sits behind the edge has a web view that wants the edge's
  token, which a browser opening its own address does not have: until the
  browser address is saved here, a page in a mail or a note says that the web
  view is behind a login and has **Set Web Address…**, which comes here, in
  the place of its Open. So does a page of a yard with no web view set. A far
  host's login is the browser's own to pass.
- **Run base** is where a note's live pages run: the web view's host, unless
  another is set.

A window of the one yard that `FOOTPLATE_YARD` names keeps neither, and says
so.

### Telemetry

The yard's telemetry switch, off until you turn it on, with what is sent and
to whom beside it. While it is on, **Install ID** has the yard's id with
**Copy**, and **Next request** the whole of what is sent next, with how to
have the yard's data deleted. Where the yard takes no change from this window,
the page says the switch is changed in the yard's web view, and **Open** goes
there.

### Start at Login

Whether the yard of this machine, and herdr's server with it, starts when you
log in: one switch, off and on. herdr's service is one for every yard on the
machine, so it stays when you turn the switch off. Where the yard is stopped,
turning it on starts it at once too, which the line under the switch says
first ([Starting and stopping the
yard](yards.md#starting-and-stopping-the-yard)). What the switch came to is
said in a notice, or under the switch where the window has not read the yard,
until you press it again or open another yard. A yard that did not start with
it is said in the notice too, or beside **Start** where the window has not
read the yard: in yardr's words, or where yardr names nothing as `The yard did
not start, and yardr did not say why.` Once the yard answers that is taken
off, and what the login service was refused stays.

### What the view asks the yard

`Providers` runs the yard's agents, for up to 20 seconds, so it is read only
when the window becomes the operator's, when the yard is read whole, and when
the view opens. `ProviderStatus` (the plans, the windows, what is paused and
which sign-ins are lost), `Groups` and `Routes` come from the yard's store:
they are read with it, and again on each event that changes them, so that the
page and the dots follow the yard. A burst of events reads once, and once more
when that read is back. Choosing an entry asks nothing, but the pages of
People & Access, which are read again as each comes to show.

## Settings

**Settings**, the gear at the rail's foot (`cmd+,`), opens on the section you
chose last: the sections in the list, the one chosen in the pane. `esc`, the
key again or any other tile leaves them. A change is drawn at once and kept
for the next start.

- **General**: **Show key hints**, which draws keys on the buttons and a line
  of them under the pane ([The menus and the keys](#the-menus-and-the-keys));
  **Menu bar item**, on Linux **Tray item**, with what closing the window then
  does ([Closing the window](#closing-the-window)), and **Icon style** for it:
  Auto, Light or Dark; **Keyboard shortcuts**, whose **Show** opens the sheet
  of them; **Send feedback** ([Feedback](#feedback)); **About footplate**
  ([About](#about)); and **Settings file**, where they are kept, with **Show
  in Finder** (**Show in Folder** elsewhere).
- **Appearance**: Auto, Light or Dark. Auto is the desktop's look, and follows
  it when it changes while the window is open (`cmd+shift+l` picks the next).
  **Text size** is 11 to 20 pixels, a pixel a step; 14 is the usual size, and
  **Reset** goes back to it. Everything that goes with the text goes with it.
- **Notifications**: what the system tells of, which
  [Notifications](#notifications) has.
- **Yards**: the yards the window keeps, a row for each with its name, whether
  this device is paired with it (`Paired`, `Sealed to this yard`, `Not
  paired`; a yard of this machine needs none), how it is reached and, where
  something does, what waits in it, with **Open** and a ⋯ menu: **Pair
  Again…** for a yard at an address (**Pair Device…** where this device has no
  token of it), **Sign In Again…** for a hosted one, **Rename…** and, last and
  in red, **Remove…**. The first two open [their dialog](#adding-a-yard), and
  a new name is typed in the row itself, where `esc` gives it up and leaves
  the settings open. A yard you are a member of has its pairing in the row and
  not in the menu. Remove… asks first, at the row, and says what goes with it:
  this device's token and sign-in, so that coming back needs them again, and
  what you wrote for the yard and did not send: a draft, words on a card, a
  comment on a page, a stage file or a prompt half edited. The yard itself
  stays as it is. Opening anything else, over the settings or in their place,
  closes the question and removes nothing. A yard that is not reached says why
  on a line of its own. **Add Yard…** adds one. No row has a setting of the
  yard: those are in the [Yard](#yard) view.
- **Voice** and **Plugins** (below).
- **Updates**: which footplate is installed and whether a newer one is out
  ([Updates](#updates)).

They are kept in one file footplate writes on every change:
`$XDG_CONFIG_HOME/footplate/settings.json` when `XDG_CONFIG_HOME` is set,
`~/Library/Application Support/footplate/settings.json` on macOS otherwise,
and `~/.config/footplate/settings.json` on Linux otherwise; on Windows
`%APPDATA%\footplate\settings.json`, and nothing else. A relative
`XDG_CONFIG_HOME` is ignored. Without the file, or with one footplate cannot
read, the window is as it was before there were settings: 14 pixels, Auto. A
change that could not be kept says so in every section, with why.

### Adding a yard

**Add Yard…** is the File menu's (`cmd+n`), the switcher's last row, the
button under the yards in the settings, and one on the screen of a yard that
is away. It opens one dialog over whatever is open, with a choice of ways:

- **On This Machine** asks for a **Name** and a **Socket**, which starts as
  this run's: change it to another home's yard socket. **Add Yard** adds it,
  with no pairing. Windows has no such way, as it has no yard of its own.
- **At an Address** asks for a name, the **Address** and the **Code** the
  yard's operator reads you, and **Pair** pairs this device
  ([A yard at an address](yards.md#a-yard-at-an-address)).
- **Hosted** asks for a name, the edge's address, which of the account's yards
  there, and the account's email and password. **Sign In** signs in, and the
  dialog then asks for the pairing ([A hosted
  yard](yards.md#a-hosted-yard)).

**On This Machine** is chosen as it opens where this run's own yard is not in
the list, and **At an Address** otherwise. What you type of a name or an
address stays as you go from one way to another; a code or a password does
not, and neither is kept once the dialog is gone.

Enter does what the filled button says, and what the yard refuses stands under
the fields. A press outside shuts nothing; `esc` and **Cancel** leave it.
While a pairing or a sign-in is on its way Cancel reads **Close**: it leaves
the dialog and recalls nothing, so the yard still opens where it comes to one.
Until then Add Yard…, Pair Again…, Sign In Again…, Rename… and Remove… bring
the dialog back, and so does opening another yard while one is being paired.
What it came to is said in the settings' Yards while they show, on the screen
of a yard that is away where it went wrong, and else in a notice.

**Pair Again…** and **Pair Device…** open the same dialog for one yard, with a
code alone, and **Sign In Again…** with an email and a password. A yard that
answers again while a dialog stands opens behind it, and the dialog keeps the
keys and what is typed.

A window of the one yard that `FOOTPLATE_YARD` names has no list to add to, so
Add Yard… opens the settings' Yards, which say so.

### Voice

Talking with the yard by voice, off until you switch it on, which is the
opt-in: the section says what a voice session sends to OpenAI and what is kept
of it, and shows nothing more until it is on. On with no key, it says "Voice
needs your OpenAI key". With voice on it has:

- **API key**: your own OpenAI project's, typed into its masked field and
  saved with Enter or **Save**. It is kept in `voice.key` beside the settings,
  for you alone, never in the settings file; where `FOOTPLATE_OPENAI_KEY` is
  set it is read first and the file is not read. The field never shows a key:
  `Kept on this machine` says that there is one. Saving a new one takes away
  what was said of the last.
- **Speaking voice**: which of OpenAI's thirty-one voices speaks, with the
  language and accent OpenAI's guide gives of each. `default` leaves the
  choice to OpenAI (marin at present). OpenAI sets a session's voice when it
  starts, so a pick is heard from the next session; a voice OpenAI refuses,
  from a settings file edited by hand, is refused in its own words, as a
  refused key is.
- **Microphone**: which one a session hears through. `System default` is what
  a session uses where nothing is chosen; the others are what the system
  lists, read again each time the list opens, so a headset plugged in since is
  there. A pick is used from the next session. One that is not plugged in when
  a session starts is not used: the system's default is, and the field says
  `not found` until it is back.
- **End after**: how long a session stands with nobody speaking and nothing
  waited for: 2, 5, 10 or 30 minutes, five until you choose another, since
  OpenAI bills a session by the second.

With voice on, the composer's button in an open conversation is Voice while
the line is empty, and a press starts a session with whom you are talking.
While a session stands it is Stop, whatever the line holds: it ends the
session without sending what you typed, which stays in the line. Quiet words
beside the button say what is going on (`Starting…`, `Listening`, `yardmaster
is working`, `Speaking`), a quiet line over the mail, at your side of it,
shows what you have said that no request has taken yet (a pause does not clear
it; a long one shows its last words), and the head's right counts the minutes
and what they have cost at OpenAI's rate, $0.05 a minute.

When the voice sends something to the yard, it goes as your own mail in that
conversation, as Enter would send it, once you have stopped talking, with the
requests and replies it has held since its previous send, in the order you
said them; while the yard is away it is refused, once, and nothing is queued
or sent when the yard returns. The mail the other side answers with is spoken
by the voice in its own words, and the written mail stays the record. A
decision that comes up in the window is never answered by voice: the voice
says it waits there.

A session ends when you press Stop, open another conversation or yard, switch
voice off, hide, minimize or close the window, or when the minutes of **End
after** have passed. On Linux, under X11 the window manager says when the
window is minimized. A Wayland compositor says nothing of it, but sends no
frames to a window it shows nowhere, so there the session ends when two
seconds pass with none, and that is so while other windows cover this one
wholly or it stands on a workspace out of view as well: the microphone is off
wherever nothing shows, and a talk cut short is one press to start again.

The microphone is open only while a session stands: no session, no microphone.
On a Mac, macOS asks once, the first time a session opens it. Where the system
refuses the microphone (on a Mac at that prompt, or later in System Settings,
where macOS would give silence and no error), the section and the head say so
in words, and where to change it (on a Mac, System Settings, Privacy &
Security, Microphone), and no session stands. On Linux, footplate needs ALSA's
`libasound.so.2` on the machine ([Installing](../README.md#linux)).

The voice starts each stretch of speech 300 ms after it arrives, so that a
piece that comes late over a poor connection does not cut a word; a connection
worse than that still breaks it up now and then. If OpenAI sets a session up
with audio that is not PCM at 24 kHz, which footplate plays, the session is
refused in words in the head and closed, so that it does not bill, before the
microphone or the speaker is opened. A session writes two lines of numbers to
the [log](yards.md#a-hosted-yard) as it goes: how its audio will be played
when it stands, and when it ends how the audio arrived (the gaps between
pieces, the pace against the clock) and how often the speaker ran out of
speech, which is what to send with a report of a voice that breaks up.

### Plugins

[Lines views](line-views.md) that are signed by yardr: **Installed**, each
with its switch, which shows or hides the view below Lines, and **Remove…**,
which asks first, and asks no longer once you open anything else; and
**Available**, what this computer can install or update. **Check for Updates**
reads the list again. **Install From File…** reads a package and shows what it
is under **From File** before it installs or updates anything. On Apple
silicon a view opens in a sandbox. If a view cannot start, its pane and its
row say why.

## Updates

Settings, Updates shows the version that is installed and, where yardr.dev
names a newer one, that version beside it, with **Release Notes**, which opens
its page on GitHub in the browser. footplate downloads and installs nothing:
update it the way you installed it.

While a newer version is out, the gear at the rail's foot and Updates in the
settings' side list carry a small dot in the accent, and the gear's tooltip
names the version (`footplate 0.13.0 is available.`).

- What it reads: `https://yardr.dev/releases/footplate/latest.json`, and of
  that file the version alone. The request carries nothing about you or your
  yards.
- When: once the window has drawn its first frame, and then a day after the
  last answer while the window is open. A check that gets no answer says
  nothing, leaves the last answer standing and is made again within the hour.
  **Check for Updates** asks at once, and says why where it fails.
- What it keeps: the last answer and its time, as `update_seen` in the
  settings file, so that the dot stands at a start with no network.
- To switch it off: **Check on start and every day** in the same section
  (`"update_check": false` in the settings file). Then footplate asks only
  when you press, and shows no dot.

A debug build asks only when you press, and forgets the answer when it
quits.

## About

The About card says which footplate and which yardr you run. It stands over
the window, and `esc`, **Close** or a press outside it shuts it. **About
footplate** opens it: first in the application's menu on a Mac and in the
window's own menu on Linux and Windows, and in the [settings](#settings) under
General.

- footplate: the release this is, as its build names it (`v0.8.0`).
- yardr: what the yardr on this machine says to `yardr --version`, asked when
  the card opens (`v0.14.0 (cbceebd22919)`: the release, and the commit it was
  built from), and under it its path, found as [yardr, a
  dependency](yards.md#yardr-a-dependency) has it. With none, the card says
  `not installed`; a yardr that will not say gives the reason. The card
  moves and installs nothing. On Windows there is none, and the card names
  footplate alone.

The card looks for nothing newer, of either, and offers no update: whether a
newer footplate is out is in [Updates](#updates).

## Feedback

**Help ▸ Send Feedback…**, and **Send feedback** in the [settings](#settings)
under General, open a form over the window: a message, an email if you would
like an answer, and what it sends, said plainly under them: "Sends your
message, the footplate version and this system (OS), and your email if you add
it, to yardr's PostHog in the EU. Nothing else is sent." Enter in either
field, or **Send**, sends it, and `shift+enter` breaks the message's line; Tab
moves between the fields. `esc` or **Cancel** shuts it, and what was typed
goes with it; a press outside the form shuts it only while nothing is typed,
or once it is sent. A message is required, and the email is not.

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
either is empty neither is shown, so that no build offers a form that sends
nowhere, and there is no override at build time: a fork or a build of the
source sends to yardr's project too, on purpose, as the place feedback goes.
The phones are not this footplate.

## Closing the window

On macOS, closing the window hides footplate and does not quit it: it goes
on following every yard, keeps what you typed and did not send, counts
what waits on the dock's icon and notifies as the settings say. Its item
in the menu bar, a click on its icon in the dock, `cmd+tab` to it, or
opening `Footplate.app` again shows the window as it was. `cmd+q` and "Quit
footplate", in the application's menu or the item's, quit, and nothing else
does.

This goes with **Menu bar item**, a switch in the [settings](#settings) under
General that is on to begin with. Switch it off and the item is gone and
closing the window quits.

On Linux under sway, or i3, closing the window keeps footplate as well, while
[the item in the tray](#the-tray-item-on-linux) is on and a tray draws it:
footplate asks sway, over its IPC, to move the window to the scratchpad, where
it is out of sight and not closed. It goes on following every yard, keeps what
you typed and did not send, and notifies as the settings say. "Show window", a
click on the item, a yard's row in its menu or a notification you activate
brings it back from the scratchpad, as "Show window" does on a Mac, tiled
again where it was tiled. Sway's own `scratchpad show` brings it back too.
`ctrl+q` and "Quit footplate" in the item's menu quit. Whether a tray draws
the item is asked of the session's StatusNotifierWatcher
(`IsStatusNotifierHostRegistered`) as the window closes; with no watcher, no
session bus, no answer within half a second or sway refusing the move, closing
quits. KDE's and GNOME's watchers always say a tray draws it, which footplate
takes as said, but neither runs under sway.

On any other Linux desktop closing the window quits, whatever the switch says:
gpui cannot hide a window there, and a window closed and opened again would
lose what its fields hold of the first. There the switch, as **Tray item**,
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
shows the window on that yard, as the switcher opens it: in the place that is
open, on the row you left there, or the place's first where that is gone. The menu opens yards, and
never a card or a conversation by name; nothing is answered from it. "Show
window" shows the window on whatever is open, also when closing hid it.

Unlike the notifications the item needs no bundle: it is there from a bare
binary (`cargo run`) too (`src/tray.rs`).

### The tray item on Linux

On Linux footplate has an item in the desktop's tray, with the same menu, and
it follows the same switch (**Tray item**, on to begin with). It needs a tray
that takes StatusNotifier items, over the session's D-Bus: waybar's `tray`
module under sway, KDE's panel, GNOME with the AppIndicator extension. Where
Telegram or Discord show an icon, footplate does. Without such a tray, or
without a session bus, there is no item and nothing else changes; a bar that
starts later, or again, gets the item then.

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

footplate can have the operating system show a notification for what arrives
while you do not look at it. It is off until you switch it on, in the
[settings](#settings) under Notifications, and then you choose what it tells
of: **Mail** to you, **Decisions** (a new question, or one you put aside that
comes back) and **Yard notices**. Mail and decisions are chosen to begin with;
the notices tell of every bead that moves, so they wait to be chosen. Beside
each kind you chose is **Sound**: with it, a notification of that kind plays
the system's own sound. Decisions have it to begin with, since they wait on
you; mail and the notices are silent until you choose it.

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
  behind another window, or with the settings, the Work page or anything else
  standing where the row would be, you are told.
- Nothing for what you wrote yourself, and nothing for what was already
  unread or open when the window started. What arrived while the yard was
  away is told of when it is back.
- What is shown is text, whoever wrote it and in whichever yard: nothing of
  it is run or read as markup.

What the system asks:

- **macOS** asks you once, the first time you switch it on: "Footplate would
  like to send you notifications". Allow it. If you do not, or switch it off
  later, the settings say so in a line, and the way back is System Settings,
  Notifications, Footplate. macOS notifies for an application and not for a
  bare program, so this needs `Footplate.app`
  ([Building](building.md#building): `scripts/bundle-mac.sh`); from `cargo
  run` the settings say that instead and nothing is shown. Clicking a
  notification brings the window forward on that conversation, that card or
  Yard Notices, in the yard it told of: where another yard is open, that one
  is opened. One of a yard that is no longer in the settings brings the window
  forward and opens nothing: the row of that name in the open yard is another.
  The sound is macOS's default one; "Play sound for notification" in the same
  place of System Settings has to be on for it. If you allowed an earlier
  footplate, which had no sound, and hear nothing, look there first.
- **Linux** asks nothing. footplate hands the notification to the desktop's
  notification service through `notify-send` (libnotify's), and the settings
  say so when that is not installed. Clicking one opens nothing: `notify-send`
  has no way back into a running program. The sound is the one your desktop's
  sound theme has for a new message (`message-new-instant`), and the desktop's
  notification service plays it. With a silent one footplate asks the service
  to play nothing, also where the desktop has a sound of its own for each
  notification. Some services play no sound (mako and dunst among them): there
  the notification shows, and stays silent whatever you choose.
- On another system, Windows among them, nothing is shown and nothing sounds,
  and the settings say so.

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
