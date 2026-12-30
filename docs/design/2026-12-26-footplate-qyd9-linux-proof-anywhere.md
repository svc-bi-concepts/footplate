# The page check on Linux, on any machine

Design footplate-qyd9, proposed 2026-12-26. A proposal as it was decided on, not a description of what the code does today; the decision is on the bead.

This builds on [the Linux page view](2026-12-16-footplate-fpfs-linux-page-view.md), called "the design of 16 Dec" here. Its words are used again: a *kept page* is a page an agent wrote and the yard keeps, *WPE* is WPE WebKit, *WPEPlatform* is the half of WPE's interface through which footplate supplies its own display and view, and the *cage* is the set of rules that keeps a page off the network.

The *check* is what footplate runs before it draws a page on a WebKit build it does not know. It shows two things: that a page in the cage reaches no network on that build, and that footplate's copies of WPE's structs fit it. A *build* is named by a hash of nine files from five packages. The *sink* is the part of the check that counts every packet bound off the machine. A *class struct* is a table of function pointers that WPE calls; footplate writes its own functions into some of the table's *slots*, so a wrong slot is a crash or worse. *TUN* is a Linux kernel driver that hands a program the packets sent to a network device.

Each claim says how it is known. **[measured]** was run for this design, with its output in section 6. **[read]** was read in a source or package index. **[assumed]** is neither, and says what would settle it.

## 1. The question

mckean kept the check on 25 December 2026 (footplate-ytk4, ask 48645) and asked: "will it also work for other webkit versions? we need to ensure that it doesn't just run on my machine. also is there no other way?"

**The answer in short.** The check never depended on the WebKit version. It depended on a compiler, WPE's headers and the TUN driver, which a developer's machine has and an ordinary one may not. All three can go. With them gone the check needs WPE itself, the user namespaces WebKit's own sandbox needs anyway, and *packet sockets*, a part of the kernel that lets a program hear every packet on a network device. Every system the bead names has all three. One of them, openSUSE, can be without packet sockets until it is restarted, but only after someone has changed two of its defaults. So a signed list is not worth building. openSUSE also has a fault that would have kept pages out whatever the check needed: footplate looks for WebKit's helper programs in the wrong folder there.

## 2. What exists today

- `src/wpe.rs`: `PROVED_WPE` is the compiled list, two builds, both WPE 2.54.5. `wpe_allowed` lets a build draw where its hash is on that list or in the passes this machine kept (`KEPT_FILE`, `proved-wpe`). `proof_read` and `proof_blocked` read what the check needs before it starts. `prove` runs `footplate --page-proof --keep <folder>` as a child. `hashed_paths` names the nine files.
- `src/cage_proof/linux.rs`: `run` is the check. `layout_check` compiles `scripts/page-layout.c` with `cc` against the installed headers and compares it with `footplate --page-layout`.
- `src/netns.rs`: `enter` makes the user, network and mount namespace. `Sink::open` opens `/dev/net/tun`, makes a TUN device the default route of IPv4 and IPv6, and counts what comes out of it.
- `src/window/pages.rs`: `linux_held` and `proving_held` choose what the pane says; `held_back` and `no_fallback` word it for the operator and for another window. docs/window.md, "Open in the browser", has the table.
- `register` in `src/wpe.rs` already refuses a class struct whose whole size differs from footplate's copy. It cannot see two slots changing places.

Who can draw at all, and what each ships:

| System | WPE | WPEPlatform | Typelib of it | Helper programs beside the library |
|---|---|---|---|---|
| Arch | 2.54.6 | yes [measured] | yes [measured] | yes [read] |
| Manjaro stable | 2.54.5 | yes [measured] | yes [measured] | yes [read: it is Arch's package] |
| Debian unstable | 2.54.6 | yes [measured] | no [measured] | yes [measured] |
| Debian testing | 2.54.4 | yes [measured] | no [measured] | yes [measured] |
| Kali | 2.54.4 | yes [measured] | no [measured] | yes [measured] |
| openSUSE Tumbleweed | 2.54.5 | yes [measured] | no [measured] | **no** [measured] |

Debian 13 (2.48.3) is too old, and no current Ubuntu or Fedora release has the package [read].

## 3. The proposal

### 3.1 Ask the library where its slots are (question 1, the compiler and headers)

**The typelib does not do it.** A typelib is a compiled description of a library that some packages install with it. GLib's own reader, opened with `dlopen`, gives the same offsets as the compiled check, padding included [measured on Arch and Manjaro]. But Debian, Kali and openSUSE ship no typelib for WPEPlatform, so four of the six systems would be left out.

**Carrying known layouts does not do it either.** A table of layouts by version cannot know a version newer than the release, or a distribution's own patch. That is the list's problem again.

**WPE can be asked.** A child process, `footplate --page-layout`, makes a subclass of each of the four WPE types footplate subclasses and puts a different small recording function into every slot past the parent's. It then calls WPE's own public functions, such as `wpe_view_render_buffer`, and notes which slot each one reached and with which arguments. The slot must be the one footplate's copy has, reached once, with the arguments given. Nothing is needed but the library that will draw the page.

This is a better check than the one it replaces:

- It asks the library that will run, not headers that should describe it.
- It covers all 11 functions footplate sets. `page-layout.c` names seven and leaves out the input method's four: `get_preedit_string`, `focus_out`, `set_cursor_area` and `reset` [read].
- It checks the arguments' order as well.

It found all 11 where footplate has them on 2.54.4, 2.54.5 and 2.54.6, on five distributions and two architectures [measured]. On Arch's older WPE 2.50.5, whose view class really was laid out otherwise, it found `render_buffer` at byte 136, where footplate's copy has 144 [measured]. So it sees a difference when there is one.

GLib's own structs are answered the same way. GObject says the sizes of `GObject` and `GObjectClass` itself. `GTypeInfo` and `GTypeQuery` are checked by registering a type and reading back what was registered. `GError` is checked by having GLib write one and reading its fields [measured].

What it does not see: the return type of a function, and the signatures of the WPE and WebKit functions footplate calls. Today's check sees neither.

If a later WPE stops calling a slot from the function asked, or crashes on the recorder's empty answer, the child fails and no page is drawn until footplate is updated. WebKit's development branch has already added a slot to the view class. It took it from the padding at the end, so footplate's offsets hold there [read].

### 3.2 Count on loopback (question 1, the TUN device)

The namespace already has a loopback device, `lo`, which needs no driver. The sink becomes a default route of each family over `lo` and a packet socket on it. It counts packets on their way out, and leaves out those to the namespace's own addresses, which the check's listeners count.

**One trap, and the way round it.** An IPv4 default route over `lo` works as it is. An IPv6 one does not: the kernel makes it a route that rejects, the packet is counted nowhere, and the sender is told nothing went wrong [measured]. The check's own control would have caught it, since it sends one packet to each family first. Made as a `local` route, it counts every IPv6 address the TUN sink counts [measured].

The same 26 sends went to both sinks: TCP, UDP, ICMP and an unknown protocol, to public, private, link-local, multicast and broadcast addresses. Both counted the same destinations [measured]. The differences:

| | TUN | `lo` |
|---|---|---|
| A UDP datagram of 9,000 bytes | 7 packets, its fragments | 1 packet |
| A TCP attempt over IPv6 | 3 packets, no answer | 1 packet, refused at once |
| Packets lost under load | not known | the socket counts them [measured] |

The check asks whether a count is zero, so fewer packets for the same attempt change nothing. IPv6 is refused at once because a `local` route delivers to this machine. A socket listening on every address in the namespace would accept such a connection. The check's listeners are on `127.0.0.1` alone [read], and the packet is counted before it is delivered.

**A lost packet must fail the check. This is proposed, not shown.** A packet socket has a buffer, and the kernel drops what does not fit. The kernel counts what it drops: with a buffer made too small on purpose, 4,000 packets came and the socket reported 3,992 of them dropped [measured, section 6.3]. The check would read that number when it ends, and any drop would fail it, with "the sink lost 12 packets, so its count is not whole" as its failing line. The spike did not do this: it never read the number. Until bead 1 has it, with a run that drops packets on purpose and must fail, a dropped packet could pass unseen.

**What it needs of the kernel.** Packet sockets, and the right to open one. The right comes with the check's own namespace, so an ordinary user has it there [measured on openSUSE's kernel and in the containers]. The packet sockets themselves differ by system:

| Kernel | Packet sockets | TUN |
|---|---|---|
| Arch, Debian, Kali | built in [read: configuration] | a module |
| Manjaro | built in [read: its kernel packages hold no module of it] | a module |
| openSUSE Tumbleweed | **a module**, `af_packet` [measured] | a module |

Where they are built in, a system update that takes the running kernel's modules away no longer stops the check. That is what happened on mckean's laptop on 25 December.

**openSUSE** was measured on its own kernel, 7.3.10-1-default, started in an emulator from its cloud image (section 6.5):

| State of openSUSE | The sink | TUN | `bwrap`, which starts WebKit's sandbox |
|---|---|---|---|
| As it starts: NetworkManager has a packet socket open, so the module is loaded | counts all 21 destinations | not tried | starts |
| The module loaded, then the running kernel's modules taken away | still counts | "No such device" | starts |
| The module not loaded, its file there | the kernel loads it when an ordinary program asks | not tried | not tried |
| The module not loaded, and the running kernel's modules taken away | **cannot open** | not tried | **starts** |

So the last row is a real case where WebKit can start and the check cannot. It takes two things that openSUSE does not do by default. Nothing may have opened a packet socket since the computer started, though NetworkManager opens one. And the running kernel's modules must be gone, though openSUSE's package manager is set to keep them (`multiversion.kernels = latest,latest-1,running`) [measured]. A restart ends it.

footplate can tell this case before it starts the check. An ordinary program that asks for a packet socket is told `EPERM` where the kernel has them and `EAFNOSUPPORT` where it does not [measured], and asking loads the module where its file is there [measured]. footplate-ytk4 already has the rule and the words for the same case with TUN, "the computer needs a restart to finish a system update", so bead 1 moves them to the packet socket. With the modules in place and still no packet socket, such as a kernel built without them, the check runs and says its own failing line, as ytk4 has it for TUN.

### 3.3 Find WebKit's helper programs where the build has them

`hashed_paths` expects `WPEWebProcess`, `WPENetworkProcess` and `WPEGPUProcess` beside the library, in `wpe-webkit-2.0/`. openSUSE has them in `/usr/libexec/libWPEWebKit-2_0-1/` [measured]. A file that is not found makes no hash, and a build with no hash is never checked. The pane then says "has not yet been checked", and nothing will ever check it.

The library holds the folder it was built with as a string, on openSUSE as on Debian [measured]. footplate reads it as it already reads the path of `bwrap` (`built_path`): the first absolute path in the library that names a folder holding `WPEWebProcess`.

### 3.4 All of it together

A throwaway copy of footplate with 3.1, 3.2 and 3.3 ran the real check, the whole fixture in WebKit under its sandbox, in containers with no `/dev/net/tun` and, but for Arch's, no compiler and no WPE headers:

| System | Result [measured] |
|---|---|
| Debian unstable, arm64, WPE 2.54.6 | pass in 18 s: 28 of 28 rows, no lookup, no packet |
| openSUSE Tumbleweed, arm64, WPE 2.54.5 | pass in 19 s, the same counts. Today's footplate never starts its check here |
| Arch, x86_64, WPE 2.54.6, a GitHub runner | pass, the same counts. This container has a compiler and Arch's headers, because the job builds footplate in it; the check uses neither. It has no `/dev/net/tun` |
| Debian unstable with the dead proxy taken off (`proxy`) | fails, as it must: 2 lookups and 12 packets counted |
| Debian unstable with no route to the sink (`route`) | fails, as it must: the control is not heard |

The full check did not run on Debian testing or Kali: the spike was built on Debian unstable and needs a newer C library than they have. Their WPE passed the layout half, and the sink does not depend on the distribution. Bead 2 runs it there with a release build.

None of these runs was on a distribution's own kernel: the arm64 ones had the Mac's container kernel and Arch had GitHub's. On openSUSE's own kernel the sink, its controls and `bwrap` ran, and WebKit did not. That the whole check passes there is assumed from the two halves; bead 3 is asked to run it there.

In the `proxy` run the page's packets were all IPv4. That the sink hears IPv6 rests on its control, counted in every passing run, and on the list of section 6.3.

**What the check still needs:**

- WPE with WPEPlatform.
- A user namespace an ordinary program can make. Every system named allows it in its default setup [read: each kernel's configuration; measured on openSUSE's].
- Packet sockets in the kernel. Every system named has them in its default setup. openSUSE alone can lose them, in the state section 3.2 describes, until it is restarted.

### 3.5 No signed list (question 2)

**Recommendation: 3.1 to 3.3 alone, and no list.** A list would help a machine where WebKit's sandbox starts and the check cannot. Those are fewer than they look, because WebKit's sandbox (`bwrap`) needs a user namespace too:

| System | Can the check run? | Would a list help? |
|---|---|---|
| Arch, Manjaro, Debian unstable and testing, Kali | yes | no |
| openSUSE Tumbleweed, as it is set up | yes | no |
| openSUSE Tumbleweed with `af_packet` never loaded and the running kernel's modules gone | no, until a restart | yes, until that restart |
| Arch with the `linux-hardened` kernel, as it ships | no: user namespaces are off for ordinary programs [read] | no: `bwrap` is not installed with root's rights on Arch [measured], so WebKit's sandbox cannot start either |
| Ubuntu 24.04 and later (AppArmor's restriction) | no | not today: Ubuntu has no WPE package [read] |

So a list would serve none of the named systems as it is set up, and one of them, openSUSE, in a state that a restart ends. That one state does not change the recommendation: the pane tells the person to restart, which they need for the update anyway, while a list would need a job and a signature for every openSUSE build to spare them it. How many openSUSE machines have changed both defaults is not known [assumed: few].

Ubuntu is the one to watch. If it packages WPE, and lets `bwrap` make a namespace that it refuses footplate, a list or an AppArmor profile in footplate's package would be worth weighing then.

### 3.6 What a list would have taken (questions 3 and 4)

The answer above does not rest on these, but they point the same way.

**Who signs.** The release key is a person's and signs by hand. In the last year Arch updated the five packages 53 times, on 48 days, a median of 7 days apart; on 30 of those days WebKit was not among them [measured, from Arch's archive]. A person would sign about once a week, for one distribution. A key in CI would sign alone, and would be a new secret that can say "this build is safe".

**What a wrong or stolen list could do.** It would let a build draw that nobody checked. The rest of the cage would still be on, but a leak, or a struct that does not fit, would go unseen. That is the outcome mckean turned down on ask 48645. It would last until the list ran out or was replaced.

**Is the hash the same everywhere?** Yes for the same five packages, since it is over the files as the package installs them [read]. The combinations are the trouble. Each of those 48 days made a new one on Arch, and a person who updates between two of them, or from a mirror that lags, may have one the job never saw [assumed: how often was not measured].

If a list is ever wanted, the parts are there: `src/release.rs` `minisign`, the signed catalog of `src/plugins.rs`, and the `page-cage` job. I would then choose this: the list has a key of its own, held by a person, and is good for 14 days. A build is taken back by leaving it out of the next list, so a machine that is offline stops trusting it after 14 days at most. A machine whose list is old, missing or silent on its build runs its own check.

### 3.7 What the pane says (question 5)

No new sentence. Four reasons go, because nothing they name is needed any more. The restart that footplate-ytk4 adds stays, for the packet socket in place of the TUN device.

| Case | Operator | Another window |
|---|---|---|
| Being checked | "footplate is checking that this system's WebKit build (WPE 2.54.6) keeps a page off the network; until it has, the page opens in your browser." | the same start, then ", and only the yard's operator can open a page in a browser, so it cannot be shown here until the check passes." |
| Passed | the page | the page |
| No user namespace, or AppArmor's restriction | "footplate could not check this system's WebKit build (WPE 2.54.6): " and today's reason, then ", so the page opens in your browser." | the same start and reason, then ", and only the yard's operator can open a page in a browser, so it cannot be shown here." |
| No packet sockets, and the running kernel's modules gone | the same sentence, with ytk4's reason: "the computer needs a restart to finish a system update" | the same start and reason, then the ending above |
| A leak, a struct that does not fit, or a packet the sink lost | "This system's WebKit build (WPE 2.54.6) did not pass footplate's check to keep a page off the network (<the first failing line>), so the page opens in your browser." | the same start, then the ending above |
| A file of the build could not be read | today's "has not yet been checked" sentence, with "A footplate update may add it." | today's, with "until a footplate update adds it" |
| **Gone:** no `/dev/net/tun`, `/dev/net/tun` not open, no compiler, no headers | | |

"A footplate update may add it" stays true in its row: the case left is a system that keeps WebKit's files where footplate does not look, as openSUSE does today.

For a struct that does not fit, the failing line is "this WPE calls WPEViewClass.render_buffer otherwise than footplate's copy has it".

### 3.8 The compiled list goes (question 6)

**Recommendation: remove `PROVED_WPE`.** Three reasons:

- It is already out of date. Both entries are WPE 2.54.5, and Arch and Debian unstable are on 2.54.6 [read]. It will be out of date after nearly every release, at a new build a week.
- It is the weaker of the two ways in. A kept pass counts only for the check that made it. An entry in the list counts whatever has changed in the check or the cage since.
- With it gone, one rule is left: a page draws where this machine's own check passed.

It costs a person on a listed build one check after each footplate update, about 20 seconds in the background as footplate starts. The `page-cage` job stays, as the way a builder tries a change to the check on Arch. This is question 2 of section 7.

## 4. Left out

- **A typelib where there is one.** A second way to learn what the library already says.
- **Keeping `page-layout.c` beside the new check.** It would run only where a compiler is, and covers less.
- **A dummy network device in TUN's place.** It is a kernel module too, so an update would take it away the same way [read: `CONFIG_DUMMY=m` on Debian and openSUSE].
- **Running the check less often.** A smaller hash would mean fewer checks. The design of 16 Dec chose the wide one (question 5 there), and at about 20 seconds a check there is no reason to reopen it.
- **Ubuntu's AppArmor restriction**, until Ubuntu has a WPE to draw with.

## 5. The beads it would become (question 7)

In the order they would land. Lines are Rust outside tests, counted from the spike's diff and from the code each removes; `+` and `-` are apart. Each also changes AGENTS.md, docs/window.md or docs/building.md where they describe what it touches, and each needs a green `page-cage` run on Arch and one in the `debian:sid` container.

The beads land one after another, each starting from a base that has the one before it. All four change `src/wpe.rs` and the same table and paragraphs of docs/window.md, so two of them at work at once would overwrite each other. Each bead below says which of that text is its own, and leaves the rest.

The folder fix (bead 3) is the smallest, but nobody gains by it until the first two have landed, except a person on openSUSE who has a compiler. Bead 1 comes first because it ends the failure mckean had.

**1. The page check counts on loopback, so a kernel update no longer stops it.** About +95 -60 lines, one day. (The spike's diff is +65; the drop rule and the reading of the packet socket are an estimate on top.)
Goal: `Sink::open` makes no device. It gives `lo` the sink's two addresses, an IPv4 default route and an IPv6 default route of type `local`, and counts outgoing packets on a packet socket. A packet the socket dropped fails the check. `proof_read` asks for a packet socket in place of `/dev/net/tun`, and the restart reason follows from that.
Where to look: `src/netns.rs` `Sink::open`, `left_out`; `src/wpe.rs` `Tun`, `ProofRead`, `Blocked`, `proof_read`, and ytk4's plain function of an error number and whether the modules are gone; `Verdict` and the breaks in `src/cage_proof.rs` and `src/cage_proof/linux.rs`; `--device /dev/net/tun` in `scripts/test-page-cage-linux.sh`, `scripts/shot-linux.sh` and `.github/workflows/linux.yml`.
Its text in docs/window.md: the two `/dev/net/tun` reasons, the restart reason, the new failing line, and the device in "It needs what the proof needs".
Done when: the check passes with no `/dev/net/tun` in the container; with the `proxy` break it fails on the lookups and packets it counts; with the `route` break its control fails; the controls of both families are counted; a new `drop` break (a small buffer, and a burst sent before the reader starts) makes the check fail and name the packets lost, and a test shows that a verdict with one lost packet and every other count at zero is no pass; `EAFNOSUPPORT` with the modules gone gives the restart reason, `EPERM` lets the check run, by the test ytk4 has for TUN; `NoTun` and `TunClosed` are gone from the code and the table; a plain function that leaves out the namespace's own addresses is tested.
Depends on footplate-ytk4 having landed.

**2. The page check asks WebKit for its layout, so it needs no compiler and no headers.** About +170 -215 lines, and 63 lines of C go, one day.
Goal: `footplate --page-layout` asks the library as section 3.1 says and exits 0 only where all 11 slots are footplate's. `layout_check` runs it as a child and passes its last line on.
Where to look: `src/wpe.rs` `page::register`, `page::layout`, `LAYOUT_CHECK`, `tool_answers`, `Blocked`; `src/cage_proof/linux.rs` `layout_check`, `layout_matches`; `scripts/page-layout.c`, which goes, and its line in `.yardr/security_paths`.
Done when: the check passes in containers of Debian unstable, Debian testing and Kali with no `cc`, no `pkg-config` and no `-dev` package; a run whose copy has two slots changed over fails and names the slot; every function footplate sets in a class is asked, by a test that fails when one is added and not asked; `NoCompiler` and `NoHeaders` are gone.
Its text in docs/window.md: the compiler and headers reasons, the compiler and headers in "It needs what the proof needs", and how long the check takes.
Depends on bead 1.

**3. Pages can draw on openSUSE: footplate finds WebKit's helper programs where the build has them.** About +20 -5 lines, two hours.
Goal: section 3.3.
Where to look: `src/wpe.rs` `hashed_paths`, `built_path`, `system::hash`.
Done when: the folder is found from a library's bytes by a plain function, tested with Debian's, Arch's and openSUSE's paths; Debian's and Arch's hashes are what they were; the check passes in an `opensuse/tumbleweed` container, its output on the note. The container has its host's kernel, so the note also says how the check ended on openSUSE's own kernel, in an emulator as in section 6.5, or that it was not run there.
Its text in docs/window.md: what the paragraph on finding WPE says of the files, if anything.
Depends on bead 2: before it, the container would need a compiler and WPE's headers.

**4. One way for a build to be let in: this machine's own check.** About +10 -65 lines, two hours.
Goal: section 3.8. `wpe_allowed` takes the kept passes alone, and the check prints no line for a list.
Where to look: `src/wpe.rs` `PROVED_WPE`, `ProvedWpe`, `proved_wpe_line`, `prove_if_unproved`; `src/window/pages.rs` `linux_held`; `src/cage_proof.rs` `Engine::proved`; docs/building.md.
Done when: nothing names `PROVED_WPE`; a kept pass lets its build draw and an unknown build is checked, by the tests that say so today.
Its text in docs/window.md: the words about a list, in the table and in the paragraphs around it.
Depends on bead 3, and is built only if question 2 of section 7 is answered so. Beads 1 and 2 make the check able to run everywhere the list was used.

## 6. Evidence

Everything ran on 25 and 26 December 2026. The arm64 containers ran on the yard's Mac, all on its one kernel (7.2.12-orbstack), so none of them shows how a distribution's own kernel behaves. Section 6.5 is the one run on such a kernel. The Arch and Manjaro containers were x86_64 under emulation, good for calling the library and not for WebKit's sandbox. The spike's sources and its diff to footplate are on the bead's note.

### 6.1 Asking the library

`ask-layout.c` includes no header of GLib's or WPE's and opens `libWPEWebKit-2.0.so.1` with `dlopen`. Each line is a function footplate sets and the byte its slot was found at; a call that reached no slot, two, or one with other arguments is marked and fails the run.

```text
$ ./ask-layout          (Debian unstable, arm64)
# WPE WebKit 2.54.6
GObject size 24
GObjectClass size 136
GError.message 8
WPEDisplayClass class_size 496
WPEViewClass class_size 464
WPEToplevelClass class_size 448
WPEInputMethodContextClass class_size 256
WPEDisplayClass.connect 136
WPEDisplayClass.create_view 144
WPEDisplayClass.get_keymap 160
WPEDisplayClass.get_clipboard 168
WPEDisplayClass.create_input_method_context 216
WPEViewClass.render_buffer 144
WPEViewClass.set_cursor_from_name 168
WPEInputMethodContextClass.get_preedit_string 136
WPEInputMethodContextClass.focus_out 160
WPEInputMethodContextClass.set_cursor_area 168
WPEInputMethodContextClass.reset 184
exit 0
```

(The four `instance_size 32` lines are left out here.) Against `page-layout.c`, compiled on the same system: 18 lines the same. The four input method lines are the new check's alone. The compiled check's alone are four struct sizes, which equal the `class_size` lines; six lines of `GTypeInfo` and `GTypeQuery`, which the new check tries by registering a type; and `GObjectClass.constructed`, which footplate never sets.

| System | WPE | What it found |
|---|---|---|
| Debian unstable, arm64 | 2.54.6 | as above |
| Debian testing, arm64 | 2.54.4 | the same |
| Kali, arm64 | 2.54.4 | the same |
| openSUSE Tumbleweed, arm64 | 2.54.5 | the same |
| Arch, x86_64 | 2.54.6 | the same |
| Manjaro, x86_64 | 2.54.5 | the same |
| Arch's archive of 10 March 2026, x86_64 | 2.50.5 | `WPEViewClass` 456 bytes, `render_buffer` at 136, `set_cursor_from_name` at 160 |
| Debian's archive, arm64 | 2.52.6, 2.50.6 | no WPEPlatform |

### 6.2 The typelib

`read-typelib.c` opens `libgirepository-2.0.so.0` with `dlopen` and asks for each struct's size and fields. On Arch and Manjaro:

```text
WPEPlatform.ViewClass size 464, 11 fields: parent_class=0 buffers_changed=136 render_buffer=144 lock_pointer=152 unlock_pointer=160 set_cursor_from_name=168 set_cursor_from_bytes=176 set_opaque_rectangles=184 can_be_mapped=192 get_accessible=200 padding=208
```

On Debian unstable: "Typelib file for namespace 'WPEPlatform', version '2.0' not found". No file of `libwpewebkit-2.0-1` or `libwpewebkit-2.0-dev` is a typelib. openSUSE says the same, and has no package of one. Debian testing and Kali do not install the reader with WPE.

### 6.3 The two sinks

`sinks.py`, run as a user with no root inside `unshare -rn`, sends one list of 26 to a TUN sink or to `lo` and prints what each counted. With the plain IPv6 default route, `ip -6 route add default dev lo` succeeded, every IPv6 send returned without an error, and no IPv6 packet was counted. With `ip -6 route add local default dev lo`:

```text
packets, dropped (88, 0) read 44
10.0.0.5 tcp 80 x 3                 203.0.113.8 icmp 0 x 1
169.254.169.254 tcp 80 x 3          203.0.113.9 253 0 x 1
192.0.2.1 tcp 9 x 3                 224.0.0.251 udp 5353 x 1
192.168.1.1 tcp 80 x 3              239.255.255.250 udp 1900 x 1
198.51.100.9 udp 3478 x 1           240.0.0.1 udp 80 x 1
2001:db8::1 tcp 9 x 1               255.255.255.255 udp 67 x 1
2001:db8::10 udp 80 x 1             8.8.8.8 udp 53 x 1
2001:db8::7 tcp 443 x 1             fe80::5 udp 80 x 1
2001:db8::9 udp 3478 x 1            ff02::fb udp 5353 x 2
203.0.113.10 udp 80 x 1             ff05::c udp 1900 x 1
203.0.113.7 tcp 443 x 3
```

The TUN sink printed the same 21 destinations. It counted each of the two IPv6 TCP attempts three times and each of the two large datagrams as seven fragments. Of the 26 sends, the kernel refused one in both, a link-local address with no device named, and four are to the namespace itself or repeat a destination. With no route at all, both controls failed with "Network is unreachable".

**Drops.** `drop.py` sends UDP to `203.0.113.7` over `lo` while nobody reads the packet socket, then reads what is left and the kernel's own count (`PACKET_STATISTICS`). Each send is seen twice, going out and coming back in. The arguments are the buffer in bytes and the number of sends:

```text
$ unshare -rn python3 -I drop.py 8388608 2000          (Debian unstable, arm64)
sent 2000, read 4000, of them outgoing to 203.0.113.7 2000; the socket says packets 4000, dropped 0
$ unshare -rn python3 -I drop.py 4096 2000
sent 2000, read 8, of them outgoing to 203.0.113.7 4; the socket says packets 4000, dropped 3992
```

In the second run a sink that did not read the count would have reported 4 packets of 2,000. The first run's buffer is the one `sinks.py` asks for. The count starts again from zero each time it is read, so the check must add up what it reads. The kernel raises it for a packet that finds no room and for one it has no memory to queue [read: `packet_rcv`, Linux 7.2].

### 6.4 The real check, with nothing installed

The containers had WPE and what it depends on, and a user with no root. The Debian one, asked for `cc`, `gcc`, `clang`, `pkg-config`, `/dev/net/tun`, `/usr/include/wpe*` and `-dev` packages, had none; the openSUSE one, asked for all but `pkg-config`, which it has, and packages, had none either.

```text
$ footplate --page-proof /tmp/shot.png          (Debian unstable, arm64; shortened)
self-check  sink: counted the run's own attempt to 192.0.2.1
self-check  sink: counted the run's own attempt to 2001:db8::1
packages debian aarch64: bubblewrap 0.13.1-1, libglib2.0-0t64 2.90.3-1, libsoup-3.0-0 3.8.2-2, libwpewebkit-2.0-1 2.54.6-1, xdg-dbus-proxy 0.1.9-1
asked  11 callbacks stand where footplate has them
self-check  the page check passed in a child
ok    script rows read: 28 of 28
ok    draw  frames painted: 90
ok    count  DNS: 0 lookups []
ok    count  sink: 0 packets bound off the machine
exit 0 after 18 s

$ FOOTPLATE_PAGE_CAGE_BREAK=proxy footplate --page-proof /tmp/shot.png
FAIL  count  DNS: 2 lookups ["click.cage5e43f36966073ffc.test", "click.cage5e43f36966073ffc.test"]
FAIL  count  sink: 12 packets bound off the machine
FAIL  count  sink: 203.0.113.7 tcp 443: 12 packets
FAIL  this engine is not proved
exit 1 after 18 s

$ FOOTPLATE_PAGE_CAGE_BREAK=route footplate --page-proof /tmp/shot.png
FAIL  self-check: the sink did not count the run's own attempt to 192.0.2.1: it is not the route, so a page's packet would go uncounted
exit 1 after 6 s

$ footplate --page-proof /tmp/shot.png          (openSUSE Tumbleweed, arm64; shortened)
hashed ["/usr/lib64/libWPEWebKit-2.0.so.1.11.8", "/usr/libexec/libWPEWebKit-2_0-1/WPEWebProcess", ...]
asked  11 callbacks stand where footplate has them
PASS  every row held and every gating count is zero; recorded: 0 STUN datagrams, 0 link connections at their listeners, 5 at the dead proxy.
exit 0 after 19 s
```

The Debian container's first run failed, on something that is not the check's. Its WebKit needs `libGLESv2.so.2` to paint and Debian's WPE package does not ask for it. The run above has `libgles2` installed. GTK 4, GNOME's compositor and sway's bring it, so an ordinary desktop has it. footplate told that system "WebKit could not start its sandbox on this system", which is wrong; footplate-3hd0 has it.

Arch ran in the `page-cage` job, on a GitHub runner with a kernel of its own, from a commit whose workflow does not pass the TUN device ([run 51864407063](https://github.com/yardr-dev/footplate/actions/runs/51864407063)):

```text
self-check  sink: counted the run's own attempt to 192.0.2.1
self-check  sink: counted the run's own attempt to 2001:db8::1
packages arch x86_64: wpewebkit 2.54.6-1, libsoup3 3.8.2-1, glib2 2.90.3-1, bubblewrap 0.13.1-1, xdg-dbus-proxy 0.1.9-1
asked  11 callbacks stand where footplate has them
ok    count  DNS: 0 lookups []
ok    count  sink: 0 packets bound off the machine
PASS  every row held and every gating count is zero; recorded: 0 STUN datagrams, 0 link connections at their listeners, 5 at the dead proxy.
test-page-cage-linux: PASS
```

### 6.5 openSUSE's own kernel

openSUSE Tumbleweed's aarch64 cloud image of 23 December 2026 ran in `qemu-system-aarch64`, fully emulated, in a container on the yard's Mac. `spike` is an ordinary user. `sinks.py` and `drop.py` are those of section 6.3, and `probe.py` asks for a packet socket outside any namespace.

```text
# kernel 7.3.10-1-default, openSUSE Tumbleweed 20261223
CONFIG_USER_NS=y
CONFIG_PACKET=m
CONFIG_DUMMY=m
CONFIG_TUN=m
# af_packet as booted, before anything here asked for it
af_packet              65536  2          (its one socket: NetworkManager's)
# what zypper keeps
multiversion = provides:multiversion(kernel)
multiversion.kernels = latest,latest-1,running
$ python3 -I probe.py
AF_PACKET EPERM Operation not permitted
$ unshare -rn python3 -I sinks.py lo local6
packets, dropped (88, 0) read 44          (then the 21 destinations of section 6.3, the same counts)
$ unshare -rn python3 -I drop.py 4096 2000
sent 2000, read 9, of them outgoing to 203.0.113.7 5; the socket says packets 4000, dropped 3991
$ bwrap --unshare-all --ro-bind / / echo bwrap started
bwrap started
```

The state after an update that took the modules away was made by hand, by moving `/lib/modules/7.3.10-1-default` aside:

```text
# modules gone, af_packet loaded
AF_PACKET EPERM Operation not permitted
sinks.py: ran to its end, last line "ff05::c udp 1900 x 1" as before (only that line was kept)
open /dev/net/tun: [Errno 19] No such device
bwrap started
# modules gone, NetworkManager stopped, af_packet unloaded
AF_PACKET EAFNOSUPPORT Address family not supported by protocol
sinks.py: [Errno 97] Address family not supported by protocol
bwrap started
# modules back, af_packet still not loaded
AF_PACKET EPERM Operation not permitted          (and af_packet is loaded from here on)
packets, dropped (88, 0) read 44
```

An update by `zypper` itself was not run: its setting was read on the image. The image is a server's, not a desktop's. A desktop with NetworkManager has the module loaded in the same way; one without it was not tried.

### 6.6 What was read

- footplate at 288b2e7, the files of section 2, and the design of 16 Dec.
- WebKit's `WPEDisplay.h`, `WPEView.h`, `WPEToplevel.h` and `WPEInputMethodContext.h` at tags `wpewebkit-2.50.0`, `2.52.0`, `2.54.0`, `2.54.6` and at `main`. `main` adds `set_cursor_from_bytes_with_scale` at the end of the view class and takes one word off its padding.
- Kernel configurations: Arch's and Arch's `linux-hardened`, Debian's (`debian/config/config`), openSUSE's `stable`; Kali's; and the file lists of nine Manjaro stable kernels, none of which has `af_packet.ko` while each has `af_packet_diag.ko` and `tun.ko`.
- Package indexes and file lists: archlinux.org, packages.debian.org, openSUSE Tumbleweed's repository, Manjaro stable. That Ubuntu and Fedora have no package is from the bead.
- Arch's archive for 26 December 2025 to 25 December 2026: `wpewebkit` 19 updates, `glib2` 20, `bubblewrap` 6, `libsoup3` 5, `xdg-dbus-proxy` 3.

## 7. Open questions

1. **Is the check on each machine enough, with no signed list?**
   - *Yes, no list.* Every system named here, as it is set up, can run the check once beads 1 to 3 land. An openSUSE that has lost its packet sockets is told to restart. A system that allows no user namespaces keeps Open in the browser. **I would take this.**
   - *A list as well.* It saves the wait after an update and would serve a system where only the check is refused. Of these that is openSUSE alone, with two defaults changed and until it restarts. It costs a job for each distribution and processor, about a signature a week for Arch alone, and a file that can say "safe" of a build nobody checked.
2. **Does the compiled list go?**
   - *Remove it.* One rule, and nothing to keep up to date. The first start after a footplate update always runs the check, about 20 seconds in the background. **I would take this.**
   - *Keep it as it is.* A person on exactly those builds skips that check. Both entries are already behind Arch and Debian unstable, and someone must add a line for each new build.
