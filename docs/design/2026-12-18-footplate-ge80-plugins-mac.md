# Installable Lines views on macOS: the helper's cage, Metal, signing, the package and frames

Design footplate-ge80, proposed 2026-12-18. A proposal as it was decided on, not a
description of what the code does today; the decision is on the bead.

## The question

mckean, by mail 379489 (18 December 2026): "this yard takes on the macOS port
of Footplate's Lines plugins. Start with a separate Mac design, then a proof
on Apple silicon once the decisions it needs are made. Bring decisions back
to mckean before anything lands or is released." The Linux design
(`docs/design/2026-12-18-plugins.md` on branch `design/line-plugins`,
fcb52c2) says only that "macOS needs a measured, signed and notarized helper
with equivalent restrictions". This document says what that helper is on
Apple silicon. It covers six things. The first is what contains the child,
and what happens where that cannot be had. The second is how a GPU view gets
Metal inside the cage. The third is how a helper fetched after install is
signed and notarized and passes Gatekeeper. The fourth is what a `.fpview`
holds on a Mac. The fifth is whether a full BGRA frame over a pipe holds at
Retina sizes. The sixth is what the proof must measure, and on which machine.
By mail 379502 mckean adds: "Include a second transport as a design choice.
Keep the existing pipe as the baseline and negotiate any shared surface
explicitly before the payload changes. For the Mac proof, compare IOSurface
and the pipe at the same logical size and 2x scale, including what GPUI costs
to present the frame. Surface ownership, synchronization and teardown are
part of that decision."

Terms used below. A *view* is an installable Lines view: a signed program
that draws a picture of the selected flows for the Lines pane. The *child*
or *helper* is that program running. The *host* is Footplate. *lines-v1* is
the request and reply protocol between them. A *cage* is the set of
restrictions the child runs under. *Seatbelt* is macOS's kernel sandbox, the
one that both `sandbox-exec` and App Sandbox drive. Its rules are written in
SBPL, a Scheme-like profile language.

## What exists today

### In this depot (main at 20a7d26)

- `scripts/bundle-mac.sh`. It builds `Footplate.app` (`CFBundleIdentifier`
  `dev.yardr.footplate`). With `FOOTPLATE_RELEASE_SIGN_IDENTITY` set it signs
  with `--options runtime --timestamp` and one entitlement,
  `com.apple.security.device.audio-input`, and then runs
  `codesign --verify --strict` (lines 103-133). Without that variable it
  signs ad hoc. The app has no `com.apple.security.app-sandbox`. So a child
  it starts cannot use `com.apple.security.inherit` to take a sandbox from
  it, because that entitlement needs a sandboxed parent.
- `scripts/codesign-retry.sh`. Sourced by the signers, it retries codesign
  up to three times when Apple's timestamp server gives no timestamp.
- `scripts/release.sh`:
  - Line 14 and its check: any archive over 25 MiB fails the release.
  - Lines 87-110: `FOOTPLATE_RELEASE_SIGN_IDENTITY` and
    `FOOTPLATE_RELEASE_NOTARY_PROFILE` must both be set or both unset.
  - Lines 178-271, `notarize()`: `xcrun notarytool submit --keychain-profile
    "$profile" --wait --output-format json`, the log on a refusal, then
    `stapler`.
  - Lines 397-405: one app per darwin target (`aarch64-apple-darwin`,
    `x86_64-apple-darwin`), zipped with `ditto -c -k --keepParent --norsrc
    --noextattr`.
- `scripts/release-stage`. It holds the minisign release key flow: the
  operator signs `checksums.txt` by hand with `minisign -S -s $KEYPATH`
  (around line 321). The public key is `YARDR_RELEASE_PUBKEY`.
- `src/main.rs:193`. The binary answers `--page-check` (`wpe::PAGE_CHECK`)
  before any thread starts. This is the existing way Footplate runs itself
  as a single-purpose child.
- `src/webview.rs`, `src/wpe.rs` and `src/cage_proof.rs`. The kept-page web
  view has a cage of its own on each system, an exact list of proved engine
  builds (`PROVED_WEBKIT`, `PROVED_WEBVIEW2`, `PROVED_WPE`) and a proof that
  counts every packet a page could send. That is the yard's existing pattern
  for "prove the cage on this machine, else refuse".
- gpui-pre 0.3.15, which Footplate pins. It has two ways to draw pixels:
  - `RenderImage`. Each new image is uploaded into a texture of its own in
    the Metal atlas (`gpui-pre-apple-0.3.15/src/metal_atlas.rs`, sizes
    clamped to 16384).
  - The `surface` element (`gpui-pre-0.3.15/src/elements/surface.rs`). It
    draws a `CVPixelBuffer`, which wraps an IOSurface (macOS's shared GPU
    buffer object). But `metal_renderer.rs:1204` asserts that the buffer is
    `kCVPixelFormatType_420YpCbCr8BiPlanarFullRange`, a video YUV format. A
    BGRA IOSurface cannot be drawn by the element as it stands.

### The Linux implementation (private reference, not in this depot)

It is in `/Users/mckean/.yardr/reference/lines-plugins-2026-12-18/`, read
only. The `footplate` clone is at `review/plugin-settings` fcd8531. Under
mckean's word it is read and not pushed, fetched or copied here.

- `src/plugins.rs`:
  - The pinned minisign key `RELEASE` and the size limit `MAX` (25 MiB).
  - `Catalog`, `Entry` and `Manifest`, read with `deny_unknown_fields`.
  - `Entry::compatible`: `cfg!(target_os = "linux")` and a platform of
    `linux-<arch>`.
  - The `FPLVIEW1` envelope: a magic, three little-endian lengths, the exact
    catalog, its detached signature, then the ZIP.
  - `safe_name`, which admits only `render`, `view.json` and `assets/...`.
  - `unpack`, which on every launch expands the ZIP into a leased `.stage-*`
    directory in the plugin store.
  - `Plugin::command`, which builds the `bwrap` command line: no network,
    the package read-only, `/dev/dri/renderD*` and parts of `/sys` only for
    a view with `gpu`.
  - `supported()`, which refuses anything but Linux with bubblewrap.
- `src/window/renderer.rs`. This is lines-v1 as built:
  - One JSON line in, at most 8 MiB.
  - Out: a little-endian u32 length, at most 1 MiB of JSON header, then
    exactly W×H×4 BGRA bytes.
  - `Screen::pixels` caps each side at 8192 and the whole at 16,777,216
    pixels.
  - A 15-second watchdog kills a stalled child.
  - One pending job (`async_channel::bounded(1)`).
  - Each frame becomes a `RenderImage` built from an `image::RgbaImage`.
  - There is no transport negotiation: the host always reads the pixels.
- `src/window/line_view.rs:235`. Animation asks for a new frame at most 12
  times a second (`Duration::from_secs(1) / 12`), not 60. Each frame drops
  the image before it (`cx.drop_image`).
- `docs/line-views.md`. The author's guide: permissions (`rail.view`,
  `selection.read`, `lines.read`, `beads.read`, and the optional
  `beads.open` and `gpu`), and the store at
  `$XDG_DATA_HOME/footplate/plugins/v1`.
- `signalbox-rs` at `review/signalbox-view` 0911bb8. Its
  `crates/yard_view/src/bin/signalbox-view.rs` renders with Bevy 0.20 (wgpu,
  so Metal on a Mac) into an image. It reads the image back and writes
  `frame.bgra` to stdout. Its manifest asks for `gpu`.
- `footplate-plugins` at `review/catalog` 273b0cc. `catalog.py` packs
  entries with `--platform` `linux-x86_64` or `linux-aarch64`, signs with
  minisign and writes the envelope.

### What was checked on this yard's Mac

The Mac is an Apple M4 on macOS 26.5.1 (25F80).

- `/usr/bin/sandbox-exec` is present.
- `libsystem_sandbox.dylib` still exports `sandbox_init_with_parameters`,
  `sandbox_check` and `sandbox_check_by_audit_token`.
- The SDK's `sandbox.h` marks `sandbox_init` deprecated since 10.8 ("may be
  removed in a future release").
- This command printed `Operation not permitted`, so a fresh Seatbelt
  profile is still enforced on this release:

      sandbox-exec -p '(version 1)(allow default)(deny file-read* (subpath "/Users/mckean/Documents"))' /bin/ls ~/Documents

## The proposal

The Mac reuses everything above the launch line: the manifest, the catalog,
the envelope, the store, Settings, the drawer, selection, animation, frame
checking and `renderer.rs`'s worker. Four things are new, and only for the
Mac: a launcher, a payload layout, a signing script, and an optional
negotiated surface transport. The Linux design is not changed. Each place
below where a pick is the operator's names the open question by number.

### 1. The cage: a fresh Seatbelt profile, applied by Footplate's own trampoline

Footplate starts no view directly. It starts itself as a trampoline, the way
it already answers `--page-check` first in `src/main.rs`:

    footplate --view-cage <cpu|gpu> --package <dir> -- <dir>/Render.app/Contents/MacOS/render

The trampoline runs before any thread starts. It does five things:

1. It closes every descriptor but 0, 1 and 2 (and 3 for the shared transport
   below).
2. It clears the environment down to `PATH=/usr/bin:/bin`, and sets `HOME`
   and `TMPDIR` to a scratch directory: a fresh private temporary directory
   under the person's `DARWIN_USER_TEMP_DIR` (`/private/var/folders/...`),
   which is never inside their home. The scratch `HOME` is there because
   some libraries refuse to start without a writable `HOME`; it is the
   child's, it is allowed by the profile, and it is not the boundary.
3. It calls `sandbox_init_with_parameters` with the view's profile, which is
   compiled into Footplate.
4. It writes one status byte to a close-on-exec pipe only on failure.
5. It calls `execve` on the helper.

A Seatbelt sandbox survives `exec`, so the helper starts inside the profile.
This is how `sandbox-exec` itself works, and how Chromium applies its
profiles. The host reads the status pipe. EOF means the exec happened inside
the profile. Before it writes the first request, the host also calls
`sandbox_check(pid, NULL, SANDBOX_FILTER_NONE)` and two checks for specific
operations: one on network outbound, and one on a file read of the person's
own home. That path is the host's, not the child's: the host reads it with
`getpwuid(getuid())->pw_dir` (the user database, so a changed `HOME` in the
host's environment cannot move it) before it starts the trampoline, and
probes that directory and `<home>/Library` against the child's pid. A probe
of the child's `$HOME` would check the scratch directory, which the profile
allows, and would refuse a child that is caged correctly. The host refuses
to go on unless the first check says the child is sandboxed and the others
say it is denied. The host also refuses where the scratch directory resolves
inside the person's home, since its allow would then open part of it. A
trampoline error, a missing symbol, an exec outside the profile or any
failed check is the Linux rule: launch is refused and the tile says why.
There is no unsandboxed fallback.

The profile starts from `(deny default)`. It allows only these:

| What | Allowed |
|---|---|
| Files, read | the package directory; `/System`, `/usr/lib`, `/usr/share` (dyld's shared cache, system frameworks, ICU); `/Library/Apple/System`; `/private/var/db/timezone`; the private temporary directory |
| Files, write | the private temporary directory only; for `gpu` alone, its Metal cache directory too (below) |
| Home | nothing of the person's: no `~`, no `~/Library`, no container. The scratch `HOME` above is the child's own and lies outside it |
| Network | nothing. No `network-outbound`, `network-inbound` or `network-bind`, local sockets included |
| Processes | `process-exec` of the helper's own path only; no `process-fork` (a view that needs threads uses threads) |
| Mach services | a short named list: `com.apple.system.logger`, `com.apple.logd`, the font server for a view that draws text with CoreText, and, for `gpu` alone, `com.apple.MTLCompilerService` (Metal compiles shaders in a separate Apple process) and `com.apple.bsd.dirhelper` (which names Metal's cache directory) |
| IOKit | a CPU view: none. A GPU view: see section 2 |
| Other | no WindowServer (`com.apple.windowserver.active`), no pasteboard (`com.apple.pasteboard.1`), no Apple Events, no `com.apple.coreservices.launchservicesd`, no TCC-guarded service (camera, microphone, screen capture) |

The child cannot open a window, read the pasteboard or reach any other
service a desktop app would. That is stricter than App Sandbox, which allows
a window and the pasteboard by default. The child leaves nothing on disk: its
temporary directory goes when the host ends it, as Linux's `--tmpfs /tmp`
does. This keeps the Linux design's "no separate plugin data directory".

A GPU view has one more directory, for the life of one launch: its Metal
shader cache. Metal keeps that cache nowhere but in the per-user cache
directory dirhelper names, under the main bundle's `CFBundleIdentifier`,
and with no cache each pipeline compiles cold: 12.6 s to Signalbox's first
frame, against 3.8 s with one (footplate-qxxb, M4, macOS 26.5.1; uncaged
cold is the same 3.8 s). So the gpu profile also allows dirhelper, a
metadata read of each directory above the cache (from `/var`, the link,
down to `C`), and reads and writes in
`$(getconf DARWIN_USER_CACHE_DIR)dev.yardr.footplate.view.<id>`. The id is
the catalog's, and the bundle's `CFBundleIdentifier` (sealed by its
signature) must name it, so that no view names another's cache. The host
empties that directory before the launch and again when the view ends, so
nothing in it outlives the launch. Keeping it between launches (0.7 s to a
warm first frame) would let a view leave data, shader binaries among them,
for its next launch; that is decided with the launcher.

The exact list of Mach services and files a Bevy helper needs is not known
until the proof has run one under `(deny default)` with the denials logged.
The table above is the starting profile, not the final one. Proof bead B2
produces the final one, and every rule it adds is named in the bead's note.

What each option of open question 1 would read, and leave behind:

- **Seatbelt by trampoline (above).** It reads the package, the system paths
  in the table and its private temporary directory. It leaves nothing behind.
  The host checks it with `sandbox_check` before it sends anything. The risk
  is the API: `sandbox_init*` has been deprecated since 10.8. It works on
  26.5.1 today, and Chromium, Firefox and Apple's own WebKit still depend on
  it. If a release removes it, the launcher fails, and the Linux rule refuses
  the launch. It never falls back.
- **App Sandbox helper.** The helper is signed with
  `com.apple.security.app-sandbox` and no `network.client` or
  `network.server`, so it has no network. libsecinit sets the sandbox up as
  the process starts, after `exec`, so the host can only check it with
  `sandbox_check` after the child is running. That needs a ready message
  before the first request, which lines-v1 does not have today. The child
  reads its own bundle, the system and its container. Its home is the
  container `~/Library/Containers/dev.yardr.footplate.view.<id>/`, which the
  system creates on first launch. The container stays after the view is
  removed. On macOS 14 and later, Footplate deleting it may raise the "would
  like to access data from other apps" prompt. Whether the same Team ID
  avoids that prompt is untested. The default profile also allows
  WindowServer, the pasteboard and many Mach services, and an entitlement
  cannot narrow them.
- **Both.** The helper carries `app-sandbox` and `inherit` and runs under the
  trampoline's profile. This is untested. Apple documents `inherit` for a
  child of an App-Sandboxed parent, and Footplate is not one. A process that
  is already sandboxed and starts an App-Sandboxed binary without `inherit`
  is known to fail at start. Proof bead B2 tries this once and reports it. It
  is not proposed as the default.

### 2. Metal inside the cage

Metal needs no entitlement under App Sandbox or the hardened runtime. Under a
`(deny default)` profile it needs these:

- `iokit-open` of the GPU's user clients. On Apple silicon these are the AGX
  family (`AGXDeviceUserClient` and its kin) and `IOSurfaceRootUserClient`.
- `iokit-get-properties` on the GPU service.
- `mach-lookup` of `com.apple.MTLCompilerService`.
- Read access to `/System/Library/Extensions` (the AGX bundles) and
  `/Library/GPUBundles`.
- A per-view, per-launch Metal cache, as described above. The `gpu` profile
  allows dirhelper, metadata reads of the cache's resolved parent paths and
  `/var` alias, and file reads and writes under that view's cache directory.
  Footplate empties it before launch and after the view ends, so it cannot
  carry shader data into a later launch.

These rules go in the `gpu` profile only. A view without the `gpu`
permission gets no `iokit-open` at all. The exception is
`IOSurfaceRootUserClient`, and only where the surface transport is
negotiated (section 5). Since `(deny default)` denies IOKit unless allowed,
a CPU-only view's profile does deny every GPU class.

Once a view has `gpu`, the cage can no longer deny these:

- **The AGX kernel driver's attack surface.** Its user clients take
  structured calls from the child straight into the kernel. A bug there is a
  kernel compromise, and Apple's security notes have fixed such bugs in most
  years. Seatbelt can allow or deny opening a class. It cannot filter the
  calls made after opening.
- **MTLCompilerService.** It parses the child's shader source. Apple runs it
  in its own sandbox, but it is still a parser reachable from the child.
- **The GPU as a side channel**, for timing and for memory pressure that
  other apps can see.
- **Other processes' GPU work.** The cage cannot stop the child from using
  the GPU heavily, slowing the window and every other app.

That is the same thing the Linux design accepts when it binds
`/dev/dri/renderD*` for `gpu`. It is why both designs keep the boundary to
first-party signed code: the cage limits what a mistake can reach, and it
does not make untrusted native code safe. Open question 4 asks whether
Signalbox, the one GPU view, ships on the Mac in v1.

### 3. Signing, notarization and quarantine

A bare Mach-O can be signed and notarized, but `stapler` cannot attach the
notary ticket to it. A bundle can carry a stapled ticket inside it
(`Contents/CodeResources`), so Gatekeeper passes it without asking Apple
while offline. So the helper is a bundle: `Render.app`, with
`CFBundleIdentifier` `dev.yardr.footplate.view.<id>`, `LSBackgroundOnly`
true and its executable at `Contents/MacOS/render`. An `.xpc` bundle is left
out. An XPC service must sit inside the host's own signed bundle
(`Footplate.app/Contents/XPCServices`), and a view fetched after install
cannot be put there without breaking Footplate's signature.

Signing is a new script, `scripts/sign-view-mac.sh <Render.app>`, built on
`bundle-mac.sh` and `codesign-retry.sh`:

- It uses the same `FOOTPLATE_RELEASE_SIGN_IDENTITY` (the Developer ID
  Application identity) and `FOOTPLATE_RELEASE_NOTARY_PROFILE`, both set or
  neither, as `release.sh` refuses.
- It signs with `--options runtime --timestamp`. There are no entitlements
  under the Seatbelt pick, and under the App Sandbox pick there is only
  `com.apple.security.app-sandbox`.
- It notarizes with the same `notarytool submit --wait`, log on refusal,
  `stapler staple` and `stapler validate` as `release.sh`'s `notarize()`.
  That function moves to a sourced file the two scripts share, as
  `codesign-retry.sh` is shared.
- mckean runs it by hand on his Mac, as he runs the app's signing and the
  minisign step today. No key or keychain profile reaches CI or an agent.

The host does not lean on Gatekeeper alone. At install, and again on each
launch, it checks the bundle with `SecStaticCodeCheckValidity`, using
`kSecCSStrictValidate | kSecCSCheckAllArchitectures` and this requirement,
compiled into Footplate:

    anchor apple generic and certificate leaf[subject.OU] = "<mckean's Team ID>"
      and identifier "dev.yardr.footplate.view.<id>"
      and certificate 1[field.1.2.840.113635.100.6.2.6] exists

The last clause is the Developer ID CA. The check is in addition to, and
after, the minisign check over the catalog. Minisign stays the trust root,
the same as on Linux. Code signing only proves the bundle on disk is the one
mckean signed.

Footplate fetches with its own HTTP client (`fetch::get`) and sets no
`LSFileQuarantineEnabled`. So a fetched helper carries no quarantine flag
and Gatekeeper never checks it. Open question 2 is whether the host should
set `com.apple.quarantine` on the extracted bundle anyway, so that
Gatekeeper's notarization and revocation check and XProtect run once at
first launch. Notarization is done either way, so that the helper "passes
quarantine by itself" when a person copies it by hand or the Mac flags it
for another reason.

### 4. The package

The `.fpview` envelope, the catalog and the verification order are Linux's,
unchanged. A Mac entry has `platform` `macos-aarch64`, since Rust's
`env::consts::ARCH` on Apple silicon is `aarch64`. `Entry::compatible` gains
that arm. The ZIP payload holds:

    view.json
    Render.app/Contents/Info.plist
    Render.app/Contents/MacOS/render
    Render.app/Contents/Resources/...        (the view's assets)
    Render.app/Contents/_CodeSignature/CodeResources
    Render.app/Contents/CodeResources        (the stapled ticket)

`safe_name` gains a Mac arm that admits `Render.app/` paths. Symbolic links
stay refused, which means the bundle can embed no framework, since a
framework's `Versions/Current` is a link. The executable must be statically
linked apart from system libraries, as a Rust binary is. Unpacking sets mode
0755 on `Contents/MacOS/render` and 0644 on the rest. Assets move inside the
bundle, so the code signature seals them. An asset outside it would be
covered only by the catalog's SHA-256.

The bundle is **per arch**. Footplate already ships one app per darwin
target, and a universal helper roughly doubles the size. The Linux packages
of Signalbox with an external renderer were 19.15 and 23.33 MiB. An arm64
Mach-O of the same code is about the same size. The signature adds about one
32-byte hash per 4 KiB page, roughly 1%, plus the ticket. That puts an
aarch64 package near the 25 MiB limit and a universal one well past it
(about 40 to 46 MiB). Proof bead B1 measures the signed sizes. Open question
5 is whether v1 builds `macos-x86_64` at all.

On Linux the package is expanded again into a leased staging directory on
every launch. On the Mac, expanding a signed bundle to a new path each time
costs a full signature check of every file and, if quarantined, a fresh
Gatekeeper check of a path it has never seen. Open question 3 is whether the
Mac expands once at install into `~/Library/Application Support/footplate/plugins/v1/<id>/`,
made read-only, and checks it with `SecStaticCodeCheckValidity` on each
launch, or keeps Linux's expansion on each launch.

### 5. Frames: the pipe stays the baseline; a shared surface is an opt-in that is negotiated

**What the pipe costs at Retina sizes.** The frame is the Lines pane at
device scale, not the window. lines-v1 already sends `screen` as the pane's
logical size and scale. Animation asks for at most 12 frames a second
(`line_view.rs:235`). The 60 fps in the bead's notes is not what the host
asks for. On this yard's Mac (5120×2880, scale 2):

| Pane (logical) | Device pixels | One frame | At 12 fps |
|---|---|---|---|
| 1440 × 900 (the Linux spike's size) | 2880 × 1800 | 20.7 MB | 249 MB/s |
| 2200 × 1400 (a large pane on a full-screen 5K window) | 4400 × 2800 | 49.3 MB | 591 MB/s |
| 2560 × 1440 (the whole 5K screen) | 5120 × 2880 | 59.0 MB | 708 MB/s |

The last row is within the 16,777,216-pixel cap. Each pipe frame is copied
several times:

1. The child reads its GPU frame back to memory (GPU views).
2. The child writes it into the pipe (kernel copy).
3. The host reads it into a `Vec` (kernel copy).
4. gpui uploads it into a new atlas texture.

That is about 200 MB of memory traffic per large frame, and a macOS pipe
moves it 64 KiB at a time. Whether that holds at 12 fps without visible lag,
and what host CPU it costs, is the proof's first measurement. Linux at scale
1 never sent more than a quarter of this.

**The surface transport, as an opt-in that is negotiated.** lines-v1 gains
one optional request field and one optional header field. A host that does
not offer them, and a child that does not know them, behave exactly as today.
That covers the Linux host and every Linux child. The Linux design is
untouched.

- The first request may carry `"transports":["pipe","iosurface"]`. A child
  that does not know the field ignores it and replies with pixels, as
  today.
- A child that takes the offer replies, to that request only, with a header
  carrying `"transport":"iosurface"` and no pixels. From the next request
  on, the host sends a `"surfaces":N` field once it has made the ring, and
  each later header names `"surface":i`, an index into the ring, in place of
  the pixels.
- A header with neither field is a pipe frame. The host reads the pixels
  after it, as now. A `surface` field before the ring exists, an index out
  of range, or a surface the host has not handed back is invalid data, and
  the worker ends the child as it does today.

Who owns the surfaces, how they are synchronized and how they are torn down:

- **Ownership.** The host owns every surface. It makes a ring of three BGRA
  IOSurfaces at the request's device size (`IOSurfaceCreate`, not global).
  It sends their Mach ports to the child once, and makes a new ring on a
  resize. The child cannot allocate surfaces the host must track, and the
  sizes are the host's own, so the `size` check of `read_frame` is kept by
  construction.
- **Handing ports over.** A pipe cannot carry a Mach port. Before the spawn,
  the host checks in a bootstrap name for that one child,
  `dev.yardr.footplate.lines.<host pid>.<child n>`, as Chromium's
  MachPortRendezvous does. The child's profile allows `mach-lookup` of that
  one name and no other. The child looks it up once and receives the ring's
  ports in one Mach message. Whether `bootstrap_check_in` of such a name
  works from a non-launchd process on 26.5 is a thing proof bead B3 must
  show first.
- **Synchronization.** The request and reply are the fence. The child may
  write only to the surface the host last released, and replies only after
  its GPU work on it has completed (`waitUntilCompleted`, or `IOSurfaceLock`
  and `IOSurfaceUnlock` for a CPU writer). The host does not hand that
  surface back until the next frame has replaced it on screen. With three
  surfaces, one is on screen, one is being drawn and one is free.
- **Teardown.** When the child exits, is killed or times out, the host
  revokes the bootstrap name, drops its own references and frees the ring.
  The child holds only send rights, so nothing outlives the host's
  references. Leaving the view ends the child, as now.

**Presenting a surface in gpui.** The full gain needs the surface to be
drawn without a copy, and gpui-pre 0.3.15's `surface` element asserts YUV
420 (`metal_renderer.rs:1204`). There are three ways forward:

- Patch gpui-pre to accept a BGRA `CVPixelBuffer` as a single-plane texture.
  This is a fork under `[patch.crates-io]`, or a change upstream in Zed.
- Have the host copy the surface into a `RenderImage`. This saves the two
  pipe copies but keeps the atlas upload.
- Convert to YUV. This blurs chroma at text edges and is not proposed.

A cheaper middle step needs no Mach ports. The host passes a shared memory
descriptor as fd 3 (`shm_open`, then unlinked) and the child writes BGRA
into it. This also saves the pipe copies, keeps the atlas upload and needs
no gpui patch. The proof measures it as a third arm.

Open question 6 is whether the surface transport is built, and which form of
it. The recommendation there is to decide from the proof's numbers.

### 6. What the proof measures, and where

Everything runs on this yard's Mac: Apple M4, macOS 26.5.1, the 5120×2880
display, scale 2, release builds. A second run on an Intel Mac is needed only
if open question 5 keeps x86_64. Each measurement is run at the same logical
size at scale 1 and at scale 2, at two pane sizes (1440 × 900 and 2200 ×
1400), at fit (still) and animating (12 fps asked) for 30 seconds each.

| Measure | How |
|---|---|
| CPU of host and child, at fit and animating | `ps -o %cpu` sampled each second, or `powermetrics --samplers tasks` |
| RSS of host and child | `ps -o rss` peak and at steady state |
| Frame latency: request written to frame on screen, p50 and p95 | the worker's `started` to the frame's paint, logged (the debug build already prints request to read) |
| Throughput: frames delivered against frames asked | the same log |
| GPUI's cost to present: atlas upload and draw, per frame | timing around `RenderImage` creation and paint, against `surface` with a patched gpui |
| The three transports (pipe, shared fd, IOSurface) side by side | the same scene, sizes and scale; a synthetic CPU child and Signalbox |
| Signed package sizes | `.fpview` size for aarch64, and universal for comparison, after signing and stapling |
| Fetch to first frame | from download start to the first painted frame, with the bundle quarantined (first launch and second launch) and not quarantined |
| Launch cost per pick of open question 3 | `SecStaticCodeCheckValidity` time on the installed bundle; expansion and check time on each launch |
| Cage held | for each profile: network, a read of the person's home (the `pw_dir` path and `<home>/Library`, as the host probes them; not the child's scratch `HOME`), pasteboard, WindowServer and an IOKit GPU open from a CPU view, each denied and seen in `log stream --predicate 'sender=="Sandbox"'`; `sandbox_check` true before the first request |
| Shader cache cost | a GPU view's first frame with an empty private cache, against a warm one outside the cage |

A pass for the pipe means p95 latency under 83 ms (one frame at 12 fps) at
2200 × 1400 at scale 2, and the host's own CPU while animating no more than
twice the Linux spike's 13.74% combined figure. If the pipe passes, open
question 6's recommendation is to keep it alone.

## Left out

- **A Python or script view on the Mac.** The Linux sample `stops` is a
  Python script. On the Mac, a script's code signature lives in extended
  attributes, which the ZIP strips. `/usr/bin/python3` is also a shim that
  may start the Command Line Tools installer. v1 on the Mac takes only a
  signed Mach-O in a bundle. The sample stays a development aid run with a
  test key.
- **XPC services and launchd agents.** An XPC service must sit inside
  Footplate's signed bundle, and a launchd agent is a system-wide thing that
  outlives the window. Neither fits a view fetched after install.
- **Universal bundles.** They are left out on size (section 4).
- **Endpoint Security, the Virtualization framework or a separate user
  account as the cage.** Each needs privileges, an entitlement Apple must
  grant, or setup by the person. Each is far beyond what the Linux design
  asks.
- **Third-party views and a trust model for them.** Out of scope, as on
  Linux.
- **Any change to the Linux design, the catalog format or the Linux
  launcher.** The Mac additions are a platform string, a `safe_name` arm,
  a launcher, and lines-v1 fields that are optional and ignored where not
  offered.
- **Anti-replay and file-type marking in the catalog.** These were already
  raised with the Linux side (mail 379408's answer: a serial or date in the
  signed catalog, and signed bytes that say what kind of file they are). The
  Mac takes whatever form the Linux side settles, in the same catalog. It
  adds no form of its own.
- **Windows.**

## Open questions

Each is the operator's to decide. Each is filed as its own pick on this bead
(`yardr bead ask`), so mckean sees them one at a time before the stage card.
They depend on the four product choices still open on the Linux design, and
most of all on "Linux first, or wait for the Mac".

**1. What contains the child?**

- (a) A fresh Seatbelt profile, applied by Footplate's own trampoline. This
  is the strictest profile and leaves nothing on disk. The host checks it
  before it sends anything. It costs a profile to keep up, and it relies on
  an API deprecated since 10.8; if Apple removes it, views stop and
  nothing falls back.
- (b) An App Sandbox helper. The API is supported. It leaves a container on
  disk, allows a window and the pasteboard by default, and can be checked
  only after the child is running.
- (c) Both. Untested, and possibly impossible with a parent that is not
  sandboxed.

Recommended: (a). It is the only option that matches the Linux cage's "no
home, nothing left behind, checked before launch". Removal of the API ends in
a refusal, not in a weaker cage.

**2. Should the host set quarantine on what it extracts?**

- (a) Yes. Gatekeeper's notarization and revocation check and XProtect run
  once at first launch. The cost is a slower first launch (measured in B4),
  and a revoked ticket stops the view.
- (b) No. Minisign and the host's own `SecStaticCodeCheckValidity` check
  are the only checks. The helper is still notarized.

Recommended: (a), with the install expanded once (question 3), so the check
happens once per version and not on each launch.

**3. Expand the bundle once at install, or on every launch as Linux does?**

- (a) Once, into a read-only directory in Application Support, checked by
  code signature on each launch. This means a store layout that differs from
  Linux.
- (b) On every launch, into a leased staging directory as Linux does. This
  means a full signature check, and with quarantine a Gatekeeper check, each
  launch.

Recommended: (a), if B4 shows a launch cost under (b) that a person would
notice. Otherwise (b), for one code path.

**4. Does Signalbox, the GPU view, ship on the Mac in v1?**

- (a) Yes, under the `gpu` profile. The AGX driver's attack surface is open
  to it (section 2).
- (b) CPU views only in v1. No first-party CPU view exists yet besides the
  Python sample, so this means no Mac view at first.

Recommended: (a), as Linux grants render nodes for `gpu`. The code is
first-party and signed.

**5. Which arches?**

- (a) aarch64 only for the preview. One proof machine, and Intel's GPU
  classes stay out of the profile.
- (b) aarch64 and x86_64, per arch, as Footplate ships. This needs an Intel
  Mac to prove the GPU profile on.
- (c) Universal. Over 25 MiB, so it is refused by `release.sh`'s limit.

Recommended: (a). Intel Macs can still run Footplate, but they see no
installable views.

**6. Build a second frame transport?**

- (a) Pipe only. Mac frames at the pane's size and scale, as Linux.
- (b) Add the shared fd transport, negotiated. It saves two copies and needs
  no gpui change.
- (c) Add the IOSurface transport, negotiated. The fewest copies, but it
  needs a gpui-pre patch for BGRA surfaces, the bootstrap rendezvous, and
  `IOSurfaceRootUserClient` in every profile that uses it.
- (d) Decide from the proof.

Recommended: (d). Build B1 to B3, then choose (a) if the pipe meets the pass
in section 6, else the cheapest of (b) or (c) that does.

**7. Who signs the helpers, and in which run?**

- (a) mckean, by hand on his Mac, with a separate script
  (`scripts/sign-view-mac.sh`), the same Developer ID and the same notary
  profile. A view's release is separate from Footplate's.
- (b) Inside `release.sh`, so each Footplate release re-signs the views. That
  ties view releases to app releases.

Recommended: (a). It matches the minisign step, which is also by hand, and
it lets a view be updated without a Footplate release.

## The beads it would become

None is filed. They would be filed once the questions above are answered.
All run on this yard's Mac (Apple M4, macOS 26.5.1, 5120×2880). Each builds
on the private reference implementation through the normal review flow, as
mckean asked. Nothing is published, pushed outside the yard or released.

**B1. Mac payload and signing of a view (measure sizes).**

- Goal: build Signalbox's `signalbox-view` as `Render.app` for
  aarch64-apple-darwin. Sign and notarize it with a new
  `scripts/sign-view-mac.sh` that shares `notarize()` with `release.sh`. Pack
  it as a `macos-aarch64` `.fpview` with a test key. Do the same once as
  universal, for size only.
- Where to look: `scripts/bundle-mac.sh`, `scripts/release.sh:178-271`,
  footplate-plugins' `catalog.py --platform`, signalbox-rs's
  `crates/yard_view`.
- Done when: the signed sizes of both are on the note; `stapler validate`
  and `spctl -a -t exec -vv` pass on the unpacked bundle; and the signing
  step is run by mckean, not by the bead (the bead leaves the command for
  him).
- Depends on: questions 5 and 7.

**B2. The Seatbelt trampoline and its profiles (measure the cage).**

- Goal: `footplate --view-cage <cpu|gpu>` with the profiles of section 1,
  the close-on-exec status pipe and the host's `sandbox_check`, and refusal
  where any of them fails. Run a synthetic CPU child and Signalbox under it,
  with denials logged until the profile is minimal. Try open question 1's
  "both" once and report it.
- Where to look: `src/main.rs:193` (`--page-check`), the reference
  `src/plugins.rs` `Plugin::command` and `supported`, `src/cage_proof.rs`'s
  pattern.
- Done when: every row of "cage held" in section 6 is shown denied in
  `log stream`; `sandbox_check` is true before the first request, with the
  home probe on the person's `pw_dir` path and a read of the child's scratch
  `HOME` shown allowed beside it; a child started outside the profile is
  refused; a scratch directory placed inside the person's home is refused;
  and the final profile's every allow is listed with why.
- Depends on: question 1. B4 depends on this bead.

**B3. Frame transports measured (pipe, shared fd, IOSurface).**

- Goal: a throwaway spike under `spikes/` (its own cargo workspace, as
  `spikes/voice-harness/` is) that draws the same scene three ways into a
  gpui-pre window. It records CPU, RSS, p50 and p95 latency, throughput and
  gpui's present cost at the sizes, scales and modes of section 6. The
  IOSurface arm includes the bootstrap rendezvous and a local gpui-pre patch
  for a BGRA surface.
- Where to look: the reference `src/window/renderer.rs` and `line_view.rs`;
  `gpui-pre-apple-0.3.15/src/metal_renderer.rs:1178-1240`.
- Done when: the table is on the note with the commit, and says for each arm
  whether it meets the pass of section 6.
- Depends on: none (it can start at once). It informs question 6.

**B4. Fetch to first frame through Gatekeeper.**

- Goal: install the B1 package through the reference install path, extended
  with the Mac's `Entry::compatible` and `safe_name` arms and
  `SecStaticCodeCheckValidity`, both with quarantine set and without. Expand
  once and expand each launch. Time from fetch to first frame, first launch
  and second launch.
- Where to look: the reference `src/plugins.rs` (`install`, `unpack`,
  `command`), B1's package, B2's launcher.
- Done when: the four timings (quarantine or not, by expansion once or each
  launch) and the signature check's time are on the note.
- Depends on: B1 and B2. It informs questions 2 and 3.

**B5. The Mac launcher in the product (only after the picks).**

- Goal: the chosen cage, package layout, signature check and transport,
  behind `cfg(target_os = "macos")`, on top of the reviewed Linux branches.
  The rules are plain functions tested on any system, as the depot's
  conventions ask.
- Done when: a signed Signalbox draws in the Lines pane on the proof Mac,
  under the cage, with its measurements within section 6's pass; a refusal
  shows its reason in Settings where the cage cannot be had; and the macOS
  and Linux gates pass.
- Depends on: B1 to B4 and every open question answered. It is not filed
  until mckean says the Mac work goes ahead.
