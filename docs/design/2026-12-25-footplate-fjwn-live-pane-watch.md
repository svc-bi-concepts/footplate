# A session's Screen that is live while a person watches it

Design footplate-fjwn, proposed 2026-12-25. A proposal as it was decided on, not a description of what the code does today; the decision is on the bead.

A *pane* is a terminal that herdr, the terminal multiplexer yardr runs agents in, holds for one agent. A *frame* is one update of a pane's screen. The *relay* is the hosted router a device reaches a yard through when it has no direct way. A *sealed* device encrypts its calls so that the relay cannot read them; a *plain* device sends a token and the relay can.

## 1. The question

mckean asked on 24 December for a live Watch and Take control of an agent's pane, and on 25 December picked "Watching first" (ask 47827). So: the operator opens a session's Screen in footplate and sees the pane change as it changes, read only, directly and through the relay. What carries that, who may see it, how does it end, and what does it cost? Typing into a pane gets a design of its own.

**The answer in short.** One new stream in the yard, beside the events stream and written the same way, carries herdr's own frames. footplate draws them in the Screen it already has. A change shows after about 30 ms directly and 60 ms through the relay, where today it takes about 1.1 s. It is about 590 lines outside tests, and neither the relay nor herdr changes. One question is open, in section 5.

## 2. What exists today

**In footplate.** The Screen opens from a crew member's conversation, a worked bead or the "waits at a prompt" row. `src/window/screen.rs` reads it whole with the yard's `SessionScreen` call and again 2 s after each answer (`READ_AGAIN`), but not while the window is hidden. A failed read leaves the last lines and says "Not updating". `src/ansi.rs` turns the text into styled lines and drops cursor moves and clears, which herdr's frames are made of. `src/api.rs` already holds one stream open, `Events`, plain and sealed.

**In yardr.**

- `internal/store/sessionpane.go`: `SessionScreen` turns a session's name into its pane and records nothing. `ScreenReader` is how the server lends it herdr.
- `internal/rpc/userclear.go`: the `SessionScreen` row says `linkPaired`, so any paired device of the operator may read it through the relay, plain or sealed.
- `internal/rpc/server.go`: `stream` writes one JSON line at a time and gives up on a reader that takes nothing for 10 s. `events` uses it.
- `internal/rpc/user.go`: `events` for devices, at most 16 streams a device, asks again every minute whether the device is still let in. `operatorCall` lets a device make a call like `SessionScreen` only while its user is an operator, a role that can be taken away while the device stays paired. `deviceEvent` reads that role again for each event it sends.
- `internal/rpc/usere2e.go`: `isEventsCall` lets a sealed call stay open only for `/user/events`. Every record of such a stream is sent only after a check that the device is still paired. That check does not ask about the role.

**In the relay** (yardr-hosted). A sealed call marked long-lived is carried as a stream whatever its path (`router/internal/router/router.go`, `serveDeviceCall`). It queues up to 4 MiB for a slow device and then ends the stream (`router/internal/link/stream.go`, `maxQueued`).

**In herdr 0.9.5.** `herdr terminal session observe <pane>` prints one JSON line a frame: the whole screen first, then what changed. Two reports measured it and are taken as they stand: [the prototype](2026-12-25-footplate-wwcz-live-pane-prototype.md) here, and the spike (`docs/design/2026-12-24-yardr-109y-live-pane-spike.md` in yardr).

**Measured for this design**, in a throwaway yard on a busy machine, because neither report covers it:

| Tried | Seen |
|---|---|
| `observe` with no size given | It draws 120x40. A pane of 153x49 was cut |
| The pane is resized while watched | The stream goes on at the size it was started with |
| `observe` asked for more than the pane has | The whole pane at the top left, blank beyond, right through every resize |
| Asking herdr for the pane's size | `pane layout` said 60 columns where the terminal had 119 |
| A direct reader that stops during a flood | About 100 KB waits, then the current screen. herdr skips the rest itself |
| One `observe` | About 9 MB of memory. At 400x120 its first frame is a line of 65 KB, after 0.2 to 0.3 s |
| A flood of changing coloured lines, 120x40 | 38 frames a second, 229 KB/s as JSON lines |

## 3. The proposal

### 3.1 What crosses the edge

A new stream, `GET /user/screen?session=<name>` for a device and `GET /screen?session=<name>` on the yard's own socket. The name is what `SessionScreen` takes: a session id, an agent's name or a crew member's name. It is never a pane.

```
GET /user/screen?session=yardmaster

{"at":0,"cols":400,"rows":120,"full":true,"frame":"<base64>"}
{"at":412,"frame":"<base64>"}
{"at":5000}
{"ended":"the session ended"}
```

- `frame` is herdr's bytes, unchanged.
- `at` is milliseconds since the stream opened.
- A line with `at` alone is the **beat**. The yard writes one every 5 s, and it does three jobs below.
- The yard answers 200 only once it has the first frame. Everything that can go wrong before that is an ordinary refusal.

**A sealed device** gets this as ciphertext. The one change is that `isEventsCall` also accepts this path. **A plain device** gets the same lines, by its row in `transports`. Whether it may do so through the relay is the open question.

### 3.2 How late

| Path | A change shows after | How we know |
|---|---|---|
| Today's Screen | about 1.1 s; at worst 2 s and the time a read takes, since `READ_AGAIN` counts from the last answer | computed (spike) |
| Live, same machine | about 30 ms | measured with a typed key, 27.6 ms (prototype, which stood in for the yard) |
| Live, through the relay | about 60 ms | computed: 83.5 ms simulated for a key, less the 28 ms it takes to get there |

A device on a slower network adds its own way from the relay. Sealing and a real network are in none of these figures.

| What the pane does | Bytes a second, as JSON lines | |
|---|---|---|
| Stands still | under 10, the beat | computed |
| One line spins, 10 a second | 1,207 | measured (spike) |
| A log, 20 lines a second | 5,064 | measured (spike) |
| Every line changes, in colour | 229,000 | measured (here) |

The yard's link to the relay adds a third (computed).

**A reader that is too slow gets the current screen, not a queue.** Directly, herdr does this by itself, as measured above. Through the relay the yard cannot see a slow device, because the relay takes everything and queues it. So the window watches for it: when lines arrive more than 2 s later than `at` says they should, against the best it has seen on this stream, it closes the stream and opens another. The first frame of that one is the whole screen as it is now.

### 3.3 Who may watch

The operator alone, by the checks that stand in front of `SessionScreen`: `allowed` on the socket and `operatorCall` for a device. Another user's device is told that there is no such thing, and an agent on the socket that it is the operator's alone, as today.

**A device that may no longer watch gets no further frame, and its stream ends within 5 s on a still pane too.** Before every line, a frame or a beat, the yard asks two things again:

- Is the device still let in? This is `streamStill`, which knows a plain device from a sealed one.
- Is its user still an operator? This is `operatorCall`, the check that let the stream open. Without it, an operator made a member would go on watching with a device that is still paired.

If either answer is no, the stream closes without a word. The window asks again, is refused as any member's device is, and says so. The beat makes sure that a still pane has a line to check before. Both questions are reads of the yard's store, at most about 60 times a second for each stream. A sealed stream's own check before each record stays as it is.

On the yard's own socket there is no device and no role to lose. `allowed` judges which process is calling, once, when the stream opens.

### 3.4 What is recorded

Nothing, as `SessionScreen` today. No frame goes to a log, an event or the store, and a test holds that. As with any call, a sealed one updates the device's "last used" time, and the relay logs that a call was made: for a plain device its path without the session's name, for a sealed one only "sealed long-lived". herdr's own log names the pane that was watched, and not what it showed.

### 3.5 The life of the stream

| What happens | What the stream does |
|---|---|
| It opens | The yard starts one `observe` for this watcher and asks for 400x120, more than a pane is likely to have |
| The reader goes, the Screen is shut or the window is hidden | The request ends, and the yard kills its `observe` at once |
| The network vanishes without closing | Beats fail to go out, and the stream ends. Through the relay this can take about 2 minutes, its own limit |
| The pane closes | herdr says so. The yard sends `ended` |
| The program ends and a shell is left | herdr says nothing, and the shell shows, which is what the pane has. When the yard ends the session, the next beat finds it and sends `ended` |
| A crew member restarts into a new pane | The next beat finds another pane behind the name, or none, and sends `ended`. For a crew member the window asks for the stream again every 2 s while the Screen is open, and so gets the new pane |
| The pane changes size | Nothing to do: 400x120 holds it either way. A larger pane is cut at the right and the bottom |
| The connection drops | The window opens the stream again after 2 s and gets a full frame. Nothing says what scrolled past |

**One process for each watcher, and at most 8 for a running server.** Sharing one would mean that the yard keeps the screen itself to give a second watcher the first frame. That is a terminal in the core to save 9 MB. The ninth watcher gets today's 2 s reading. A stream also counts as one of the device's 16.

**The 8 is a count the running server keeps, and a crash forgets it.** A server that stops in the ordinary way, for a restart or an upgrade, must end every `observe` itself and wait until they are gone. It keeps them for the count already. The streams cannot be left to do it: when the server stops, `listenHooks` in `internal/server/server.go` cuts the devices' connections and does not wait for their handlers, and an upgrade then puts the new program in the same process. A server that is killed outright leaves up to 8 behind. Each goes when its pane next prints or closes, so only those on still panes last. The new server counts from none, so for that while there can be 16, and more after more crashes. The cost is about 9 MB each, 72 MB for each crash at most. They write to a pipe that nobody holds, so nobody sees a frame.

I leave that as it is. To clean up, the yard would have to keep each process's number on disk and prove after a crash that the number is still that `observe`, before it kills anything.

### 3.6 What the person sees

The same Screen, opened from the same places, with the same card. What changes is its head:

| State | The head says | Refresh |
|---|---|---|
| Live | `Watching live. Keys go nowhere` | gone: there is nothing to refresh |
| Read every 2 s (section 3.7) | `Read every 2 s` | there |
| The stream dropped, or no beat for 15 s | `Not updating`, the reason under the pointer | there |
| The session ended | `Ended`, the last screen left standing | there: it looks again |

All four are quiet grey words, as "Not updating" is today. `esc` shuts the Screen, as now. The prototype drew the live state like this; its orange button belongs to control and is not built:

![The prototype watching a pane: grey words say that keys go nowhere, and the cursor is hollow](2026-12-25-footplate-wwcz-live-pane-prototype/watching.png)

- **The cursor is hollow**, so it does not look like a place to type.
- **The card fits what the pane shows**, as today, and does not shrink until the Screen is opened again. The blank part of 400x120 is never drawn.
- **A reader who scrolled up stays there**, and one at the bottom stays at the bottom. That is a place on the screen, not in the text: when the program scrolls, other lines pass under it.

### 3.7 What stays on the read of today

footplate asks for the stream first, each time a Screen is opened, refreshed or connected again after a drop. **On any answer but 200 it does what it does today**: `SessionScreen`, every 2 s, with that call's own words if it refuses. It needs no version check and keeps no memory of what a yard can do. The cost is one extra call for each opening.

That one rule covers every case:

- An exec session has a log and no pane: the yard refuses the stream.
- An older yard does not know the path. For a sealed call it says 403, for a plain one 404.
- herdr is missing, down or cannot observe: no first frame comes. yardr already asks for herdr 0.9.0 or later (`internal/cli/needs.go`), and `observe` has been there since 0.7.2.
- Eight are already watching.

### 3.8 The phones, after

Neither phone app has a Screen today, so each needs the view as well as the live part.

**I recommend a grid in each app**, in Swift and in Kotlin, fed by the same stream. The other way is that the yard keeps the grid and sends rows.

| | A grid in each app | Rows from the yard |
|---|---|---|
| Lines (a guess) | about 450 an app: 250 grid, 200 view | about 250 in yardr, 260 an app |
| In yardr | nothing | a terminal parser in the core, and a second form of stream |
| A scrolling log | 3.2 KB/s (measured, spike) | 9.0 KB/s (measured, spike) |

It is about 130 lines more in all, and it keeps the core small. The recorded frames that test footplate's grid can test the other two. A pane of 119 columns on a phone's width is a question for the phones' own bead.

### 3.9 Size

Lines outside tests. All are guesses; the grid's starts from the prototype's count.

| Where | What | Lines |
|---|---|---|
| yardr `internal/store/sessionpane.go` | a name to a running session's pane, and whether it still is that pane | 35 |
| yardr `internal/runner/herdr/watch.go`, new | start `observe`, read its lines, kill it | 60 |
| yardr `internal/server/screen.go` | lend it to the store, and end them all when the server stops | 15 |
| yardr `internal/rpc/` (`server.go`, `user.go`, `usere2e.go`, `userclear.go`) | the stream, its beat, its checks, the limit | 100 |
| **yardr together** | | **210** |
| footplate `src/grid.rs`, new | the grid (212 in the prototype, 51 of them shared with `src/ansi.rs`) | 160 |
| footplate `src/api.rs` | open and read the stream, sharing the code of `Events` | 60 |
| footplate `src/window/screen.rs` | the live state, the head, falling back and opening again | 160 |
| **footplate together** | | **380** |
| **Both** | | **590** |

The prototype guessed about 700. The yard's part stays small for three reasons: it never reads a frame, it writes through the `stream` function that is there, and the beat does the work of three timers. I would expect as many lines of tests again.

## 4. Left out

**Control: typing, pasting or sending a key into a pane.** It gets a design of its own, and nothing here is built ahead for it. The prototype found three gaps it must answer first:

1. The rule that refuses a late key refuses too much on a pane that moves: 45 of 80 Enters, at 10 changes a second with the hosted delay (simulated).
2. It cannot tell what the person had read. A key pressed within about 60 ms of a new question counts as its answer.
3. A program's end is not a clean cut. In 3 of 16 runs one character landed on the shell's line.

Holding back the yard's own typing, and events for control taken and released, go with it.

**Also left out:**

- Scrollback in the live view, resizing the pane, the mouse, and several panes at once: watching one screen needs none of them.
- Following the pane's exact size. herdr does not tell it reliably, and a generous size costs one larger first frame.
- One `observe` shared by several watchers (section 3.5).
- A live view of an exec session's log. It has no pane, and the 2 s reading stays.
- Any change to the relay. One comment there, in `router/internal/router/sealed.go`, says that the yard refuses every long-lived call but the events. It will be out of date, and nothing depends on it.

## 5. Open question

**May a device that is not sealed watch through the relay?** The relay can read what a plain device sees. A sealed device, and any device with a direct way to the yard, may watch in every option.

| | What a plain device gets | Cost |
|---|---|---|
| **A. Yes, as for today's Screen** | The live view. The relay cuts such a stream after 16 MiB, and the window opens it again: after about 70 s of a full flood, or 4 hours of one spinning line (computed) | The relay can read every change, and not only a screen every 2 s |
| **B. Sealed only** | The 2 s reading of today | It hides little: the relay still reads the same screen every 2 s |
| **C. Sealed only, and today's Screen too** | No Screen through the relay, until the device is paired again with the QR code | It keeps screens from the relay, and takes away something that works |

**On a hosted yard B and C change nothing as the rules stand.** Both use `linkSealed`, the yard's rule for "sealed only" (`internal/rpc/userclear.go`). On a yard that runs on your own machine it refuses a plain call through the relay and takes a sealed one. On a hosted yard it takes both, because the service that runs the relay also runs the machine the yard lives on. So there a plain device would watch live under B and C too. To refuse it there as well takes a new rule beside `linkSealed`, about 10 lines (a guess), and hides nothing from a service that has the machine. I would not add it.

**I would take A.** Each option is a word or two in the `transports` table, `linkPaired` or `linkSealed`, so lines do not decide it. The spike recommended sealed only, when keys were to cross as well and the relay could have typed as the device. Watching has no keys, and B gives up the live view for almost no privacy. If you want screens kept from the relay, C is the one that does it, on a yard that is not hosted. Control can still be sealed only.

## 6. The beads it would become

Proposed and not filed. In the order they would land:

**1. yardr: stream a session's pane to whoever may read its screen** (about 210 lines; waits for the answer to section 5)
- *Goal:* `GET /screen` and `GET /user/screen` as in sections 3.1 to 3.5, with their account in `docs/api.md` and `docs/edge.md`.
- *Where to look:* `events` and `stream` in `internal/rpc/server.go`; `events` in `internal/rpc/user.go`; `isEventsCall`, `e2eStillKey`, `streamStill` in `internal/rpc/usere2e.go`; `operatorCall` in `internal/rpc/user.go`, and the case "an operator made a member" in `internal/rpc/userapprove_test.go`; `HerdrCommand` in `internal/runner/herdr/herdr_session.go`; `sessionHandle` in `internal/store/sessionpane.go`; `listenHooks` and the stop in `internal/server/server.go`.
- *Done when:* tests against a stand-in `herdr` hold these: a frame passes unchanged; a user who is not an operator is refused; a removed device's stream ends within a beat on a still pane, plain and sealed; so does the stream of an operator made a member whose device stays paired, plain and sealed, and on a moving pane it gets no frame after the change; `ended` comes for a closed pane, an ended session and a new pane behind a crew name; no `observe` is left after the reader goes or the server stops in the ordinary way, with a device watching; the ninth watcher is refused; no frame is in a log, an event or the store. One run in `contrib/isolated-yard` shows real frames. It touches `internal/rpc` and `internal/store`, so it has the security review.

**2. footplate: the Screen is live** (about 380 lines; blocked by 1)
- *Goal:* sections 3.6 and 3.7, and the window's side of 3.2 and 3.5. Labelled `eyes`, since it shows.
- *Where to look:* `src/window/screen.rs`; `events`, `sealed_events` and `Events` in `src/api.rs`; the grid in `live-pane.patch` on footplate-wwcz, note 47770; `docs/window.md`; `AGENTS.md` for the new file. `unicode-width` is in the tree through other crates and becomes a dependency of our own, so `Cargo.toml` changes and the bead has the security review.
- *Done when:* the grid draws recorded frames of Claude Code, Muse, `vi` and `top`, kept in `src/fixtures/`, as herdr's own read of the same screen has them. Window tests against `src/fake.rs` hold the four heads, the fallback, a reader's place, a crew member's restart, the hidden window and a stream that falls behind. A Mac shot shows a live pane. One run through the hosted relay from a sealed device gives the first real delay, on the note.

**3. footplate-ios: a session's Screen, live** (about 450 lines; blocked by 1, and by 2 for the recorded frames)
- *Goal:* the operator opens a session's Screen on an iPhone and it is live, with the 2 s reading behind it.
- *Where to look:* `Footplate/API/YardClient.swift`, which has the events stream; section 3.8.
- *Done when:* the Swift grid passes the same recorded frames, and a shot shows a pane on a phone's width. How 119 columns fit is settled on that bead first.

**4. footplate-android: the same, in Kotlin** (about 450 lines; blocked by 1 and 2, and best after 3, whose layout it takes)
- *Goal, where to look, done when:* as 3, in the Android app's API client and views.
