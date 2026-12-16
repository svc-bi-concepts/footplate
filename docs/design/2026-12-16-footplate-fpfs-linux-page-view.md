# A kept page drawn inside the Pages pane on Linux

Design footplate-fpfs, proposed 2026-12-16. A proposal as it was decided on, not a description of what the code does today; the decision is on the bead.

Words used here, beyond those of the first design
(docs/design/2026-12-14-footplate-yk75-page-web-view.md: kept page, edge,
paired device, web view, cage, WebKit build). **WPE WebKit** (WPE for short)
is WebKit's port for embedding: a C library with no toolkit, whose embedder
decides where frames go and where input comes from. **WPEPlatform** is the
newer half of WPE's interface (`wpe-platform-2.0`), in which the embedder
supplies its own *display*, *view* and *toplevel* objects and WebKit hands
each rendered frame to the view as a *buffer*. **libwpe** is the older
interface WPEPlatform replaces. **Painting off screen** means the engine
draws the page into memory and footplate draws that memory as an image in
its own frame, instead of a native window standing over footplate's.
**Shared memory (SHM)** and **DMA-BUF** are the two kinds of buffer a frame
comes in: bytes in memory the CPU can read, or a handle to memory on the
graphics card. **bubblewrap** (`bwrap`) is the sandbox WebKit puts its web
content process in on Linux.

Each claim says how it is known: **[measured]** is a command or a program
run for this design, with its output in section 6; **[read]** is a source,
header or package list read at the version named; **[assumed]** is neither,
and says what would settle it.

## 1. The question

On 15 Dec 2026 mckean said Linux is the most important system (mail 362040)
and picked "Design inline on Linux" on ask 41624 of footplate-yk75. The bead
asks for a kept page drawn inside the Pages pane on Linux, scripts running,
under the same cage as on the Mac, so that the person does not leave the
app, Wayland first, since mckean reads footplate on Arch with sway. The
first design stopped at "WebKitGTK cannot be a child of a gpui window under
Wayland" and never weighed an engine that paints off screen while footplate
draws the frames in the pane and passes it pointer, keys and text; that is
the way this design must weigh. mckean asked for Ladybird by name (mail
362078: its page process paints into a shared bitmap). The bead asks six
things: the engine; how a frame reaches the pane; input; the cage and its
proof; where it does not work; and the smallest first version on sway with
the beads it becomes. If no engine can do it inside the cage and the 25 MiB
release cap, the answer may say so and say what Linux gets instead.

## 2. What exists today

### 2.1 The Mac's page view, which Linux must match in the pane

On main at 4227d92 [read]:

- `src/webview.rs` holds the cage as plain functions, tested on any system:
  `SCRIPTED_POLICY` and `SCRIPTED_HEADERS` (yardr's `scriptedPolicy` and
  `scriptedHeaders` with `Cache-Control: no-store`), `PAGE_RULES` (a content
  rule list that blocks every load not on `yardr-page:`), `navigation(url,
  first_load)` (the first load of `PAGE_URL` loads; an `https:`, `http:` or
  `mailto:` address is handed to the caller to ask the person about; the
  rest are refused), `answer` (the scheme's one document, any other address
  404), `ask_ready` and `ASK_HOLD` (the one-second hold on Open in browser),
  `Cage` (the limits a caller passes), `Event` (`Asked`, `Stopped`,
  `Failed`) and `PROVED_WEBKIT` with `web_view_allowed(macos, webkit)`, an
  exact match of both. Behind `cfg(target_os = "macos")` it holds
  `WebView`, a `WKWebView` made as a subview of gpui's `NSView`.
- `src/window/pages.rs` holds the pane. `Engine` is `Proved(Draws)`,
  `Held(build)` or `None`; `engine_here()` answers `None` on every system
  but macOS. `Drawn` is the trait the pane keeps a view behind: `place`,
  `hide`, `keys_back`, `events`. `page_web` is the element: a `canvas`
  whose prepaint makes the view at its bounds on the first frame and places
  it at each frame after. `held_back` and `no_fallback` are the sentences a
  Mac whose build is not proved shows. Elsewhere `page_open_row` offers
  Open, to the page's `host` where the row has one (`host_url`), else to the
  yard's web view behind `open_gate`.
- `src/cage_proof.rs` and `scripts/test-page-cage.sh` are the proof: a
  debug build draws `src/fixtures/page-cage.html` under `Cage::PAGE`, reads
  its script rows, posts clicks, and counts every DNS lookup (on the mDNS
  group under a random `.local` label), TCP connection, datagram and dead
  proxy `CONNECT` on listeners of its own, each checked to hear first. It
  needs a Mac with a screen.
- The proved build, `PROVED_WEBKIT[0]`, is macOS 26.5.1 with WebKit
  21624.2.5.11.4 (footplate-rcay), with two accepted residues: six STUN
  datagrams (ask 41265) and three connections a link's activation opens
  before it is cancelled (ask 41268).

docs/window.md ("Open in the browser") says what Linux has today: the pane
lists the version's files, and Open hands the page to the browser [read].

### 2.2 What gpui gives a Linux window

footplate pins `gpui-pre` 0.3.15 (`Cargo.toml`) [read]. On Linux it renders
through `gpui-pre-wgpu` 0.3.15, which is wgpu 30 [read: its `Cargo.toml`].
What bears on a page painted off screen:

- **An image per frame.** `Window::paint_image(bounds, image_bounds,
  corners, Arc<RenderImage>, frame_index, grayscale)` draws a
  `RenderImage`, "a cached and processed image, in BGRA format"
  (`src/assets.rs`), in the element's paint phase (`src/window.rs:5575`)
  [read]. The image is uploaded once into gpui's sprite atlas, keyed by the
  image's id; `Window::drop_image` frees its place (`src/window.rs:5697`)
  [read]. So a new frame is a new `RenderImage`, and the frame before it is
  dropped.
- **What an upload costs.** The atlas copies the bytes once more
  (`swizzle_upload_data`, which also swaps red and blue where the device's
  texture is RGBA) and hands them to `queue.write_texture` at the next draw
  (`wgpu_atlas.rs:257-300`) [read]. An image larger than the 1024 square
  atlas page gets a texture of its own, up to the device's limit, which
  gpui asks wgpu for (`using_resolution(adapter.limits())`,
  `wgpu_context.rs:461`) [read].
- **No texture of the embedder's.** gpui offers no way to draw a texture
  or a DMA-BUF that it did not upload itself; `paint_surface`, which takes
  a `CVPixelBuffer`, is macOS's alone (`src/window.rs:5677`) [read].
- **No subsurface.** `gpui-pre-linux` names no `wl_subsurface` [read: a
  search of its source], so nothing native can stand inside a gpui window
  under Wayland. A page painted off screen needs none.
- **Input.** An element receives mouse, wheel and key events
  (`on_mouse_event`, `on_key_event`), can take text through
  `EntityInputHandler` (`replace_text_in_range`, `replace_and_mark_text_in_range`
  for an input method's in-progress text) registered with
  `Window::handle_input`, and sets the pointer's shape on its hitbox with
  `set_cursor_style` from a fixed list (`CursorStyle`: arrow, I-beam,
  pointing hand, resize arrows and others) [read]. A `Keystroke` carries the
  key's name, the character it types and the modifiers, and no hardware
  keycode (`src/platform/keystroke.rs:18`) [read].
- **The frame clock.** `Window::request_animation_frame` and
  `Window::on_next_frame` [read].

### 2.3 The release and the packages

`scripts/release.sh` refuses an archive over 25 MiB, the site host's limit
[read]. The Linux archives of v0.12.0 were 26,477,120 and 26,802,538 bytes
[measured: `gh release view`], over that limit, which is why
`Cargo.toml`'s release profile now strips symbols [read]. There is no room
for an engine in the archive.

The packages, as each distribution serves them on 16 Dec 2026 [measured:
Debian and Fedora in their containers, Arch from archlinux.org's package
API, AUR from its RPC]:

| | Arch | Debian 13 (trixie) | Debian sid | Fedora 43 |
|---|---|---|---|---|
| WPE WebKit | `wpewebkit` 2.54.5-2 (extra, x86_64) | `libwpewebkit-2.0-1` 2.48.3-1 | 2.54.5-1 | none (none in rawhide) |
| its WPEPlatform | yes (`wpe-platform-2.0`, `-headless`, `-drm`, `-wayland`) | **no** (no `wpe-platform` .pc) | yes | — |
| libwpe | not packaged; `wpewebkit` no longer depends on it | 1.16.2 with `wpebackend-fdo` 1.16.0 | — | — |
| WebKitGTK | `webkitgtk-6.0` 2.54.5 | 2.54.3-1~deb13u1 | 2.54.5 | 2.54.2 |
| Servo | `servo` 0.9.0, a browser (42 MB packed, 143 MB installed) | none | none | none |
| Ladybird | AUR only: `ladybird` 1:2026.50.2-1 and others | none | none | none |

Arch's `wpewebkit` is 42 MB packed and 154 MB installed, and depends on
`bubblewrap` and `xdg-dbus-proxy` among 47 packages [measured]. Debian 13's
WPE library alone is 111 MB on disk [measured].

## 3. The proposal

### 3.1 The smallest version

On Linux, footplate draws a kept page in the Pages pane by having **WPE
WebKit, from the system's own package, paint the page into memory**, and
drawing each frame as an image in the pane. footplate loads WPE at run time
(`dlopen`), so it links nothing, installs nothing, adds no dependency to its
package, and its archive grows by its own code alone. It supplies WPE a
display, view and toplevel of its own (WPEPlatform), receives each frame as
shared memory, and passes pointer, wheel, keys and typed text in. The page
is held to the same cage as on the Mac, through WPE's own settings and
signals, and drawn only on a WebKit build that a Linux proof passed on,
named by a hash of the very files that carry the cage (`PROVED_WPE`,
section 3.5); everywhere else the pane keeps today's Open with one sentence
saying why. Because footplate paints the page itself,
Wayland and X11 are the same, and the page is an ordinary gpui element:
gpui's own layers draw over it, and no native view has to be hidden.

The first system it draws on is Arch with `wpewebkit` 2.54.5-2, which is
mckean's.

### 3.2 The engine (question 1)

Recommendation: **WPE WebKit through WPEPlatform, from the distribution's
package, loaded at run time.**

| | Interface that stays | How frames come out | Packages | What footplate links or bundles | Archive and package |
|---|---|---|---|---|---|
| **WPE, WPEPlatform** | A GObject C interface; its class structs end in `padding[32]` to keep their layout across 2.x [read: `WPEView.h`, `WPEDisplay.h` 2.54.5] | `render_buffer` on the embedder's view, with damage rectangles: shared memory (`WPEBufferSHM`, ARGB8888, which is gpui's BGRA in memory), or DMA-BUF where the display offers an EGL display [read; SHM measured] | Arch 2.54.5-2, Debian sid 2.54.5; not Debian 13 (2.48.3 lacks it), not Fedora [measured] | Nothing linked: `dlopen` of `libWPEWebKit-2.0.so.1` through `libc`, which footplate already depends on | Engine bytes: 0. Package: an optional dependency, `optdepends` in the AUR packages |
| WPE, libwpe and `wpebackend-fdo` | The older interface, which Arch's build has dropped [measured] | Exported SHM or EGL images through the fdo backend [read: package names] | Debian 13 alone | The same `dlopen`, and a second backend library | Same; but it is the interface WPE is leaving, and only Debian 13 would use it |
| WebKitGTK 6.0 off screen | GTK 4 has no off-screen window: no GTK 4 header names one [measured: `libgtk-4-dev` on sid]. `webkit_web_view_get_snapshot` renders one picture per call, asynchronously [read: `WebKitWebView.h.in` at webkitgtk-2.54.5] | Repeated snapshots, each a whole picture, with no damage and no signal of when the page changed [read]. How many a second it gives was not measured: no WebKitGTK spike was run | All four | GTK 4 and its display connection, run beside gpui's loop | Out, for a reason that holds whatever the snapshot rate: the view renders only while it is in a mapped GTK window on the display, which is the native window over or beside footplate's that this design avoids, and input would have to be faked into that window [read: the headers name no other way in] |
| Servo | The `servo` crate 0.9.0: `WebView` with `notify_input_event`, `SoftwareRenderingContext` and `OffscreenRenderingContext`, `ProtocolHandler` for an app scheme [read]. A 0.x release each month: 0.6.0 on 25 Sep, 0.9.0 on 10 Dec 2026 [measured: crates.io] | Its rendering context, read back as an image [read: `take_screenshot`, `RgbaImage`] | A browser on Arch alone; no library anywhere [measured] | Bundled whole: 1,039 packages in its `Cargo.lock`, SpiderMonkey (`mozjs_sys` 153.8) among them [read] | Arch's Servo browser is 42 MB packed [measured]; footplate's archive has no room for that [assumed: an embedded Servo is of the same order]. Its content-process sandbox (`gaol`) is not built on aarch64 and is on only where its options ask [read: `Cargo.toml`, `servo.rs:1450`]. Out |
| Ladybird | None: `LibWebView` is the browser's own C++ library, built in its tree; the UI process speaks Ladybird's own IPC to its Hub, and frames come from its Compositor process [read: `Documentation/ProcessArchitecture.md` at master, 16 Dec 2026]. The README says alpha [read]. Weekly releases, 2026.50.0 to 2026.50.2 in one week [measured: GitHub API] | Through its Compositor, not a bitmap an embedder is promised | AUR alone [measured] | All of Ladybird, with an IPC that changes weekly | Out for now; worth weighing again when it offers an embedding library |

Why WPE and not the rest. It is the one engine with an interface made for
an embedder that draws frames itself, that is packaged where mckean reads,
that footplate need not ship, and that keeps a page in a separate,
sandboxed process: WebKit started its web process under bubblewrap in every
sandboxed run of the spike [measured]. It is WebKit, the engine the Mac
view is already proved on, so the belts of the first design's section 3.4
have the same names here (section 3.5). Its cost is that it draws only where
the distribution ships WPEPlatform: Arch and Debian's next release, not
Debian 13 or Fedora (section 3.6, open question 2).

How footplate talks to it. A new module, `src/wpe.rs`, behind
`cfg(target_os = "linux")`, opens `libWPEWebKit-2.0.so.1` with `dlopen` and
looks up the functions it uses with `dlsym`, so that a system without WPE
starts footplate as today. It registers three GObject types of its own,
subclasses of `WPEDisplay`, `WPEView` and `WPEToplevel`, through
`g_type_register_static` (GLib comes in with WPE), and sets the few class
functions it needs: the display's `connect`, `create_view`,
`get_keymap`, `get_clipboard` and `create_input_method_context`; the view's
`render_buffer` and `set_cursor_from_name`. Their layouts are `#[repr(C)]`
copies of the 2.54 headers; a wrong layout would be memory corruption, so
the Linux proof (section 3.5) compiles a small C file against the installed
headers that prints each struct's size and offsets, and fails where they
differ from footplate's. A version is drawn on only once that has passed on
it, which is the proved list's rule anyway.

### 3.3 Into the pane (question 2)

**The page thread.** gpui's Linux loop is not GLib's, and WPE runs on a GLib
main context. footplate runs every WPE call on one thread of its own, with a
`GMainContext` made for it and pushed as that thread's default, as
`src/session.rs` follows a yard on a thread of its own. The spike ran WPE
whole on such a thread: the page loaded, the cage rows held and the scroll
drew 59 frames in 60 wheel steps [measured]. The pane and the thread speak
through `async_channel`, which footplate already uses: input and size go
in; frames, asked addresses, the cursor's name and "stopped" come out.

**A frame.** WPE calls the view's `render_buffer` with a `WPEBufferSHM` of
ARGB8888 at the page's size in device pixels [measured: 1280 by 800 at scale
1, 2560 by 1600 at scale 2]. The thread copies it once into a fresh
`Vec<u8>` (ARGB8888 is B, G, R, A in memory, which is gpui's order, so no
pixel is changed), tells WPE the buffer is free, and sends the bytes to the
pane. The pane makes a `RenderImage` of them, draws it with `paint_image` in
the element's bounds, and drops the one before with `drop_image`. The
element is still `page_web`'s `canvas`, with a paint closure added; `Drawn`
gains no method, since `place` already carries the bounds and `hide` has
nothing to do (below).

**Pacing.** WPE renders the next frame only after the view says the last
was rendered (`wpe_view_buffer_rendered`). The page thread says so when the
pane has drawn the frame, so WebKit never runs ahead of gpui's frame clock.
Without that, the spike's spinning test page rendered 15,499 frames in nine
seconds; with a 16 ms pace it drew one frame per wheel step [measured].

**The cost per frame** [measured in the spike, a Debian sid arm64 container
on the yard's Mac (Apple silicon, 10 cores to docker), software rendering,
WebKit 2.54.5]:

| Pane in device pixels | Copy out of WebKit's buffer, mean (max) | CPU during a 60-step scroll, all processes |
|---|---|---|
| 1280 × 800 | 0.6 ms (1.1) | 1.1 cores |
| 2560 × 1600 (1280 × 800 at scale 2) | 1.8 ms (3.5) | 1.8 cores |
| 2400 × 1500 | 1.8 ms (3.0) | 1.75 cores |

What gpui adds per frame was read, not measured: one copy in
`swizzle_upload_data` and one upload with `write_texture`, about two copies
more of the frame's bytes [read], so a 16 MB frame at scale 2 costs
footplate a few milliseconds of copying per frame on top of the table
[assumed; the first Linux pane bead measures it on mckean's laptop]. WebKit
renders in software here, because footplate's display offers no EGL display
and WebKit then draws into shared memory [measured: every frame was SHM].
Taking DMA-BUF frames instead would move WebKit's rendering to the graphics
card but give footplate nothing it can draw without reading the frame back
to memory (`wpe_buffer_import_to_pixels`), since gpui draws no texture of
the embedder's [read]; it is left out (section 4).

**Size and scale.** The pane tells the page thread its element's bounds in
logical pixels and the window's `scale_factor()`; the thread passes them to
its toplevel (`wpe_toplevel_resized`, `wpe_toplevel_scale_changed`) and view
(`wpe_view_resized`), and WebKit renders at the device size [measured at
scale 2]. A fractional scale such as sway's 1.5 is passed the same way
[assumed; a check owed by mckean, section 6.3]. Until a frame of the new size
arrives, the pane draws the last frame at its own pixel size from the top
left and fills the rest with the pane's ground.

**Hidden is unnecessary.** On the Mac a native view stands over gpui and
must be hidden while a layer floats over it. Here the page is a gpui image:
a dialog, a menu or a Select's list draws over it as over anything else.
While another sheet stands or the window is hidden, the pane sends no frame
acknowledgement and tells the view it is unmapped (`wpe_view_unmap`), which
WebKit reads as not visible [read: `WPEWebViewPlatform.cpp:67`], so a hidden
page does not render.

### 3.4 Input (question 3)

All input is gpui's, given to the page element, which turns it into WPE
events (`wpe_event_*_new`, `wpe_view_event`) in the element's own logical
coordinates. Each mapping is a plain function, tested on any system.

| | How | First version |
|---|---|---|
| Pointer moves and buttons | `on_mouse_event` on the element's hitbox; WPE's press count from `wpe_view_compute_press_count` [read]. Posted moves reached the page in the spike [measured] | In |
| Wheel | `ScrollWheelEvent`, pixels or lines, to `wpe_event_scroll_new` [measured: 60 steps scrolled the page to its 33rd paragraph] | In |
| Keys | `KeyDown` and `KeyUp`, the key's name mapped to an XKB keysym by a table; no hardware keycode, since gpui gives none [read], so a page that reads `event.code` sees none | In, with `event.code` left out |
| Text, compose keys and an input method's commit | gpui's `EntityInputHandler` on the element: what is committed (`replace_text_in_range`) goes to WebKit through footplate's input method context's `committed` signal [read: `WPEInputMethodContext.h`] | In [assumed: gpui-pre-linux turns compose sequences and the input method's commits into committed text, as its sources name `text_input` and compose; a check owed, section 6.3] |
| An input method's in-progress text | `replace_and_mark_text_in_range` to the context's `preedit-changed` | **Out**: the text shows when it is committed |
| Selection | Drags inside WebKit, which draws it | In [assumed: pointer events carry it] |
| Copy | WebKit writes to the display's `WPEClipboard`; footplate carries it to the system clipboard only where the clipboard's change count moved while a copy key footplate forwarded was handled, so a script's `execCommand('copy')` at another time reaches nothing | **Out** of the first version; its own bead |
| Paste | footplate fills `WPEClipboard` from the system clipboard just before it forwards the paste key; a script's clipboard read is a permission, refused | **Out** with copy |
| Focus | A press in the page takes gpui's focus for the element and calls `wpe_view_focus_in`; focus leaving the element calls `wpe_view_focus_out`. footplate's own key bindings still answer first, as gpui dispatches bindings before an element's key handlers [assumed: a check owed] | In |
| The pointer's shape | The view's `set_cursor_from_name` hands a CSS name; a table maps it to `CursorStyle`, arrow where none fits; a cursor made of a page's own pixels (`set_cursor_from_bytes`) is shown as the arrow | In |
| Drag and drop, a context menu, touch, accessibility | WebKit's context menu signal is answered with no menu; nothing is dragged in or out; touch and the accessibility tree are not wired | **Out** |

What is hard: the input method's in-progress text (two protocols, gpui's and
WPE's, with offsets and underlines between them), and copy, because no
signal from WebKit says the person asked for it. The first version leaves
both out and says so in docs/window.md.

### 3.5 The cage (question 4)

The rule is the first design's: yardr's `scriptedPolicy` and
`scriptedHeaders` (`internal/web/beads.go`, quoted in that design's section
2.4 and pinned in `webview::SCRIPTED_POLICY`), and its section 3.4. A page is
written by an agent from text that may come from outside, so it is treated
as hostile. The Mac's belts have WPE equivalents, and the spike measured the
ones it could [measured unless marked; section 6.1 has the rows]:

1. **The policy as response headers.** footplate registers `yardr-page`
   with `webkit_web_context_register_uri_scheme` and answers `PAGE_URL` with
   the document and `SCRIPTED_HEADERS` set by
   `webkit_uri_scheme_response_set_http_headers`, any other address 404,
   as `webview::answer` says. No listener exists that another process could
   reach: the scheme is answered in footplate's own process. In the spike
   the page's origin was `null`, a cookie and `localStorage` were refused,
   and `fetch` and a `WebSocket` to a loopback listener were blocked.
2. **No bridge.** No user script, no script message handler, no web process
   extension directory; footplate never evaluates script in a page in a
   release build. `window.webkit` was absent in the spike.
3. **A store that keeps nothing.** `webkit_network_session_new_ephemeral`,
   one per page view.
4. **Content rules.** `PAGE_RULES`, the Mac's JSON unchanged, compiled by
   `WebKitUserContentFilterStore` into a directory of footplate's runtime
   folder and added to the view's content manager; it compiled in 4 ms.
5. **A dead proxy.** `webkit_network_session_set_proxy_settings` with a
   custom proxy at a loopback port footplate binds and never answers.
   Under it, in a network namespace whose only resolver was a counting
   listener that heard the spike's own control lookup, the page's
   `dns-prefetch`, `preconnect`, `prefetch`, an image at another host and a
   link swept by the pointer made **no lookup and no connection**.
6. **Navigation.** The `decide-policy` signal: the first load of
   `PAGE_URL` is used; every other navigation and new-window action is
   ignored, and its address goes through `webview::navigation`, so that an
   `https:`, `http:` or `mailto:` address reaches the pane's "This page wants
   to open" line with its one-second hold (`pages.rs`, already written for
   the Mac). A script's `a.click()` was handed over with
   `is_user_gesture` false, and was ignored.
7. **No new windows.** The `create` signal returns none;
   `javascript-can-open-windows-automatically` is off. `window.open`
   returned `null`.
8. **No capture, files or fullscreen.** `permission-request` denies every
   request; `run-file-chooser` is answered and cancelled;
   `enter-fullscreen` is refused; `enable-webrtc` and `enable-media` are
   off. `RTCPeerConnection` was absent, so **the STUN residue the Mac
   accepted does not exist here**.
9. **No downloads.** A response that is not the main document is ignored
   in `decide-policy`, and the session's `download-started` cancels any
   download [assumed: not exercised by the spike]. Neither proof has a
   download row today: `src/fixtures/page-cage.html` attempts no download
   and `src/cage_proof.rs`'s `SCRIPT_ROWS` ends at `form` [read]. The Mac's
   `src/webview.rs` cancels a navigation response that is not the page or
   cannot be shown, but no run has driven that path either. So L3 adds the
   rows to the shared fixture: a script's `click()` on an `<a download>` to
   a `blob:` address the page made, the same to a `data:` address, and a
   navigation of the page to a `data:application/octet-stream` address. The
   proof runs with a download folder and a home of its own (`HOME` and
   `XDG_DOWNLOAD_DIR` in its temporary directory) and passes only where each
   row is cancelled or ignored, no `download-started` reaches a download
   that finishes, and those folders hold no new file after the run. The Mac
   gains the rows through the same fixture the next time its proof runs; that
   the Mac's proved build has not run them is filed as footplate-vbfh.

Beside the belts, WebKit's own: the web content process runs under
bubblewrap and seccomp [measured: it started under `bwrap` in every
sandboxed run], in a process of its own, so a page that runs away does not
stop footplate's window; WebKit's `web-process-terminated` signal becomes
`Event::Stopped`, "The page stopped." with Reload, as on the Mac.

**The residue.** One connection remained in every run: the script's
`a.click()` on `https://example.com/` opened `CONNECT example.com:443` to
the dead proxy half a second after the click, before the navigation was
ignored, with no answer and no data past the `CONNECT` line [measured, with
and without the content rules]. It is the residue mckean accepted for the
Mac on ask 41268: a link's activation opens one empty connection before it
is cancelled. Here it went to the dead proxy, not to the host. The Linux
proof records it as the Mac's does and gates nothing on it.

The Mac's residue has a second half that the spike did not measure. On the
Mac the accepted connections were the link rows that name a numeric local
address (`MOUSE`, `CLICK`, `HANDLER`, `SWAP` in `src/cage_proof.rs`'s
`residue_of_row`: links to `http://127.0.0.1:<port>/`, a mouse click, a
script's click, a click handler and two addresses set in a row), and three
of them reached the row's own listener before the navigation was cancelled
(ask 41268) [read]. The spike's page had no such link: its one activated
link was to `example.com`, and its `127.0.0.1` rows were an image, a
`fetch`, a `WebSocket`, a preconnect and a prefetch, all held with no
connection [read: the spike's `page.html`; measured: listener count 0].
Whether WPE sends a local address through the dead proxy, as it sent
`example.com`, or straight to the address, is not known [assumed: the spike
gave `webkit_network_proxy_settings_new` no hosts to leave out, and whether
libsoup's resolver then proxies `127.0.0.1` was not read]. Either way it is
the same exposure: a page a person clicks in can open one empty connection
to a port on their own machine before the navigation is refused, and a
service on that port sees the connection and the `GET` line's path, words
the page chose included, if it is not the dead proxy. L3 counts it in both
places, the row's listener and the dead proxy's `CONNECT` lines, and prints
the two counts apart in its verdict and in `PROVED_WPE`'s line, as the
Mac's records its own; it gates nothing on them, since mckean accepted this
exposure for the Mac, and widening the cage is not this design's. Open
question 6 asks whether Linux takes the same acceptance.

**Two things the Mac does not have.**

- WebKit aborts the embedding process when its sandbox cannot start: in a
  container that refused user namespaces, and under emulation, where
  bubblewrap could not mount, WebKit logged "Connection: failed to receive
  credentials" and the spike's whole process aborted [measured, twice]. A
  system whose kernel refuses unprivileged user namespaces would take
  footplate down the same way. So footplate does not start WPE in its own
  process until a check has passed in a child: `footplate --page-check`
  (answered early in `src/main.rs`, as `--version` is) loads an empty
  document under the cage and exits 0 at its first frame. footplate runs it
  once, the first time the Pages pane would draw a page in a run, and keeps
  the answer for the run. Open question 3 weighs running WPE in a child for
  good instead.
- WebKit turns its sandbox off where `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS`
  is set in the environment [read: the variable is WebKit's; the spike set
  it once to run Arch's package under emulation, section 6.1]. footplate
  draws no page where it is set, and says so.

**The proof on Linux.** A debug build gains `FOOTPLATE_PAGE_CAGE_LINUX`,
answered in `src/main.rs` as the Mac's `FOOTPLATE_PAGE_CAGE` is, which runs
`src/wpe.rs`'s page view with no window (the page paints into memory, so no
screen is needed) over `src/fixtures/page-cage.html` under `Cage::PAGE`. A
new `scripts/test-page-cage-linux.sh` runs it inside `unshare -rnm` (a user,
network and mount namespace of its own, no root), set up so that nothing the
page sends can leave and nothing it tries goes uncounted:

- **Every route ends at a counting sink.** A namespace with loopback alone
  would hide a direct connection to a numeric address: it has no route, so
  the attempt fails inside the kernel before any listener of the proof sees
  it, and a pass would say nothing of what the same build sends on a
  machine that has a route. So the proof opens a TUN device in the
  namespace and makes it the default route for IPv4 and IPv6. Every packet
  bound off the machine, to any address, by TCP, UDP or anything else, is
  read by the proof, counted by its destination and protocol, and never
  written anywhere, so nothing reaches a network. The kernel's own router
  solicitations to `ff02::/16` are left out of the count. A probe of this
  sink in a Debian sid container, as a user with no root, counted a TCP
  connection to `203.0.113.7`, one to `2001:db8::7` and a UDP datagram to
  `198.51.100.9`, with nothing forwarded [measured, section 6.1].
- **The resolver.** `/etc/resolv.conf` is bound to a file naming 127.0.0.1,
  where the run listens on port 53 and counts every lookup. A lookup sent
  to any other resolver lands in the sink.
- **The listeners.** The same TCP listeners per row, the UDP listener and
  the dead proxy with its `CONNECT` lines as the Mac's.
- **Each counter heard first.** Before the page loads, the proof sends one
  control of its own to each: a lookup to the resolver (the spike's
  resolver heard its control lookup four times), a connection to each
  listener, and one TCP attempt to `192.0.2.1` that the sink must count.
  A counter that did not hear its control fails the run.
- **Rows that aim at numbers.** The fixture gains rows that name no host, so
  that no lookup or proxy rule can stand between them and the wire: an
  image, a `fetch` and a `WebSocket` to `203.0.113.7` and to
  `[2001:db8::7]`, a `<link rel="preconnect">` to `https://203.0.113.7/`,
  and a link to `https://203.0.113.7/` driven by a script's `click()` and
  by the pointer. These are addresses reserved for documentation, which no
  network routes.

Script rows are read with `webkit_web_view_evaluate_javascript` in the debug
build alone; link rows are driven by posted WPE pointer events. It passes on
the Mac's rule: every row held, the resolver's and the sink's counts zero
past their controls, the listeners' zero, and the dead proxy's `CONNECT`
lines no more than the accepted residue of a link's activation, which it
records, the download rows cancelled with no file left in the run's folders,
and the link rows' connections counted at their listeners and at the dead
proxy, printed apart. It also compiles and runs the layout check of section 3.2. It
prints the line for `PROVED_WPE`:

```rust
ProvedWpe {
    build: "9f…",  // the hash below, 64 hex digits
    label: "arch x86_64: wpewebkit 2.54.5-2, libsoup3 3.8.2-1, glib2 2.90.2-1, bubblewrap 0.13.1-1",
    bead: "footplate-…",
    link_connections: 1,       // at the rows' own listeners
    link_proxy_connects: 1,    // CONNECT lines at the dead proxy
},
```

**What the list is keyed on.** The proved build is named by a SHA-256 over
the files that carry the cage, in a fixed order, each as the system resolves
it at run time:

- WebKit's own: `libWPEWebKit-2.0.so.1`, the path the loader opened (read
  from `/proc/self/maps` after `dlopen`), and beside it `WPEWebProcess`,
  `WPENetworkProcess`, `WPEGPUProcess` and
  `injected-bundle/libWPEInjectedBundle.so` under `wpe-webkit-2.0/`
  [read: Arch's package file list; measured: Debian sid's];
- the two libraries the network belts run in: `libsoup-3.0.so.0`, which
  makes every request, and `libgio-2.0.so.0`, whose proxy resolver the dead
  proxy is set through [read: `SoupNetworkSession.cpp` at
  `wpewebkit-2.54.5` builds a custom proxy with
  `g_simple_proxy_resolver_new`], as the loader resolved them;
- the `bwrap` WebKit starts the web process in, a path fixed when WebKit was
  built [read: `BWRAP_EXECUTABLE` in `BubblewrapLauncher.cpp` at
  `wpewebkit-2.54.5`; L1 finds it as `/usr/bin/bwrap` on Arch and Debian,
  or reads it out of the library's strings]. `xdg-dbus-proxy`, which the
  sandbox also starts, carries no network belt and is left out.

A file footplate cannot read or find makes no hash, and no page is drawn.
The package versions in `label` are what a person reads; they are not
matched, since a rebuild under the same version number changes the hash.
Hashing the set took 42 to 59 ms on Debian sid arm64 for 123 MB of files
[measured, section 6.1]; footplate does it once a run, on the page thread,
before the first page would draw. This is stricter than the Mac's key, which
is two version strings: a rebuild of any of these packages, a `glib2` or
`libsoup3` update included, holds pages back until the proof has run on it.
How often that happens on Arch is not known [assumed]; open question 5
weighs a key of WebKit's own files alone.

**Who runs it, and where.** It needs no screen, so it runs in a container
started with `/dev/net/tun` and the relaxed profile bubblewrap needs
(section 6.1): for Debian sid on arm64 on the yard's Mac, as the spike did
[measured]; for Arch on x86_64, which the yard's Mac cannot run with the
sandbox on, since emulation cannot start bubblewrap [measured], so on an
x86_64 Linux: a job of footplate's GitHub workflow started by hand, or
mckean's laptop with one command (open question 4). A hash proved in a
container matches the laptop only where the laptop's files are the same
packages at the same builds; the `label` says which, and the held-back
sentence of section 3.6 says when they are not.

### 3.6 Where it does not work (question 5)

The pane keeps today's layout and Open, and one sentence above Open says
why, as `held_back` does on the Mac. footplate installs nothing.

| Where | The sentence |
|---|---|
| No WPE (`dlopen` fails) | "This system has no WPE WebKit, so the page opens in your browser." |
| WPE without WPEPlatform (Debian 13's 2.48.3) | "This system's WPE WebKit (2.48.3) is too old to draw a page here, so the page opens in your browser." |
| A build not proved (the hash of section 3.5 is not on the list, or could not be made) | "This system's WebKit build (WPE 2.54.6) has not yet been checked to keep a page off the network, so the page opens in your browser. A footplate update may add it." |
| The sandbox check failed | "WebKit could not start its sandbox on this system, so the page opens in your browser." |
| `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` set | "WebKit's sandbox is turned off where footplate runs, so the page opens in your browser." |
| A window not the operator's, in any of these | `no_fallback`'s sentence with the same reason, and no Open, as on the Mac |

X11 without compositing is no case of its own: footplate paints the page in
its own frame, so it draws there as under Wayland [assumed: gpui's X11
window draws with or without a compositor; the shot of the last bead covers
Wayland alone].

### 3.7 What the person sees

On sway, with Arch's `wpewebkit` installed: the Pages sheet as on the Mac
(first design, section 3.5), the head with the versions as buttons, the
page filling the pane and running, the foot with the comments and the note
box. A press in the page gives it the keys; a press outside takes them
back. A link the page opens puts "This page wants to open <address>" in the
head with Open in browser. Without `wpewebkit`, the pane is today's, with
the first sentence of section 3.6. The AUR packages gain one line:

```text
optdepends=('wpewebkit: draw kept pages inside the Pages pane')
```

## 4. Left out

- **Bundling an engine.** The archive is at the 25 MiB cap already, and
  every engine is tens of megabytes packed.
- **DMA-BUF frames and the graphics card.** gpui draws no texture of the
  embedder's, so a DMA-BUF frame would be read back to memory anyway; worth
  a design when gpui can draw an external texture.
- **Drawing only the damaged part.** WPE says which rectangles changed
  [read]; uploading tiles of the frame as separate images would cut
  gpui's copies during small changes. It waits until mckean's laptop shows
  a full-frame scroll is not smooth (section 6.3).
- **The input method's in-progress text, copy and paste**: section 3.4,
  later beads.
- **Debian 13 and Fedora**: no WPEPlatform there; they keep Open until
  their packages carry it (open question 2).
- **libwpe** for Debian 13: an interface WPE is leaving, for one release.
- **Windows** (footplate-q369), **the browser on a loopback address** (the
  first design's option (b) for Linux), decks, comments in the page,
  editing a page.

## 5. The beads it would become

In the order they would land, in footplate. Each touches `AGENTS.md` where
it adds or moves a module, and docs/window.md or docs/building.md where it
changes what they say.

**L1. Say what this Linux has for drawing a page.** Goal: `src/wpe.rs`
behind `cfg(target_os = "linux")` opens `libWPEWebKit-2.0.so.1` with
`dlopen`, reads WebKit's version, whether WPEPlatform is there, `ID` of
`/etc/os-release`, `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS`, and the
build's hash over the files of section 3.5 (`build_hash`, a plain function
from a list of paths to a hash or none); a plain function picks section
3.6's sentence (`PROVED_WPE` empty); `engine_here`
answers `Engine::Held` with it on Linux, and the pane shows it above Open.
`packaging/arch`'s two packages gain the `optdepends` line. Where to look:
`src/window/pages.rs` (`Engine`, `engine_here`, `held_back`,
`no_fallback`), `src/webview.rs` (`PROVED_WEBKIT`), section 3.6. Done
when: the sentence rule is tested over a table on any system;
`build_hash` is tested over a temporary folder of stand-in files (same bytes,
same hash; one byte changed, another; a file missing, none); a Linux shot
(`scripts/shot-linux.sh`, Debian 13, which has no WPEPlatform) shows the
"too old" sentence; `.yardr/test` passes. Leaves out: any drawing. Depends
on nothing.

**L2. A WPE page view that paints into memory under the cage.** Goal:
`src/wpe.rs` gains the page thread with its `GMainContext`, the three
GObject types (section 3.2), the scheme, session, proxy, rules and signals
of section 3.5's belts, frames out as BGRA bytes, `Event`s out, and
`footplate --page-check` in `src/main.rs`. The Linux container learns a
second image: `scripts/linux-container.sh` takes `image` (default
`debian:13`, which `scripts/release.sh` keeps) and `docker_opts`, and
`scripts/shot-linux.sh` takes `SHOT_IMAGE`, which for an image other than
`debian:13` adds `libwpewebkit-2.0-1` and `bubblewrap` to its packages,
starts the container with the profile bubblewrap needs (`--security-opt
seccomp=unconfined --security-opt systempaths=unconfined --security-opt
apparmor=unconfined`, section 6.1) and `--device /dev/net/tun` for L3, and
keeps its build in a volume of that image's own, so that a sid build never
lands in Debian 13's tree. No pane change. Where to look: this design's
spike (section 6.1, its source on the bead), `src/webview.rs` for the rules
it reuses unchanged, `src/session.rs` for a thread of its own,
`scripts/linux-container.sh` and `scripts/shot-linux.sh`. Done when:
`SHOT_IMAGE=debian:sid scripts/shot-linux.sh` builds and shoots the usual
state; a debug run in that container draws the fixture to
a PNG at scale 1 and 2, on the bead's note with the version; `--page-check`
exits 0 there and non-zero in a container that refuses user namespaces,
without footplate aborting; the release archive's size before and after is
on the note; `.yardr/test` passes. Leaves out: input, the pane. Depends on
L1.

**L3. The Linux page cage proof.** Goal: `scripts/test-page-cage-linux.sh`
and the debug mode `FOOTPLATE_PAGE_CAGE_LINUX` (section 3.5), sharing
`src/cage_proof.rs`'s rows, residues and verdict, with the namespace, the
TUN sink on every route, the counting resolver, the controls each counter
must hear first, the fixture's rows aimed at numeric addresses, and the
layout check of its own; the download rows added to the shared fixture
(section 3.5, belt 9) and their check in the verdict; `PROVED_WPE` and
`wpe_allowed(build)`, which matches L1's hash exactly. Where to look: `src/cage_proof.rs`,
`scripts/test-page-cage.sh`, section 3.5, the sink probe of section 6.1.
Done when: it passes in a Debian sid container on the yard's Mac and on
Arch x86_64 (open question 4), each line in `PROVED_WPE` with its hash and
label, the output on the note; a run with the dead proxy removed fails, on
the sink's count for the numeric rows and on the resolver's for the named
ones; a run whose sink is not the route fails on its control; the download
rows pass with the run's `HOME` and download folder empty of new files after
the run, and a run with `download-started` left uncancelled fails on them;
the verdict prints the link rows' connections at their listeners
(`MOUSE`, `CLICK`, `HANDLER`, `SWAP`) and at the dead proxy as two counts,
and both are on the note beside the Mac's three;
`wpe_allowed` is tested to refuse a hash one digit off; `.yardr/test`
passes. Leaves out: the pane. Depends on L2.

**L4. Draw the page in the Pages pane on Linux.** Goal: where
`wpe_allowed` holds and `--page-check` passed, `engine_here` answers
`Engine::Proved` on Linux; `page_web` paints the latest frame and drops the
last, paces WPE by gpui's frames, passes size and scale, and the input of
section 3.4 marked "In"; the asked line, "The page stopped." with Reload;
no hiding. Where to look: `src/window/pages.rs` (`page_web`, `Drawn`,
`sync_page_view`, `page_told`), docs/look.md "How controls behave",
`.claude/skills/footplate-screen/SKILL.md`, the yardr design system (label
`eyes`). Done when: window tests on gpui's test platform with a stand-in
frame source show the frame drawn, the old image dropped, a click becoming
a pointer event at element coordinates, a key becoming its keysym and the
cursor mapped; `SHOT_IMAGE=debian:sid scripts/shot-linux.sh` (L2) shows the
fixture running in the pane in its headless sway, shot in dark and in light
(`SHOT_LOOK`), each beside the Mac's Pages pane on the same page at the
same size, as `.claude/skills/footplate-screen/SKILL.md` asks of a drawing,
with each difference named; the checks of
section 6.3 that need a real screen are put to mckean on the note;
`.yardr/test` passes. Leaves out: copy, paste, the input method's
in-progress text. Depends on L3.

**L5. Copy, paste and an input method's in-progress text.** Goal: section
3.4's rows marked "Out" for these three, with the copy rule (the change
count moved during a forwarded copy key) as a plain function. Where to look:
L4's element, `WPEClipboard.h`, `WPEInputMethodContext.h`. Done when: window
tests drive a copy key and a script's copy and only the first reaches the
clipboard; the input method row is checked by mckean on sway; `.yardr/test`
passes. Depends on L4.

A new build on Arch needs no design: when `wpewebkit`, `libsoup3`, `glib2`
or `bubblewrap` is updated or rebuilt, the held-back sentence or the
yardmaster files "Prove the page cage on <label>", which runs L3's proof and
adds the line, or names the row that leaked.

## 6. Evidence

### 6.1 The spike

A throwaway C program, `wpe-spike.c` (about 330 lines, on the bead's note
with its fixture; not in the tree), built against the system's
`wpe-webkit-2.0` and `wpe-platform-2.0`. It defines a display, view and
toplevel of its own, answers `yardr-page://page/` with the cage's headers,
uses an ephemeral session with a custom proxy at a loopback port it never
answers, adds `PAGE_RULES` through the content filter store where asked,
ignores every navigation after the first, denies permissions, turns WebRTC
and media off, copies each SHM frame into its own memory, saves one as a
PNG, posts 60 wheel steps 16 ms apart and a pointer sweep, and counts
connections, `CONNECT` lines and DNS queries on its own listeners.

Where it ran:

- **Debian sid, arm64, WebKit 2.54.5**, in docker 29.8.2 on the yard's Mac,
  with seccomp, AppArmor and the masked `/proc` relaxed so that bubblewrap
  could make its namespaces. Under docker's default profile bubblewrap
  failed ("Creating new namespace failed", then "Can't mount proc") and the
  process aborted.
- **Arch, x86_64, `wpewebkit` 2.54.5-2**, the same, under emulation.
  bubblewrap could not start there ("Can't open source /etc: Function not
  implemented") and the process aborted; one run with
  `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1` checked that Arch's package
  answers the same interface with the same rows and the same residue. That
  run proves nothing of the sandbox.

What it printed (Debian sid, rules on, paced):

```text
rows: {"run":"ok","origin":"null","cookie":"refused","storage":"refused SecurityError",
       "websocket":"blocked SecurityError","window.open":"null","webkit.messageHandlers":"absent",
       "rtc":"absent ReferenceError","fetch":"blocked","a.click":"done"}
scroll cpu: 111% of one core over 1791 ms (all processes)
scroll: 60 wheel events, 59 frames, copy 0.51 ms/frame
size 1280x800 scale 1.0 -> buffer 1280x800
frames 184 (shm 184, dmabuf 0), damage rects 146, first frame at 139 ms
LINE port 44173: CONNECT example.com:443 HTTP/1.1
scheme requests 1; tcp listener connections 0; dead proxy connections 1
asked: navigation https://example.com/?words=from-the-page user=0
```

In the network namespace, with the counting resolver:

```text
DNS query: selfcheck.fpfs-test.example.   (four times: the control)
dns queries 4; scheme requests 1; tcp listener connections 0; dead proxy connections 1
```

The four queries are the control's alone; the page's named hosts
(`dnsprefetch.`, `preconnect.`, `prefetch.`, `img.` and `hover.fpfs-test.example`)
were not asked for. At scale 2 the buffer was 2560 by 1600 and the copy
1.8 ms; on a thread of its own the run was the same. Not measured: gpui's
upload of such a frame, a real graphics card, a real sway, an input method,
the clipboard, idle cost of a still page (a still page still sent frames
during the run's load and clicks, which the run did not separate).

Two probes after the critique, in the same Debian sid container
(`debian:sid` with `--device /dev/net/tun` and the relaxed profile above),
as a user with no root; their scripts stay on the bead's note:

- **The counting sink.** Inside `unshare -rn`, a TUN device opened by a
  small Python program as the default route for IPv4 and IPv6, then
  `curl http://203.0.113.7/`, `curl http://[2001:db8::7]/` and one UDP
  datagram to `198.51.100.9:3478`. It printed:

  ```text
  SINK packet ('198.51.100.9', 'udp', 3478) x 1
  SINK packet ('2001:db8::7', 'tcp', 80) x 2
  SINK packet ('203.0.113.7', 'tcp', 80) x 2
  SINK packet ('ff02::2', 'icmp6', 0) x 2
  sink packets 7
  ```

  Each TCP attempt is a SYN and its retry; nothing answered and nothing
  was forwarded. The two to `ff02::2` are the kernel's own router
  solicitations, which the proof leaves out. Not run: the spike's page
  under this sink, which L3 does.
- **The build's hash.** `sha256sum` over `libWPEWebKit-2.0.so.1.11.8`, the
  three `WPE*Process` files, `libWPEInjectedBundle.so`, `libsoup-3.0.so.0`,
  `libgio-2.0.so.0` and `/usr/bin/bwrap` (123 MB in all;
  `libwpewebkit-2.0-1` 2.54.5-1, `libsoup-3.0-0` 3.8.2-2, `libglib2.0-0t64`
  2.90.2-1, `bubblewrap` 0.13.1-1): 59, 42 and 42 ms on three runs, 10
  cores to docker. Arch's `wpewebkit` 2.54.5-2 lists the same files under
  `/usr/lib` [read: archlinux.org's file list]; Arch's `libsoup3` is
  3.8.2-1, `glib2` 2.90.2-1, `bubblewrap` 0.13.1-1 [measured:
  archlinux.org's package API, 16 Dec 2026].

### 6.2 What was read

- footplate at 20a8c80: `src/webview.rs`, `src/window/pages.rs`,
  `src/cage_proof.rs`, `scripts/test-page-cage.sh`, `scripts/release.sh`,
  `scripts/linux-container.sh`, `scripts/shot-linux.sh`, `Cargo.toml`,
  docs/window.md ("Pages"), and the first design whole.
- gpui-pre 0.3.15, gpui-pre-wgpu 0.3.15 and gpui-pre-linux 0.3.15 from
  `~/.cargo/registry`: `src/window.rs`, `src/assets.rs`, `src/input.rs`,
  `src/platform.rs`, `src/platform/keystroke.rs`, `wgpu_atlas.rs`,
  `wgpu_context.rs`.
- WPE WebKit 2.54.5's installed headers (Debian sid `libwpewebkit-2.0-dev`),
  and from WebKit's repository at tag `wpewebkit-2.54.5`:
  `Source/WebKit/WPEPlatform/wpe/WPEView.cpp`, `headless/WPEViewHeadless.cpp`,
  `headless/WPEDisplayHeadless.cpp`, `headless/WPEToplevelHeadless.cpp`,
  `Source/WebKit/UIProcess/API/wpe/WPEWebViewPlatform.cpp`; at
  `webkitgtk-2.54.5`, `Source/WebKit/UIProcess/API/glib/WebKitWebView.h.in`.
- GTK 4's headers (Debian sid `libgtk-4-dev`).
- The `servo` crate 0.9.0 from crates.io: `lib.rs`, `webview.rs`,
  `webview_delegate.rs`, `servo.rs`, `Cargo.toml`, `Cargo.lock`.
- Ladybird at master on 16 Dec 2026: `README.md`,
  `Documentation/ProcessArchitecture.md`, the release notes of 2026.50.2.
- Package lists: Debian 13 and sid (`apt-cache`), Fedora 43
  (`dnf repoquery`) and rawhide (mdapi), Arch (archlinux.org JSON), AUR (RPC).

### 6.3 Checks owed by mckean on his laptop (Arch, sway)

1. `pacman -Q wpewebkit libsoup3 glib2 bubblewrap`: are they 2.54.5-2,
   3.8.2-1, 2.90.2-1 and 0.13.1-1, the builds a proof would name?
2. `bwrap --unshare-all --ro-bind / / true && echo ok`: "ok" means your
   kernel lets bubblewrap make the namespaces WebKit's sandbox needs. It
   does not show that WebKit itself starts there; `footplate --page-check`
   shows that once L2 has landed.
3. After L4, open a kept page and look: is the text sharp at your sway
   output's scale (fractional included)?
4. After L4, scroll a long page: smooth, or does it stutter? (`top` beside
   it says what it costs.)
5. After L4, type `é` with your compose key in a page's text field: does it
   arrive?
6. After L4, with the page holding the keys, press `ctrl+shift+p`: does
   footplate's Pages sheet still close?
7. After L4, point at a link in the page: does the pointer become a hand?

## 7. Open questions

1. **The engine.** Draw pages on Linux with WPE WebKit from the system's
   package, loaded only where it is installed, or keep Open in the browser
   on Linux. WPE costs footplate nothing to ship and is what the spike ran;
   I would take WPE.
2. **Debian 13 and Fedora.** Their packages cannot draw a page this way,
   so they keep Open in the browser until they ship a newer WPE; footplate
   bundles nothing for them. I would accept that.
3. **Where WebKit runs.** In footplate's own process on a thread of its
   own, after a one-time sandbox check in a child, or always in a helper
   child process. The thread is less code; the helper means no WebKit
   failure can ever close the window, at the price of passing frames
   between processes. I would start with the thread and the check.
4. **Who proves Arch's WebKit.** A GitHub job footplate starts by hand when
   Arch updates `wpewebkit`, or you, with one command on your laptop. I
   would take the GitHub job, so it does not wait on you.
5. **What a proof is tied to.** A hash of WebKit's files together with the
   network libraries and sandbox it relies on (`libsoup3`, `glib2`,
   `bubblewrap`), or of WebKit's files alone. The first is fail-closed, but
   pages go back to the browser after every update of any of the four
   until a proof runs; the second asks for fewer proofs but trusts that a
   `glib2` or `libsoup3` update keeps the proxy working. I would take all
   four.
6. **A click on a page's link to your own machine.** On the Mac you
   accepted that clicking such a link opens one empty connection to that
   port before footplate refuses it (ask 41268). Linux will do the same, to
   the port or to the dead proxy; the proof counts it and draws anyway, or
   it holds Linux back until the cage refuses such links before they
   connect. I would accept it as on the Mac, and record the count.
