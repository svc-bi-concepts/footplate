# A live pane in a gpui window: what the prototype showed

Prototype footplate-wwcz, 2026-12-25, for the design footplate-fjwn. It follows section 9 of the yard's spike report (`docs/design/2026-12-24-yardr-109y-live-pane-spike.md` in the yardr repository, "the yard's report" below). The code does not land. It is a patch on the bead, with the commands to run it.

A *pane* is a terminal that herdr holds for one agent. A *frame* is one update of its screen. The *gate* is the part of the prototype that stands in for the yard: it checks each key and is the only part that sends one.

## 1. The answer in short

**It works, and it is fast.** A key shows after 28 ms on the same machine and after 84 ms with the hosted path's delay added. Today's Screen reads every 2 s and takes no keys. A flood that changes every cell does not make the window fall behind.

**The renderer is settled.** A small grid of our own on the `vte` parser footplate already has is enough. It is 212 lines and draws real agent screens. Neither `alacritty_terminal` nor libghostty-vt is needed.

**Watching is ready to design. Control is not yet.** The stale-key rule did its job: with it off, 10 of 30 late Enters answered the wrong question, and with it on none did. But the design has three things to answer:

- **It refuses too much on a pane that moves.** With one line spinning 10 times a second and the hosted delay, 45 of 80 Enters were refused.
- **It cannot tell what the person had read.** A key pressed a few hundredths of a second after a new question appears counts as an answer to it.
- **A program's end is not a clean cut.** In 2 of 15 runs one character typed as the program ended landed on the shell's line.

Watching is about half of the lines and avoids the control-specific gaps in
section 6. The report did not try stream authorization over a real network
or the sealed path. I would build watching first.

Nobody typed by hand in these runs. The keys went through gpui's own dispatch, pressed by a script, so how it feels under the fingers is still for a person to say.

## 2. Pictures

| | |
|---|---|
| ![Watching](2026-12-25-footplate-wwcz-live-pane-prototype/watching.png) Watching: keys go nowhere, and the cursor is hollow | ![In control](2026-12-25-footplate-wwcz-live-pane-prototype/in-control.png) In control: the ring, the words and the filled cursor |
| ![A key refused](2026-12-25-footplate-wwcz-live-pane-prototype/key-refused.png) Enter pressed on the first question, refused at the second (delay raised to 100 ms for the picture) | ![The program gone](2026-12-25-footplate-wwcz-live-pane-prototype/program-gone.png) The program ended while it was typed into |

## 3. Key to visible

**How.** `cat` in a 120x40 pane, a release build, herdr 0.9.5, an Apple M4 with 10 cores, a 60 Hz display. The clock starts at the key event in the gpui window. It stops at the frame callback after the paint in which the typed character first stands in its cell. **The display's own refresh comes on top.** The time macOS takes to bring a key to the window is not in it either.

**Table 1. Measured: the real window, same machine.** 400 keys in two runs, load 15 to 38.

| From the key to | Median | p95 |
|---|---|---|
| the echo at the gate | 2.1 ms | 6.2 ms |
| the paint that shows it | 11.1 ms | 19.9 ms |
| **the frame callback after it** | **27.6 ms** | **36.2 ms** |

**Table 2. Simulated: the same with 28 ms added in each direction** (four legs of 14 ms, the yard's report's figure). 400 keys in two runs, load 20 to 32.

| From the key to | Median | p95 |
|---|---|---|
| the echo at the gate | 29.8 ms | 35.5 ms |
| the paint that shows it | 67.1 ms | 76.5 ms |
| **the frame callback after it** | **83.5 ms** | **92.8 ms** |

**Beside them, today's Screen:** 2 s between reads, so about 1.1 s in the middle (computed, from the yard's report).

Most of the first table is the display. herdr answers in 2 ms, and then the paint waits for the next of the 60 refreshes a second and the callback for the one after. The load mattered little: two earlier runs at load 8 to 12 gave medians of 26.7 and 29.9 ms.

**A flood.** Plain `yes` turned out to be no test. Once the screen is full of the same letter nothing changes, and herdr sent 3 frames in 7 s. So I also ran a flood of full lines, each different, in changing colours:

| 7 s of full, coloured, changing lines, 120x40 | |
|---|---|
| Frames from herdr, and paints | 458, and 420 (some paints took in two frames) |
| gpui's paint of the whole grid, on the CPU | median 1.2 ms, p95 3.5 ms, longest 52.6 ms |
| From the gate reading a frame to the frame callback | median 25.9 ms, p95 33.1 ms |

The window keeps up. That last row is what a single key takes too, so nothing queues.

## 4. Safety cases

Each key carries its number and the frame that was on the window when it was pressed. "On the window" means a frame callback has followed its paint. My first version used the last frame received, and a key could then claim a screen that was not drawn yet.

| Case | What was run | What happened |
|---|---|---|
| **Stale key** | One question counts down and another follows. Enter was pressed 30 times, spread over 150 ms around the change, with the delay on | **Held.** 17 refused, none taken by a question that was not on the window |
| The same, rule off | The same 30 presses | 10 of 30 answered the second question while the window still showed the first |
| **Key sent twice** | One key message sent to the gate two times, into `cat` | **Held.** One character |
| **The program ends** | Typing went on without a stop across the end, 15 times, with the delay on, at load 20 to 56 | **Mostly held.** Control ended each time (once because herdr gave the gate no answer), and the 2 or 3 keys that came after were refused. In 13 runs the shell's line stayed empty. In 2 one character stood on it, the last one taken before control ended. Nothing ran |
| **The pane closes** | It closed under control | **Held.** Control ended, and the window's state changed to say so |
| **The program replaces itself in place** (`exec`) | A reader became `sh`, and a command was typed | **Not held.** The shell ran it |
| **A program that does not read ends** | A command and Enter typed into `sleep`, which then ended | **Not held.** The shell ran it |
| **The yard types over a person, as it is** | Half a line typed into the stand-in yardmaster, then a mail | **Not held.** After 0.7 s the notice stood behind the words, and the agent took both as one prompt |
| **The same, with the hold** | A yard built with the throwaway patch | **Held.** Nothing in 10 s of control. The mail arrived 11.1 s after release |
| **The hold, and the half line left standing at release** | As above, the line not cleared | **Not held.** 9.0 s after release the notice was typed behind the words |

**The rule the gate used.** Every key is refused if any frame came after the one on the window, with one exception. A character may be typed ahead of its own echo: it passes if the window had shown nothing newer than what stood when the character before it was sent. Without that, nobody could type faster than the round trip. After a refusal, keys pressed before the window showed it are refused as well, so no line lands with a hole in it.

**What it costs on a pane that moves.** Enter pressed 80 times over a line that spins:

| | Refused |
|---|---|
| 10 changes a second, same machine | 15 of 80 |
| 10 changes a second, hosted delay | 45 of 80 |
| 1 change a second, hosted delay | 5 of 80 |

The program's log holds numbers and times, and no character typed. The type that carries a key cannot be printed.

## 5. What the grid had to know

- **Cells persist.** herdr skips what did not change, spaces included.
- **Taken in:** cursor placement, colours and styles, the clear in a full frame, and showing and hiding the cursor. The marks around a frame need no action.
- **A character can be several code points.** herdr sends an emoji with a joiner, a flag or an accent whole and then places the cursor again. The grid only has to join them and give the wide ones two cells.
- **Dropped, and counted:** the cursor's shape (`CSI 5 SP q`), a link's address (OSC 8), strikethrough (`SGR 9`), and the curl of an underline (`SGR 4:3`, drawn straight). All four came from a test line I wrote for the purpose. Two recorded agent screens (Claude Code, Muse) printed into a pane, `vi` with colours, and `top` lost nothing.
- **Drawing goes in batches** of one style that are plain ASCII or one repeated character. `src/window/screen.rs` already notes why: macOS returns glyphs of a fallback font out of order.

## 6. Open gaps

1. **What the person had read.** In the run with the rule on, 9 of 30 presses were taken by the second question within roughly 60 ms of its appearing. Nobody reads that fast. A short wait after a change, before Enter counts, would close most of it. I did not try one.
2. **Refusals on a moving pane** (section 4). An agent at work moves all the time. The yard's report tried a rule that compares only the prompt and what is below it, and that rule can be fooled when only digits differ.
3. **Keys a program never read** go to whatever follows it. The gate had already sent them. One pressed in the last moment of a program is enough: that is how the 2 of 15 look, though they could be gap 6 as well. The runs do not tell the two apart.
4. **`exec` in place.** The process group stays the same, so control stays. herdr's `process_info` did show another command line under the same process number, which the yard's report did not mention. It could serve as a check, but a program can also rewrite its own command line. Not tried.
5. **A half line at release or window close.** The yard's hold must end with
   the line cleared, or the yard must not type while words stand there. In
   the prototype, closing the window while `--hold` is active leaves its
   marker file until the throwaway yard is taken down.
6. **Between check and send.** The process-info check and key-send are separate
   herdr calls, so the foreground group can change between them. A frame can
   also arrive after the screen check; herdr draws at most once in 16 ms (the
   yard's report). The 2 of 15 program ends above may be this race. A real input
   path needs a server-side fence against the expected process group and
   screen sequence to promise this check.
7. **Keys herdr has no name for.** `pageup`, `Home` and `delete` are refused as unknown keys.
8. **Not tried:** an agent's real permission box, a hand on the keyboard, a real network, the sealed path, Linux and Windows.

## 7. The renderer

**Take the grid as built.** It needs `vte`, which footplate has, and `unicode-width`, which is in its tree already through other crates. `alacritty_terminal` would bring scrolling, modes and history that herdr's frames never use. libghostty-vt is made for a program's raw bytes, which do not exist outside herdr.

## 8. Size of the real thing

Lines of code without comments, blank lines or tests. The prototype's own numbers are counted. The last column is a guess in every row, and the first two start from a count.

| Part | Counted in the prototype | Real thing |
|---|---|---|
| footplate: grid | 212, of which 51 repeat `src/ansi.rs` | 160 to 210 |
| footplate: view (drawing, state, keys, refusals) | 376 | about 400 |
| footplate: calls (one stream, three calls) | none | about 200 |
| yard: the stream and three calls (take, key, release) | 224 in Rust | about 450, with renewal, operators only, and the sealed stream let through |
| yard: the hold on typing | 16, for every pane at once | about 60, for one pane |
| yard: the two events | none | about 80 |
| **Together** | | **about 1,400** |

Tests come on top, and I would expect as many lines again. Watching alone needs the grid, most of the view, one stream call on each side, and no hold or events: about 700.
