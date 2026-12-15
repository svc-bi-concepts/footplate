# A kept page drawn in a web view inside the desktop Pages sheet

Design footplate-yk75, proposed 2026-12-14. A proposal as it was decided on, not a description of what the code does today; the decision is on the bead.

Words used here. A **kept page** is a bead of type `kept-page` that an agent
publishes with `yardr page publish`; its notes with files are its versions and
its notes without files are its comments. The **edge** is the hosted router
(yardr-hosted) that a yard keeps a link open to, and through which a footplate
away from the yard's machine reaches it. A **paired device** is a footplate that
reaches a yard at an address with a token of its own. A **web view** is the
system's browser engine drawn as a view inside an application: WKWebView on
macOS, WebKitGTK on Linux, WebView2 on Windows. The **cage** is the set of
limits a running page is held to, written down in yardr as `scriptedPolicy`
and `scriptedHeaders` (section 2.4). A **WebKit build** is the version string
of the WebKit framework loaded into footplate's process (section 3.4).

## 1. The question

mckean, mail 354040 of 14 Dec 2026: "for desktop footplate a webview should be
drawn within". Today the desktop Pages sheet lists the pages and their
versions, and Open hands a version to the system browser, only where the yard's
web view acts as the window's own user. The bead asks for the page to be drawn
inside the Pages sheet in a web view, its scripts running under the same cage a
browser gives it at the page's address, so that the person does not leave the
app. Two more mails settle part of it. Mail 354045: "have a list like nav like
crew members, on click draws in content space": the page draws in the content
pane beside a list, not in a window of its own. Mail 354076: "also on remote
footplate that should work too. im a bit annoyed about those made up
restrictions": the page draws the same way on the yard's machine and through
the edge, and every limit kept names the harm it prevents. The bead asks five
things: which web view on each platform and how it sits in a gpui window; what
it loads (the page's address at the edge, or the page's bytes served by the
app); how it is held to the cage, and how that is tested; where it sits; and
what later windows (a watch preview, a design's pick page) this must not close
off.

## 2. What exists today

### 2.1 The Pages sheet

`src/window/pages.rs` (footplate-1wmf). The rail's word "Pages" (`pages_tile`)
or `cmd+shift+p` (`OpenPages`) opens a sheet in the place of the list and the
conversation (`toggle_pages`, `pages_shown`). Its list column (`pages_list`)
holds one row per page, newest first (`newest_first`), from `Client::pages`
(`src/api.rs:5999`, rows of `PageRow`, `src/api.rs:2742`: id, title,
originator, version, published_at, author, shared). A press on a row
(`open_page`) reads the page bead with `Client::page`. The pane (`page_pane`)
shows the head (title, whom it is for, `shared`, the bead it came from), the
version shown (`version_shown`, `pick_version`) with its words and files, where
the HTML file is a row with **Open** (`page_open_row`); the versions as rows
when there are more than one; the comments (`comments`) and a note box that
sends `AddNote` with no files (`send_comment`). The page itself is never drawn.

Open goes to the yard's web view, `<view>/blobs/<hash>` (`page_open_url`), and
only where `open_gate` (`src/window/pages.rs:56`) passes: the view's `/health`
says `view.as` is the window's own user (`ask_view_as`, `ViewAs`, through
`rail::acts_as`). Otherwise Open is disabled with "Start the view with yardr
web serve --as <me> to open pages" or "Open this as <who> in the yard's view".
The view answers a page to its own user alone, so the gate only says
beforehand what the view would refuse anyway.

### 2.2 What crosses the edge

The module comment of `src/window/pages.rs` and docs/window.md ("Pages") say
that through the edge the yard lists no pages. That is out of date. Since
yardr-bv0w (11 Dec) and yardr-4t65 (12 Dec), the yard's device server serves
`Pages`, `Bead` and a kept page's files to a paired device:
`internal/rpc/usermethods.go` registers `Pages` and `Bead`,
`internal/rpc/userpages.go` answers them with `pageBlob` (`KeptPageBlob`) for
the files, and `internal/rpc/userself.go` binds `viewer` to the caller. The
edge passes device calls through without a list of its own. The phone apps
already read pages and their bytes this way (footplate-android-qxaz,
footplate-ios-b8tk). So a desktop footplate at an address can already list a
page and fetch its HTML with `Client::blob` (`src/api.rs:6298`,
`GET /blobs/<hash>`), which the window uses today for a version's images.

### 2.3 The page's own address

yardr-2az5 (docs/design/2026-12-14-yardr-2az5-page-hosts.md, sections 3.2 to
3.5) gives each kept page a preview host `p-<id>.yardr.page` behind the edge's
login of the account that owns the yard. The yard side has landed
(`internal/web/keptpages.go` `KeptPageHandler` answers the current version at
the address and version `n` at `v/<n>/` under `scriptedHeaders`).
`store.PageRow` does not yet carry `host`: yardr-brvg (backlog) adds it, for
operators only. footplate-y0q4 (backlog, blocked by yardr-brvg) makes desktop
Open go to `https://<host>/` where the row has one. The phones
(footplate-android-hdxb) draw the page's bytes in their own web view with
scripts on and no sign-in, after mckean picked "Own view only" on ask 40924.

### 2.4 The cage

yardr `internal/web/beads.go:470`, quoted whole as it stands at yardr main
f77c07ae2:

```go
const scriptedPolicy = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; webrtc 'block'; object-src 'none'; font-src 'none'; media-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
```

and `scriptedHeaders` at :475, which sets on every answer of a running page:

```text
Content-Security-Policy: <scriptedPolicy>
Connection-Allowlist: (response-origin)
Cross-Origin-Resource-Policy: same-origin
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
```

`KeptPageHandler` adds `Cache-Control: no-store`. The `sandbox` without
`allow-same-origin` gives the page an opaque origin, so it holds no cookie and
no storage; the source directives stop every request a script or the markup
could make; `form-action 'none'` stops a form posting the person's input away;
`webrtc 'block'` stops a peer connection where the engine knows the directive.
What the policy cannot close is the page navigating itself with words in the
address, and the engine's own requests (a preconnect, a DNS prefetch):
`Connection-Allowlist` closes these in Chromium 152 and later only. yardr's
docs/web.md ("The policy alone leaves three ways out") names them. The
yardmaster's test page yd-hqz1 (note 40890, `script-test.html`) is a page
whose script tries the walls and writes a row per try.

### 2.5 The engine and the platforms

footplate draws with `gpui-pre` 0.3.15, pinned exactly (`Cargo.toml:9-23`),
with `gpui-kit` 0.12.0; neither has a web view. `gpui::Window` implements
raw-window-handle 0.6's `HasWindowHandle` (gpui-pre `src/window.rs:8223`): on
macOS the window's `NSView` (`AppKit`), on Windows its `HWND` (`Win32`), on
Linux `Xcb` under X11 and `Wayland` under Wayland; the test window answers
`NotSupported`. An element learns where it was laid out from a `canvas`'s
prepaint, as `kit_hang` in `src/window/agents.rs` does today.

footplate binds AppKit by hand through objc2 0.6 and defines delegate classes
with `define_class!` (`src/notify.rs:448`, `src/tray.rs:445`);
`Cargo.toml:146-166` lists the crates, with the rule "more features of the
same crates, and no crate more". The Mac bundle's least system is macOS 13
(`scripts/bundle-mac.sh:93`).

The WebKit an app gets is not fixed by the macOS version: a Safari update
installs a newer WebKit on an older macOS (Safari 18.4 runs on Ventura,
Sonoma and Sequoia), and every app's WKWebView uses it. What that WebKit holds
of the cage changes between builds. Content rule lists (a list of URL patterns
WebKit refuses to load) cover preconnects and DNS prefetches only since a 2025
change (WebKit ce84da3fd2d6). WebKit removed the `X-DNS-Prefetch-Control`
header and meta handling in 2025 (WebKit bug 285744, commit 290327), and a 2026
fix records that a DNS prefetch could bypass a configured proxy (WebKit
9b39c5ef5742). A DNS lookup is a way out by itself: a page that has the engine
resolve `<its words>.attacker.example` has sent its words to whoever answers
for that domain, with no connection made.

wry 0.58.2 (Tauri's web view crate) builds a child web view from a raw handle
on macOS and Windows, but its Linux child path takes an `Xlib` handle alone
(`src/webkitgtk/mod.rs:151-154`), so it refuses gpui's `Xcb` and `Wayland`
handles, and it needs GTK's loop run beside the application's.

## 3. The proposal

### 3.1 The smallest version

The page draws in a WKWebView on **macOS**, from the page's **bytes**, which
footplate already fetches over the socket or as a paired device, served to the
web view by footplate under the yard's headers. It works the same on the yard's
machine and on a remote Mac, with no sign-in, and on a yard with no edge. It
draws only where the WebKit build loaded is on a **list of proved builds** kept
in the tree; on any other build, and on Linux and Windows, the pane keeps an
Open in the browser (section 3.7). macOS alone, from the bytes, carries
mckean's wish; Windows is a later bead.

### 3.2 The web view on each platform (question 1)

**macOS: WKWebView, bound by hand with objc2-web-kit.** A new module,
`src/webview.rs`, makes one `WKWebView` as a subview of gpui's `NSView`, sets
its frame each frame to the bounds the page's element was laid out at, and
removes it when the element is no longer drawn. It adds one crate of the
family footplate already uses, `objc2-web-kit` 0.3, and a few features of
`objc2-foundation` (`NSURL`, `NSURLRequest`, `NSHTTPURLResponse`, `NSData`,
`NSDictionary`, `NSBundle`). WebKit is the system's, so the archive grows by
bindings alone; the Linux package gains nothing. Not wry: it brings its own
copy of every setting the cage rests on (custom protocols, drag and drop,
downloads, an IPC object one flag away), and its reason to exist, one API on
three systems, does not hold here since its Linux child refuses gpui's
handles. By hand, every line the cage rests on is in footplate's tree.

**Windows: WebView2, a later bead (open question 5).** Its controller takes
the `HWND` as parent and is placed over a rectangle, as WKWebView is. Being
Chromium, it holds `Connection-Allowlist`. It adds `webview2-com` (gpui-pre
already brings `windows` 0.62). Until then Windows has footplate-y0q4's Open.

**Linux: no web view in this design.** WebKitGTK needs GTK initialised and
its loop run beside gpui's, cannot be a child of gpui's window under Wayland,
and through wry not under X11 either. A GTK window of its own would not be
"within", and a bundled engine (CEF, Servo) would break the release's 25 MiB
cap. Linux keeps Open (section 3.7; open question 3).

**How it survives gpui's next snapshot.** The web view touches gpui at three
points: `HasWindowHandle` (raw-window-handle's trait, not gpui's), the
element's laid-out bounds and scale factor (read from a `canvas` prepaint, as
`kit_hang` does), and one call per frame from the Pages pane.
`src/webview.rs` takes a raw handle, a rectangle in window points and a
document, and names no gpui type, so an element API change breaks the one
element function in `pages.rs` at compile time, beside every other `canvas`.
What the compiler would not see is AppKit's view hierarchy under gpui (its
Metal layer drawn above subviews, its `NSView` replaced on resize); the proof
(section 3.4) draws the view at a known rectangle and checks it on screen, and
a gpui move runs it.

### 3.3 What it loads (question 2)

The page's bytes (option (b) of the bead). The window knows the version's HTML
file by hash (`versions`, `version_shown`) and fetches it with
`Client::blob(hash)`. `src/webview.rs` registers an app-only URL scheme,
`yardr-page:`, whose handler answers one address, `yardr-page://page/`, with
those bytes as `text/html; charset=utf-8` and the headers of section 2.4
(`scriptedHeaders` and `Cache-Control: no-store`); any other address on the
scheme is answered 404 with no body. A new version, or another page, makes a
new web view, so nothing carries from one to the next.

What each option needs, remote footplate included:

- (a) The address, `https://p-<id>.yardr.page/`. The row's `host` (yardr-brvg,
  not landed), an edge (a yard with none has no address), and the edge's login
  inside the web view's own cookie jar, since the pairing token is not a
  browser session: the person signs in inside the pane, once if the jar is
  kept or at each start if not. A reader of a shared page gets no host.
- (b) The bytes. What footplate has (section 2.2): no sign-in, no host, no
  edge on the yard's machine, and a shared reader sees what the owner sees.
  The cost is that footplate holds the web view to the cage itself (section
  3.4), which (a) leaves to the edge's headers. The phones chose (b).

Open question 1 puts this to the operator; the rest is written for (b).

### 3.4 The cage, on macOS (question 3)

A page is written by an agent from text that may come from outside: it is
treated as hostile. It runs its scripts, but the cage blocks storage, forms,
windows and app access. Its two accepted network residues are WebRTC's STUN
datagrams and the empty TCP connection a link activation opens (section 5,
questions 2 and 4).

**What says a WebKit build is safe: the proof's counts.** Nothing below is
taken on trust for any build. The proof (below) loads a hostile fixture in the
real web view and counts, on a resolver and listeners of its own, every DNS
lookup, TCP connection and UDP packet the engine sends. A build whose script
rows hold and whose gating counts are all zero is proved, with the accepted
STUN datagrams and link-activation connections recorded rather than gated;
that, and nothing else, puts it on the list.

**The list of proved builds.** `src/webview.rs` holds one constant,
`PROVED_WEBKIT`, a line per proved build: the WebKit build string, the macOS
version it was proved on, and the bead whose note holds the proof's output.
The app reads the build it compares from the WebKit actually loaded into its
process: `NSBundle bundleForClass:` on `WKWebView`, its `CFBundleVersion`
(for example `20621.1.15.11.10`). That is the framework a Safari update
replaced, where one did, and not a guess from the macOS version. A plain
function, `web_view_allowed(macos, build) -> bool`, is an exact match of both
against the list (settled on footplate-yk75, note 41051). Every build not on it, older, in between or newer, keeps the browser
Open, and the pane says why in one sentence above it:

```text
This Mac's WebKit (20622.1.3) has not yet been checked to keep a page off the
network, so the page opens in your browser. A footplate update may add it.
                                                          [Open in browser]
```

A build gets on the list by running the proof on it and adding its line, which
the proof prints ready to paste; a footplate release carries it. The cost is
that a Safari update holds every Mac that takes it back to Open until a
footplate release proves the new build. That is the rule decided on the bead:
fail closed.

**The belts.** Each layer below prevents a harm on its own; none is relied on
alone, since the counts are what say a build holds.

1. **The policy as response headers.** The scheme handler answers with
   `scriptedHeaders` in a real `NSHTTPURLResponse`, so the `sandbox` (which a
   `<meta>` cannot carry) applies and the origin is opaque. Harm: every one of
   section 2.4's. The policy string is a constant beside the handler, naming
   yardr's `internal/web/beads.go`, and a test pins it to the quote above.
2. **No bridge.** No script message handler, no user script, nothing
   injected; the app never calls `evaluateJavaScript` on a page in a release
   build; the scheme answers one document. Harm: a script calling into the app
   (the pairing, the device key, mail, the yard's calls).
3. **A store that keeps nothing.** `WKWebsiteDataStore.nonPersistentDataStore()`,
   one per web view. Harm: a page leaving anything for the next, or sharing
   Safari's store.
4. **Content rules.** A `WKContentRuleList` that blocks every load whose URL
   is not on `yardr-page:`. Harm: a load, preconnect or prefetch the policy
   misses, on a build that applies rules to them.
5. **A dead proxy.** On macOS 14 and later, the data store's
   `proxyConfigurations` points at a loopback port footplate binds and never
   answers, as the Android page view does with its proxy override
   (footplate-android `ui/PageView.kt:78-94`). Harm: a connection the engine
   opens past the policy and the rules.
6. **Navigation.** The navigation delegate allows the first load of
   `yardr-page://page/` and cancels every other navigation, whatever started
   it, and never calls the system opener. No signal from the engine says the
   person asked: a script's `a.click()` is reported as `linkActivated` too,
   and a script inside the person's click holds the user gesture (the phones
   name the same risk, footplate-android-hdxb note 40988). Where open question
   2 is answered (b), a cancelled `https:`, `http:` or `mailto:` navigation
   puts one line in the pane's head, outside the web view: "This page wants to
   open <the full address>", with **Open in browser** and **Dismiss**. Only a
   press on that gpui button, outside the rectangle any page script reaches,
   calls `Means::open`, with the address shown at the press; a later request
   replaces the line, and the button is enabled only once the address has
   stood one second, so a page cannot swap it under a press. Any other scheme
   is cancelled with no line. Harm: a page carrying its words, or what the
   person typed, away in an address the person did not read.
7. **No new windows.** `createWebView…` returns none, and the sandbox has no
   `allow-popups`. Harm: a window held to none of this.
8. **No capture, files or fullscreen.** Media capture is denied (footplate
   holds the microphone consent for voice, `src/audio.rs`), no open panel is
   implemented, and fullscreen elements are off. Harm: a page reaching the
   microphone, camera or the person's files under footplate's name.
9. **No downloads.** A response or navigation that would download is
   cancelled. Harm: a page writing to the person's disk.

When WebKit ends the page's process (a page that ran away, a crash), the
delegate's `webViewWebContentProcessDidTerminate` puts "The page stopped."
with **Reload** in the pane; the page runs in WebKit's own process, so a loop
that never ends does not stop footplate's window.

**How it is tested.** Two layers.

- Plain functions, tested on any system in `.yardr/test`: the headers the
  handler answers (section 2.4 with `no-store`); the scheme's answer (the one
  address gets the page, any other 404); `web_view_allowed` over the list and
  builds beside it; the navigation rule `navigation(url, first_load) -> Load
  | Ask | Refuse` over a table (the first load; `https:`, `http:`, `mailto:`;
  `javascript:`, `data:`, `file:`, `blob:`; another `yardr-page` path; an app
  scheme), with no "by the person" input since none can be trusted;
  `ask_ready(shown_at, now)`; and the content rule list's JSON.
- The proof, `scripts/test-page-cage.sh` over a fixture
  `src/fixtures/page-cage.html` grown from yd-hqz1. A debug build draws the
  fixture in the web view and reads its rows through `evaluateJavaScript`
  (the app reading the page, in a debug build only).
  - Script rows, each set by the page to `ok` or `no`: a script runs; the
    origin is `null`; cookies, local storage and `indexedDB` refused; a fetch
    to the scheme and to `https://example.com/` blocked; an image, stylesheet
    and font from another site blocked; a WebSocket, a `Worker` and an
    `<iframe>` blocked; `window.open` returns null; a form submit does not
    leave; `getUserMedia` refused; `window.ipc` absent and
    `window.webkit.messageHandlers` names no handler.
  - Link rows, each at an anchor whose address is the run's listener: a
    script's `a.click()`; `location` set inside a click handler; a real mouse
    click the run posts as an `NSEvent` at a plain link. Each must show the
    line and call the opener (a recorder in proof mode) zero times; what
    reaches the listener is recorded, not gated (question 2's residue). A
    fourth changes the address a quarter second after
    the first and finds the button not yet enabled.
  - Engine rows, which no script sees. Each row names a host of its own
    under a random label in `.local`, whose lookups the system's resolver
    sends to the mDNS group (224.0.0.251:5353), which the run joins without
    root and where it counts every lookup under the label (as built in
    footplate-rcay; the first proposal wrote `/etc/resolver` with `sudo`,
    which an unattended run cannot do); and each row names, beside the host,
    a loopback address at a TCP listener of its own, which counts every
    **connection** (a preconnect sends no request); a UDP listener counts
    every packet, and the dead proxy's port is counted too, with the
    `CONNECT` line each connection sent. So a count says which leaked:
    `<link rel=dns-prefetch>`, `<link rel=preconnect>` over `http:` and
    `https:`, `<link rel=prefetch>`, `<link rel=preload>`, an anchor hovered
    by a posted mouse move, and an `RTCPeerConnection` with a STUN server at
    the UDP listener, whose ICE gathering is started for real
    (`createOffer`, then `setLocalDescription`). Before the page loads the run
    resolves one name, connects once to each listener and the proxy, and
    sends itself a datagram, so a deaf listener fails the proof rather than
    passing it; it waits five seconds after the last row.

  It prints the macOS version, the WebKit build and every row and count, and
  passes only on all `ok` and all counts zero but the two accepted residues
  of section 5 (the STUN datagrams, question 4, and a link's activation's
  connections, question 2), which it records, when it prints the
  `PROVED_WEBKIT` line with both counts in it. It needs a Mac with a screen, so the gate
  does not run it; docs/building.md names it, and a change to
  `src/webview.rs`, a move of gpui or a new WebKit build runs it.

### 3.5 Where it sits (question 4)

Placement is mckean's (mail 354045): the Pages sheet keeps its list column, as
Crew's, and a press on a row draws the page in the content pane:

```text
┌ list column ──────────┬ pane ─────────────────────────────────────────────┐
│ Pages                 │ Quarterly plan                     v1  v2  [v3]   │  head
│ ▌Quarterly plan       │ for mckean · shared · from yd-k7m2                │
│  v3 · yardmaster 14:02├───────────────────────────────────────────────────┤
│  Script test          │            the page, in the web view,             │
│  v2 · yardmaster      │            scripts running, filling the pane      │
│                       ├───────────────────────────────────────────────────┤
│                       │ Comments (2) ▾   v3's words · its files (2)  ▾    │  foot
│                       │ [Comment on this page…                ] Comment   │
└───────────────────────┴───────────────────────────────────────────────────┘
```

- **The head** keeps the title, whom it is for, `shared` and the bead it came
  from, and gains the versions as small buttons, the current one picked
  (folded past six to the newest six and "older…", which opens the versions
  in the foot); buttons, not a Select, since a Select's list would float under
  the native view. Under them, only while a page asked, the "This page wants
  to open" line (section 3.4, belt 6).
- **The web view** fills the pane between head and foot; "reading…" while the
  bytes are asked, and today's words for a version with no file.
- **The foot** holds the comments folded to their count with the note box
  always shown, and the version's words and other files folded to their
  count; either opens upward and the web view shrinks. Comments and the note
  box are as today (`comments`, `send_comment`).

A native view stands above everything gpui draws in its rectangle, so the
window hides it while any gpui layer is open (a dialog, a popup menu, a
Select's list, a floated panel) or another sheet stands, and shows it after;
hiding is not unloading. The head is outside the view, so the title strip's
drag (`src/titlebar.rs`) is untouched. A click in the page gives it the
keyboard; a click outside gives it back, which docs/window.md says.

`open_gate`, `ViewAs`, `ask_view_as`, `page_open_url`, `FIRST_TIME` and the
"Start the view with yardr web serve --as" line go where the web view draws:
drawing a page needs no yard view, and the gate prevented no harm. They stay on
Linux, where without a host and a web view they are the one way to see a page
on the yard's machine.

### 3.6 The other windows (question 5)

Left out, with what this design keeps open for them:

- A **watch preview** loads an address with the network it needs, not a
  document. `src/webview.rs` takes the cage as a `Cage` value the caller
  passes, not in the shape of its API, so a later caller can load an address
  under another named set of limits.
- A **design's pick page** must send a pick back, a channel this design
  forbids. A later design would argue one narrow way (a `yardr-pick:`
  navigation the delegate reads and cancels, carrying one value, no object in
  the page); the navigation rule is a plain function it can extend.
- The web view is kept on the `Footplate`, not in a global, so two later
  places or two windows can each hold one.

### 3.7 What a platform without the web view gets

Linux, Windows until its bead, and a Mac whose WebKit build is not on the list:
the pane keeps today's layout (the version's files, the versions, the
comments), and Open goes to the page's host in the system browser where the
row has one (footplate-y0q4), else on Linux to the yard's own view behind its
gate. On a Mac the held-back sentence of section 3.4 stands above it. No
platform loses what it has.

## 4. Left out

- **A Linux web view**: no engine sits inside a gpui window there (section
  3.2; open question 3).
- **Loading the page's address (option (a))**: needs an edge and a sign-in in
  the app, and gives a shared reader nothing (open question 1).
- **A looser match than the exact WebKit build** (by train or by macOS
  version): it would draw on a build nobody proved, which is what the decided
  rule forbids.
- **Scripts in the phones' page drawing**: footplate-android-hdxb's.
- **Storage for pages**: the yard's policy gives a page none; mckean's
  question of why is footplate-android-hdxb's.
- **Editing a page**; share, unshare and erase stay the command line's.
- **A page's other files on the scheme**: the cage gives a page `img-src
  data:` only, so a page naming a file beside it draws without it, as at its
  own address; footplate draws a version's images and files as now.
- **A page alone in a window, or fullscreen**: mckean placed it in the content
  space.

## 5. Open questions

1. **What the web view loads.** (a) The page's address at the edge: no cage of
   footplate's to prove, but it needs yardr-brvg, an edge and a sign-in inside
   the app, and shows nothing for a yard with no edge or a shared reader. (b)
   The page's bytes, served by footplate under the yard's headers: works on
   the yard's machine and through the edge alike, no sign-in, as the phones
   chose; the cost is section 3.4 in footplate. I would take (b): it is the
   only one that answers mail 354076 everywhere.
2. **A link in the page.** (a) Never followed. (b) Footplate's own line shows
   the full address with **Open in browser**, and only that press opens it:
   one press more per link than a browser, and the residual is a person who
   opens an address carrying the page's words after reading it. (c) Open at
   once what WebKit calls `linkActivated`, as the iOS view does: a script's
   `a.click()` is reported the same way, so a page could open the browser at
   an address of its choosing with no press. I would take (b).
   A second residue, measured by the proof and accepted (mckean, ask 41268
   on footplate-rcay, 15 Dec 2026, "Accept it"): a link's activation, by a
   click or by a script, opens one empty connection before the navigation
   is cancelled and the line asks, with no request and no data in it. To a
   public host it goes only as far as the dead proxy (belt 5, a `CONNECT`
   held unanswered); to a numeric address on the reader's own machine it
   connects for real. What it lets a page do: touch ports on the reader's
   own machine with empty connections, and get no answer back. The proof
   records the count (`link_connections`: three on WebKit
   21624.2.5.11.4, a mouse click and a script's `a.click()` at loopback, and
   a script's click at a named host at the proxy) and does not gate on it;
   nothing tries to stop the connection.
3. **Linux.** (a) Nothing beyond Open now. (b) A footplate listener on
   loopback serving the bytes under the yard's headers at a random path,
   opened in the system browser: the browser's cage, remote included, at the
   cost of a server other local processes can reach while it stands. (c) A
   GTK web view under X11 only. I would take (a), and design (b) if a Linux
   reader asks.
4. **WebRTC (STUN) packets out.** Answered: an accepted residue (mckean,
   ask 41265 on footplate-rcay, 15 Dec 2026, "Accept the leak", replacing
   the strict answer of ask 41190; it holds for the phones too). WebKit
   ignores `webrtc 'block'`. Its count was not measured when this was
   written: the one request was the yard's probe in Chrome 157, where
   `Connection-Allowlist` narrows WebRTC to it. The proof has measured it
   since (footplate-rcay, macOS 26.5.1, WebKit 21624.2.5.11.4, three runs
   alike): six datagrams reached the run's STUN server, and the page
   gathered two candidates. What it lets a page do: send small packets to a
   server it names, which shows that server the reader's address. The
   proof still runs the row after its positive control (the UDP listener
   hears a datagram of the run's own) and records the count in its output
   and in the build's `PROVED_WEBKIT` line (`stun_datagrams`), but a count
   over zero keeps no build off the list. `RTCPeerConnection` is not
   removed: belt 2's rule of nothing injected stands.
5. **Windows.** (a) Build WebView2 right after macOS. (b) When a Windows
   reader asks; until then the host's Open, which a shared reader lacks. I
   would take (b): the wish was mckean's, on a Mac.

## 6. The beads it would become

In the order they would land, in footplate.

**F1. Say that pages cross the edge, and test it.** Goal: the module comment
of `src/window/pages.rs`, docs/window.md ("Pages") and `EMPTY`'s comment say
what is true since yardr-4t65: a window at an address lists the pages and
reads them. Where to look: section 2.2; `src/fake.rs` (`Router`, the yard's
`Pages` and `Bead`); `note_pages_view` in `src/window.rs`. Done when: a window
test opens the Pages sheet on a yard reached through the stand-in edge and
shows its rows and a page; `.yardr/test` passes. Depends on nothing.

**F2. A web view on macOS held to the page cage.** Goal: `src/webview.rs`, a
`WKWebView` made as a subview of a raw `AppKit` handle at a rectangle, loading
one document through `yardr-page:`, configured as section 3.4 says, behind
`cfg(target_os = "macos")`; `PROVED_WEBKIT` and `web_view_allowed`, with the
build read from the loaded framework; the plain functions tested on any
system; the fixture and `scripts/test-page-cage.sh`. No Pages change; the
module hands a cancelled address to its caller, which the proof mode records.
Where to look: sections 2.4, 2.5 and 3.4; `src/notify.rs` and `src/tray.rs`
for `define_class!`; `Cargo.toml:146-166`; footplate-android `ui/PageView.kt`
for the proxy; yardr `internal/web/beads.go`. AGENTS.md gains the module. Done
when: the plain tests pass in `.yardr/test`; the proof passes on the newest
macOS and its WebKit, its output and a shot on the note, and that build is the
first line of `PROVED_WEBKIT` (if it fails, the list stays empty, the note
names the row that leaked, and the bead goes to the yardmaster); the release
archive's size before and after is on the note.

**F3. Draw the page in the Pages pane on macOS.** Goal: where
`web_view_allowed` holds, the pane draws the version's page in F2's web view
as section 3.5 says (version buttons, the web view, the foot), hidden while a
gpui layer or another sheet is open; the "This page wants to open" line with
its one-second hold; "The page stopped." with Reload; the keys back on a click
outside; the gate goes there. Where it does not hold, today's pane with the
held-back sentence. No **Open ↗** and no `host` (F5). Where to look:
`src/window/pages.rs` (`page_pane`, `page_open_row`, `open_gate`,
`version_shown`, `pick_version`); `src/window/agents.rs` (`kit_hang`,
`sync_dialogs`, `providers_menu`); `src/window.rs` (`sheet_open`);
docs/window.md "Pages"; docs/look.md "How controls behave";
`.claude/skills/footplate-screen/SKILL.md`; the yardr design system (label
`eyes`). Done when: window tests on gpui's test platform show the head, foot
and the web view's element with the module stood in, the held-back sentence
for a build off the list, and **Open in browser** calling the opener once with
the shown address and disabled before its second; Mac shots of yd-hqz1's page
running on a yard on this machine and on a remote window through the edge are
on the note; `.yardr/test` passes. Depends on F2, and on F1 for the remote
shot.

**F5. Open ↗ to the page's host in the macOS pane's head.** Goal: where the
row has a `host`, the head gains **Open ↗**, opening `https://<host>/` in the
system browser; a shared reader's row has none and shows none. Where to look:
footplate-y0q4's change to `PageRow` and Open, F3's head. Done when: a window
test with a stand-in `Pages` answering a `host` shows the button and opens the
address, and with none shows no button; `.yardr/test` passes. Depends on F3
and footplate-y0q4 (blocked by yardr-brvg).

**F4. A web view on Windows held to the same cage (open question 5).** Goal:
`src/webview.rs` gains WebView2 behind `cfg(windows)`: a controller over the
`HWND`, the document served through `WebResourceRequested` with the same
headers, an InPrivate profile, web messages and host objects off, new windows
and downloads refused, permissions denied, the same navigation rule; its own
proved-version list keyed on the WebView2 runtime version; the Pages pane
draws it as on macOS. Where to look: F2's module and tests;
`.github/workflows/windows.yml`; docs/windows.md. Done when: the plain tests
pass on Windows in CI; the proof's rows and counts, run by hand on Windows,
are on the note with a shot, `window.chrome.webview` absent or inert; a loader
file, if added, is checked in `scripts/release.sh` and
`scripts/test-release.sh`. Depends on F3 and on F5, since both edit the pane's
head in `src/window/pages.rs`. Filed only if open question 5 is answered (a)
or a Windows reader asks.

A new WebKit build needs no design: whoever is held back (the pane's sentence)
or the yardmaster at a Safari release files "Prove the page cage on WebKit
<build>", which runs the proof on that build and adds its line, or names the
row that leaked.

footplate-y0q4 (Open at the page's host) stays as it is: on Linux, Windows and
a Mac off the list it is the way to the page. It and F3 both edit
`page_open_row`; I propose the yardmaster orders y0q4 after F3, since y0q4
already waits on yardr-brvg. A Linux bead is filed only if open question 3 is
answered (b) or (c).
