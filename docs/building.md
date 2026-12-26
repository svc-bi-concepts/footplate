# Building footplate

What a build needs, how a release is made and checked, how the screenshots are
taken, the icon, and what each file of the code holds. Part of footplate's
manual; the [README](../README.md) is the front door.

## Building

Rust 1.100.1, which `rust-toolchain.toml` at the root names, with rustfmt
and clippy: rustup installs it on the first cargo command in the checkout.
gpui-pre 0.3.15 calls `str::trim_prefix`, which Rust 1.99 does not have. And
what gpui needs of the system:

- macOS: the Xcode command line tools. The Metal toolchain, a separate
  download since Xcode 26, is not needed: gpui-pre's platform crate,
  `gpui-pre-platform`, is built with its `runtime_shaders` feature, which
  compiles the shaders when the window opens. Without it the crate's build
  script compiles them with Xcode's `metal`, which the yard's Mac does not
  have (`xcrun -sdk macosx metal` says the Metal toolchain is missing, 3 Dec
  2026).
- Linux: the development packages gpui builds against, which are those Zed
  lists for building from source: X11 and Wayland, xkbcommon, fontconfig and
  a Vulkan loader, and ALSA's, for a voice session's microphone and speaker
  (`libasound2-dev`, found by `pkg-config`); to run, a Vulkan driver (Mesa's
  software one will do) and ALSA's library, `libasound.so.2` (Debian's
  `libasound2t64`), which the program is linked to: without it footplate does
  not start at all, voice on or off, and the archive does not carry it.
  The yard runs on a Mac and so does the gate: the Linux build is tried by
  hand, in a container (Debian 13, arm64) under Xvfb and under a headless
  sway. `.github/workflows/linux.yml` runs `cargo build` and `cargo test` on
  Debian 13, on a GitHub runner, by hand and on no push (the command is
  below). A private mirror runs the depot gate (`sh .yardr/test`) on Linux on
  each push to it. Its workflow is added as the branch is pushed there and is
  not in this repository, and the local no-mistakes run does not wait for it
  (`.no-mistakes.yaml`).
- Windows: the MSVC toolchain (`x86_64-pc-windows-msvc`, with the version
  `rust-toolchain.toml` pins) and the Visual Studio Build Tools with the C++
  workload, which bring the linker and the Windows SDK (`gpui-pre` embeds a
  manifest with its resource compiler). A debug build compiles gpui's shaders when the window opens; a
  release build compiles them with the SDK's `fxc.exe`, which
  `GPUI_FXC_PATH` names if the build does not find it. The jobs in
  `.github/workflows/windows.yml` run `cargo build` and `cargo test` on a
  `windows-latest` runner when a release asks, or by hand, and build the
  release's zip there (below); the gate runs on a Mac and tries no Windows.

Some tests are macOS's alone (`cfg(target_os = "macos")`), so no Linux run
has them and the Mac's gate does: among them
`the_macs_authorization_status_is_read_as_the_consent_it_means`
(`src/audio.rs`), `the_center_answers_in_a_bundle_and_is_left_alone_outside_one`
(`src/notify.rs`) and `this_mac_names_its_macos_and_webkit_build`
(`src/webview.rs`).

gpui is gpui-pre 0.3.15, a weekly snapshot of Zed's gpui on crates.io, named
`gpui` in `Cargo.toml` and pinned exactly there, as gpui-kit 0.12.0 pins it;
`Cargo.lock` is committed: the gate builds with `--locked`.

Compiling gpui's tree takes a while, and every fresh worktree would pay it
again. The gate keeps the built dependencies of a worktree that passed it,
in `~/.cache/footplate-warm-target`, and a fresh worktree starts from that
copy, compiling only footplate itself. The cache keeps the dependencies
only: each compile of footplate leaves object files that nothing removes,
so a gate that passes cleans footplate out of the worktree's `target` before
it takes the copy, and you run `cargo build` again before you run a binary
there. Deleting the cache costs only the time to rebuild it.

If you set `CARGO_TARGET_DIR` or `CARGO_BUILD_TARGET_DIR`, the gate uses
that directory instead of the worktree's `target`. The first takes precedence.
Relative paths start at the worktree. The gate seeds only a missing or empty
directory, using Python 3 to install the copy in one rename. After a pass
it cleans footplate out of the cache copy and leaves your explicit target
built. The gate discards a copy that contains symbolic links because cleaning
through a link could remove files from a live build.

On GitHub Actions only self-hosted Macs seed from and refresh the cache
(`RUNNER_ENVIRONMENT=self-hosted` and `RUNNER_OS=macOS`). The mini keeps
its cache between jobs. The Linux job runs in a container whose home goes
away after each run. The gate leaves the cache alone on all other runners
and when either variable is missing.

When nothing compiled changed
since `$YARDR_BASE` (else `origin/main`): nothing under `src/`, `assets/`,
`vendor/gpui-pre-apple/` or `.cargo/`, none of `build.rs`, `Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`, `.yardr/test` or `scripts/test-gate.sh`, no file named
in `src/` or `build.rs`, and no deleted file, `.yardr/test` prints a skip line
and exits 0 without seeding, running cargo or writing the cache (a missing
base, git failure or empty diff runs in full).

The gate also runs `sh scripts/test-view-stage.sh` on a full run and when
only the view flow or its scripts changed. It uses git, jq and Python 3
with stand-ins for the yard, cargo, Docker, minisign and the Mac tools.
In the same way it runs `sh scripts/test-shots.sh` on a full run and when only
the shot scripts or their tests changed: every `scripts/test-shot-*.sh`, side by
side, with stand-ins that need no build and no display. One that cannot run on
this system exits 77 and is said to be skipped.

For a full run, `.yardr/test` asks `yardr compute` for one ticket before
touching the cache. It shares a ticket the caller already holds. A landing
asks with `--class landing` and leaves the time in the queue out of its
deadline. Without a `yardr` on PATH that knows `compute`, the gate says so
and runs without a ticket. Where the build host provides
`~/ws_yardr/integrations/gate-slot.sh`, a full run also takes a shared slot
unless the caller holds one (`YARD_GATE_SLOT_HELD`).

The warm cache may be a link to a directory on another volume: the yard keeps
its build caches off the internal disk. The gate then reads and replaces the
directory the link names, beside it, and the link stays. A link to a
directory whose parent is missing (the volume not mounted), or links that do
not end, leave the cache alone, and the gate runs without it.

A build of your own has no installer. The binary is the application, so copy
it where you like and run it. A release is installed as
[Installing](../README.md#installing) says.

On macOS a script wraps it as an application for Finder, with the icon as
an icns:

    cargo build --release && scripts/bundle-mac.sh

That is the whole of it. `target/Footplate.app` runs on a double-click and
can be moved to `/Applications`. It is signed ad hoc, with no identity, so
that its signature carries the bundle's id, which macOS files an
application's [notifications](window.md#notifications) under; it is not notarized,
so it is for the Mac that built it. The script needs `sips` and `iconutil`, which
macOS has, and says so on another system.

With `FOOTPLATE_RELEASE_SIGN_IDENTITY` set to the name of a "Developer ID
Application" identity of the keychain, the script signs the bundle with it
instead, with the hardened runtime and a secure timestamp, and checks the
signature (`codesign --verify --strict`). Unset, the signature is ad hoc as
above, which is what a builder's or a contributor's build gets. The bundle
carries one entitlement, `com.apple.security.device.audio-input`, for the
microphone alone, and both signatures hold it: the hardened runtime holds
back code made at run time, libraries of another maker's, and the camera,
the microphone and the like, and of those footplate uses only the
microphone, for a [voice session](window.md#settings). The Info.plist says why
(`NSMicrophoneUsageDescription`), which is what macOS shows when it asks,
once, the first time a session opens the microphone. The signature alone
leaves the app unnotarized, which the release script does next.

A release is everything the site carries, built by one script from a clean
tree whose version is the tag:

    scripts/release.sh v0.4.0 [out-dir]

It builds both macOS targets, bundles each as above, zips the bundle and
makes a disk image of it, then builds both Linux targets in the shot's
Debian container (arm64 natively, amd64 emulated, which takes a while the
first time) and packs each binary with `footplate.desktop`, its entry for the
menu of applications (`assets/linux`), `footplate.png`, its icon
(`assets/icon-512.png`), `footplate.policy`, its polkit action
(`assets/linux/dev.yardr.footplate.policy` under a name without yardr, which
the release's check of members refuses; a package installs it under the
original name), README.md, LICENSE and NOTICE, and takes the
Windows zip from GitHub (below), with one `checksums.txt` over the seven
archives (six without the Windows zip: `FOOTPLATE_RELEASE_WINDOWS=off`,
below). The archives go to out-dir, else to `dist/`. The disk image is a
compressed read-only HFS+ volume named Footplate, made with `hdiutil create`.
It holds the bundle beside a link to `/Applications`, so installing is a
drag. The zip stays as it was. The Linux binaries link Debian 13's glibc and
loaders, so they run on distributions as new as that. The release profile
strips the symbol tables (`strip = "symbols"` in `Cargo.toml`): they were a
third of the binary and nothing reads them at run time, so a panic's
backtrace shows addresses where it showed names.

Each archive is listed as it will ship, the zips and the tarballs with
`tar -tf` and the disk image mounted read-only with `hdiutil attach`. The
release stops if a member's path has yardr in it, in any case, since
footplate uses the yardr on the machine
([yardr, a dependency](yards.md#yardr-a-dependency)) and carries none. An image that will not
mount cannot be listed, and stops the release too. So does an archive over
25 MiB, which the site's host refuses as a file: the release measures each,
names every one over 26214400 bytes with its size, and says the size of the
rest. A file of exactly 25 MiB goes. Nothing reaches out-dir
until all seven pass (six with the switch off). yardr.dev's `scripts/sync-release` checks the members of
a Linux archive and of the Windows zip against lists of its own, so a member
added here is added there before the release is cut.

A builder on a Linux bead starts a run of the build and the tests on its
branch with `gh workflow run linux.yml --ref yard/<bead>`, then follows it with
`gh run watch`. Push the branch first (the depot's rules allow `yard/<bead>` for
this run, nothing else), and run it again on the last commit after any later
commit, a reviewer's too. The job runs in a `debian:13` container on an
`ubuntu-latest` runner: it installs the packages that
`scripts/linux-container.sh` installs for the release, and the Rust toolchain
pinned by `rust-toolchain.toml`, then runs `cargo build --locked` and
`cargo test --locked`. Like the Windows run below, it runs on no push and builds
gpui's whole tree each time. It leaves no artifact.

The Windows zip is not built on the Mac. A release build of gpui compiles its
shaders with `fxc.exe` of the Windows SDK, which a Mac does not have. The
`release` job of `.github/workflows/windows.yml` builds the zip on a
`windows-latest` runner instead, when a release asks, or by hand: the workflow
runs on no push. A builder on a Windows bead starts a run on its branch with
`gh workflow run windows.yml --ref yard/<bead>`. Push the branch first (the
depot's rules allow `yard/<bead>` for this run, nothing else), and run it again
on the last commit after any later commit, a reviewer's too. It runs
`cargo build --release`, zips `footplate.exe`, README.md, LICENSE and NOTICE as
`footplate_<version>_windows_amd64.zip`, unpacks that zip and checks that its
`footplate.exe --version` says Cargo.toml's version, read through a pipe, then
runs it once more with nothing capturing it, so that the log has the line, and
keeps the zip as an artifact of a successful run for 30 days. Each successful
run leaves one, and they count against the account's storage.

`scripts/release.sh` takes the zip of the run for the commit it releases
(`HEAD`) with `gh`, which must be logged in, starting the run itself when the
commit has none, on its branch (or on `main` from a detached checkout). Before
it builds anything it stops if the run ended in anything but success, a
cancelled run included: run its failed
jobs again with `gh run rerun --failed`, or fix Windows and release again,
which starts a fresh run. After the builds it waits for a run that is still
going, 75 minutes at most, since GitHub stops a run at 60. The zip must hold
`footplate.exe`, README.md, LICENSE and NOTICE at its root and nothing else,
and its `footplate.exe` must be a Windows program for x86-64. As in
`scripts/release-stage`, `YARDR_RELEASE_REPO` names the repository the run is
in (default `yardr-dev/footplate`). The zip is not signed, so Windows asks once
before it opens ([Installing](../README.md#windows-pc)).

With `FOOTPLATE_RELEASE_WINDOWS=off` in the environment the release ships
without the Windows zip: no run is started or asked for, nothing is
fetched, and the zip is left out of the archives and of `checksums.txt`.
Unset or any other value, the release is as above. The release group reads
its environment from its `env_file` (below), which is where the operator
sets it.

The macOS apps are signed ad hoc and not notarized, and the disk images not
signed, unless the release is asked for more, and says so. With both
`FOOTPLATE_RELEASE_SIGN_IDENTITY` (the identity's name, as `security
find-identity -v -p codesigning` lists it) and
`FOOTPLATE_RELEASE_NOTARY_PROFILE` (a `notarytool` keychain profile) set,
each app is signed with that identity as above, sent to Apple's notary
service in a zip (`xcrun notarytool submit --wait`: minutes, as a rule) and,
once Apple has accepted it, stapled with the ticket. The zip that ships is
made from the stapled app, so the app opens on any Mac with no "unidentified
developer" block (a downloaded app still asks once whether to open it, and
says that Apple checked it). The release makes the disk image from that
stapled app, signs it with the same identity, sends it to the notary service
in its turn and staples it, so the image holds a ticket of its own.
`checksums.txt` covers the zip and the image as they ship:

    FOOTPLATE_RELEASE_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID1234)" \
    FOOTPLATE_RELEASE_NOTARY_PROFILE=yardr-notary \
      scripts/release.sh v0.4.0

A submission Apple does not accept, of an app or of an image, fails the
release, which prints the notary service's log of it. One variable without
the other is an error before anything is built, and so are both on a system
that is not macOS (a release is built on macOS in any case). The two are
named after yardr's own (`YARDR_RELEASE_SIGN_IDENTITY`,
`YARDR_RELEASE_NOTARY_PROFILE`) and take the same values, so one setup
serves both repositories: the certificate and its key in the login
keychain, an App Store Connect API key, and `xcrun notarytool
store-credentials`, once per Mac, are in yardr's `docs/install.md` under
"Signed darwin binaries", and are not repeated here. The identity's key is
read from the login keychain: the Mac must be logged in with that keychain
unlocked, and the key must let `codesign` use it without asking.

With the yard a release bead cuts the release instead: `build` makes the
archives and the GitHub release, `sign` asks mckean to sign the checksums,
`verify` checks the signature, and `publish` files the yardr.dev sync bead
(the release flow, `.yardr/flows/type/release.flow`; the script its stages
run is `scripts/release-stage`).

    yardr bead create "footplate v0.5.0" -t release -d footplate -b - < notes.md
    yardr bead advance <id> --to build

The title's last word is the version, which must equal `Cargo.toml`'s; the
body is the release notes as they will stand on the GitHub release. The
yardmaster shapes the bead in `backlog`, then advances it to `build`, and
from there:

- `build` refuses a bad title, a version that is not `Cargo.toml`'s, an
  existing release or tag, a dirty tree, or a checkout that is not the
  remote's `main`; builds the seven archives and `checksums.txt` with that
  commit's `scripts/release.sh`, in a worktree of its own (six archives
  without the Windows zip when `FOOTPLATE_RELEASE_WINDOWS=off` is in the
  group's environment); tags the base commit, pushes the tag, and makes the
  GitHub release; notes on the bead whether the macOS apps and disk images
  came out signed and notarized or ad hoc and unsigned, and the five signing
  commands.
- `sign` asks mckean whether `checksums.txt.minisig` is uploaded. Run the
  five commands from the build's note, in a directory of their own, then
  Done. Each names the version, so a stale file or a wrong release shows
  itself.
- `verify` downloads the release, checks the signature against the release
  key and the archives against the checksums, then checks each macOS
  archive: each zip is unpacked and its app must be notarized (`xcrun
  stapler validate`, and `spctl -a -vv -t exec` naming `Notarized
  Developer ID`), and each disk image must be stapled and notarized
  itself, mount read-only holding the app and the `Applications` link,
  and hold a notarized app. A bad signature asks `sign` again; an app or
  image that is not notarized, as an ad hoc release's is not, waits in
  `decide` for the release to be remade. Off a Mac the macOS check is
  skipped, and the note says so.
- `publish` files the yardr.dev sync bead
  (`scripts/sync-release footplate <version>`) and advances it to `new`;
  the release bead is `published`.

Anything failed or questioned waits in `decide` for a person.

The build takes the better part of an hour, and a landing meanwhile
fast-forwards the depot's checkout, so it does not run there: it runs in a
git worktree at `target/release-src` of the depot, detached at the commit
being released, and every archive is built from the commit that is tagged.
The first release makes the worktree and the later ones move it, so that
each finds the build trees of the last: cargo's, under it, and the Linux
volume's, which `scripts/release.sh` names by the worktree's path.
`cargo clean` in the depot takes the worktree with it, and the next release
makes it again; a build that cannot make or move it fails with git's words,
and nothing is tagged.

Once, the yardmaster adds one exec group and four routes; from then on a
release bead cuts the release:

    yardr group add footplate-release --runner exec --limit 1 \
      --set cmd='scripts/release-stage $YARDR_STAGE' \
      --set log="$HOME/.yardr/logs/release-footplate.log"
    yardr route add --stage build --group footplate-release --depot footplate
    yardr route add --stage verify --group footplate-release --depot footplate
    yardr route add --stage publish --group footplate-release --depot footplate
    yardr route add --stage sign --group decisions --depot footplate

The group runs the depot's own script, one release at a time; the stage in
`cmd` says which of `build`, `verify` or `publish` it is. The build refuses
a checkout that is not clean at the remote's `main`, so the script it runs
is `main`'s. `sign` goes to the manual group mckean is in, whose Done says
the signature is uploaded; `backlog` and `decide` ride the depot's existing
routes. The group runs on a Mac, where `scripts/release.sh` builds, and
where `jq`, `git`, `gh` (logged in) and `minisign` are.
`scripts/release-stage` is vendored from yardr's `contrib/release/stage`
(yardr@a3870526) with footplate's release as its default: one checkout
holds the whole release, and no release depends on what a sibling yardr
clone has checked out. A fix upstream is mirrored here, and a fix here
belongs upstream too.

The group runs `scripts/release.sh` as the operator, so for the macOS apps
and disk images to come out signed and notarized it needs the two variables
above in its environment, and the Mac logged in as that operator. An exec group takes
them from an `env_file`, a `0600` file of `KEY=VALUE` lines the store never
holds (yardr's `docs/groups.md`, "Outbound credentials"):

    yardr group set footplate-release env_file=~/.yardr/groups/footplate-release.env

Without them the release is made, with the apps signed ad hoc and the images
unsigned. The build's note says which it was, so it shows before the
checksums are signed.

### Cutting a view with the yard

One `view` bead builds one version of a Lines view for Apple silicon
(`macos-aarch64`) and Linux (`linux-x86_64`). The two local `.fpview`
packages share one catalog and one release signature. Nothing is published.

After the flow lands, the yardmaster brings these commands to mckean for
approval on the build Mac. Set up the group and routes **before moving
the first view to build**. Otherwise the yard's default build and verify
routes pick the Footplate release group.

    yardr group add footplate-views --runner exec --limit 1 \
      --set cmd='scripts/view-stage $YARDR_STAGE' \
      --set env_file="$HOME/.yardr/groups/footplate-release.env" \
      --set log="$HOME/.yardr/logs/views-footplate.log"
    yardr route add --depot footplate --type view --stage build --group footplate-views
    yardr route add --depot footplate --type view --stage verify --group footplate-views
    yardr route add --depot footplate --type view --stage sign --group decisions
    yardr flow show footplate

Check that `type/view` shows `footplate-views` at build and verify and
`decisions` at sign and decide. The group shares the release's private
environment file and unlocked login keychain. Both signing settings are
required. The Mac needs the release's signing and notary tools, Rust with
the `aarch64-apple-darwin` target, git, jq, Python 3, minisign and Docker
with amd64 emulation. Check that the group can run
`docker run --rm --platform linux/amd64 debian:13 uname -m` and gets
`x86_64`. Docker creates and reuses the named volumes
`footplate-views-linux-cargo` and `footplate-views-linux-target` for the
toolchain, dependencies and build output. Reserve both for this flow.

For Signalbox 0.1.0, set `signalbox` to the absolute path of the local
checkout. Review the commit and its build scripts first, including
`scripts/linux-container.sh`. Advancing the bead authorizes running that
code on the build Mac and signing the Mac renderer unattended.

    commit=$(git -C "$signalbox" rev-parse HEAD)
    yardr bead create "signalbox v0.1.0" -t view -d footplate \
      -b "source: $signalbox $commit"
    yardr bead advance <id> --to build

Title the bead `<view> v<major>.<minor>.<patch>` using the id and version
in `crates/yard_view/view.json`. The first line of the body must read
`source: <git directory> <commit hash>`. The build uses a temporary
detached worktree of that commit. It builds the `yard_view` package's
`<view>-view` binary under `yardr compute` twice, first on the Mac, then
in the view's Debian 13 container for `x86_64-unknown-linux-gnu`. Both
release builds strip symbols and optimize for size. The Linux ZIP holds
`view.json`, `render` and `assets/`. On the Mac, `scripts/sign-view-mac.sh`
signs, notarizes and staples `Render.app`. Then
`scripts/proof-view-mac.py pack --unsigned --linux <folder>` writes both
ZIPs and `catalog.json`, Mac first, under
`~/.yardr/artifacts/views/<view>-<version>/`.

At **sign**, mckean checks the view, version, sizes and ZIP hashes in the
build note. Copy the build's `catalog.json` to a new directory on the
laptop that holds `~/.minisign/yardr-release.key`. In that directory,
check that `shasum -a 256 catalog.json` matches the catalog hash in the
note. If it matches, run the note's minisign commands to sign once and
verify with the release public key. Both name the signature with
`-x catalog.json.minisig`. Put that file at the full path in the note on
the build Mac, beside the catalog, then choose Done.

**Verify** checks the signature once and matches each ZIP's size,
SHA-256 and manifest to its entry. It checks the Linux paths and ELF64
x86-64 header. The unpacked Mac app must pass `xcrun stapler validate`
and `spctl -a -t exec -vv` with `source=Notarized Developer ID`. Only
then do both packages join the ZIPs. The bead ends in **packed** with
both paths, sizes, SHA-256 hashes and the results of the checks.

Each **whole package** must fit in 25 MiB (26214400 bytes). Leave room
above the ZIP for the 20-byte header, catalog and signature. If either
ZIP is too large, stop at **decide** and review what took the space
before rebuilding. Signing again cannot shrink the ZIP.

A missing or bad signature returns to sign. Other failures wait in decide
with a note, including Apple's log on a refusal. Retry verify to repeat
the checks. Before rebuilding the same version, move its existing output
directory aside. A changed source needs a fresh build.

### Taking pictures of the window

A builder with a bead to prove takes a picture of the window with
`scripts/shot-linux.sh`, from the worktree, after the last commit:

    shot=$(mktemp -d)/footplate-shot.png
    scripts/shot-linux.sh "$shot"

That one needs docker. On a Linux machine where it may not be used,
`scripts/shot-png.sh` (below) draws the same states with no container and no
display, and it is the one to take for a change to what the window shows. The
container is for what only a running window has: the compositor's side of it,
closing it with a tray (`SHOT_TRAY`), a kept page drawn by WPE WebKit
(`SHOT_IMAGE`), and the X11 icon.

sway is Wayland, which has no window icon of its own. Under X11 the window
carries `_NET_WM_ICON`, and `scripts/shot-x11.sh [output.png]` shows it: the
same container with Xvfb and icewm, footplate's first screen, the whole
screen shot with icewm's taskbar at its foot, and what xprop reads of the
window's icon printed beside footplate's log.

The picture goes into a directory of its own, made for this shot: every
builder on this Mac shares /tmp, and under one fixed name there a builder
would attach, or remove, another builder's picture.

It draws footplate in a Debian container on this Mac: headless sway,
Mesa's software Vulkan driver, grim, against a throwaway home. Each shot
provisions a fresh container capped at 4 CPUs (`--cpus 4` and
`CARGO_BUILD_JOBS=4`, overridden with `SHOT_CPUS`) so other builds can run
beside it, and removes it afterwards, so a shot leaves nothing behind but
the picture; cargo's home lives in a volume every shot shares, and each
checkout keeps its own build tree in another, so a checkout's first shot
builds for minutes and its later ones only rebuild what changed. One shared
build tree would shoot another checkout's binary: cargo takes a package as
fresh from its sources' mtimes.

The container is Debian 13, the release's. `SHOT_IMAGE` names another
Debian image, as `SHOT_IMAGE=debian:sid scripts/shot-linux.sh <state>
"$shot"`: Debian 13's WPE WebKit (2.48) has no WPEPlatform, so a shot or a
run that draws a kept page needs sid's (2.54). Such an image also gets
`bubblewrap`, which WebKit puts its web process in, is started with the
docker profile bubblewrap needs to make its namespaces (`--security-opt
seccomp=unconfined --security-opt systempaths=unconfined --security-opt
apparmor=unconfined`) and with `/dev/net/tun` for the Linux page cage proof,
and keeps its build in a volume of its own (`footplate-shot-target-<image>`),
so a sid build never lands in Debian 13's tree. `scripts/linux-container.sh`
takes the image and those options as `image` and `docker_opts`;
`scripts/release.sh` sets neither and builds on Debian 13.

A look the Linux container cannot draw — on macOS the content reaches
into the title bar and the traffic lights stand over the rail — is shot
on the Mac itself instead, with `scripts/shot-mac.sh`, from the
worktree, after the last commit and a `cargo build` (a gate that passed has
removed footplate's):

    scripts/shot-mac.sh <state> <light|dark> "$shot"

It opens the real window on this Mac, at 960 by 640 or at
`SHOT_SIZE=<width>x<height>` (the window's floor is 624 by 418), against a
fake yard serving the
state, isolated from the session it is run from (its own home and temp,
the canned yardr), takes the picture with `screencapture` and quits it;
the states are the same ones below. `hold` in place of the file leaves
the window up to try by hand (quit it with cmd+q). The script wakes the
display if it sleeps and holds it awake while it runs (`caffeinate -d
-u`): on a Mac that asks for no password, a sleeping display is what
reads as a locked screen, and waking it unlocks. It brings the window to
the front before the picture, so that it is the key window and its
traffic lights are coloured (a window started from a shell is not):
shoot one at a time, since a second shot takes the key window from the
first. Two pitfalls: a session still locked once the display is awake
(one that asks for a password) reads every window as occluded and lets
nothing come forward, so the script stops and says so; and a builder
session cannot post input (no Accessibility permission), so no click or
drag tries — hold mode is for a hand at the Mac.

Where the Mac's screen cannot be shot at all (a session with no Screen
Recording permission, a Mac in use), on Linux without docker, or where many
states are wanted at once,
`scripts/shot-png.sh` draws a state off screen instead, from the worktree:

    scripts/shot-png.sh <state> <light|dark> "$shot/<state>.png"

It makes the same isolated run, and starts one ignored test of the test
binary in it (`shot::picture::a_shot_state_is_drawn_to_a_png`, which it
builds with `cargo test --no-run` unless `SHOT_BIN` names it): the real
window, drawn by gpui's headless renderer (Metal on a Mac, Vulkan on Linux)
with the system's own text system and read back to a PNG at twice its size, as
a Retina display has it. Nothing is put on the screen and no pointer is moved,
so several run side by side, and a whole set takes minutes. `SHOT_SIZE` is
taken as above, and a fourth word is how many milliseconds the window stands
before the picture (2500), which is then taken once two frames in a row are
the same. A picture that is not there two minutes later is an error, and a run
leaves no process and no folder behind, also when it is interrupted. On a Mac
the picture has the title bar's band as a Mac's window has it and the three
traffic lights painted in where the system stands them; what the system draws
itself is not in it (the real lights, a web view's page, a native menu), and a
state that poses the pointer has no pointer.

On Linux the script draws in software with Mesa's Vulkan driver, lavapipe
(Debian's `mesa-vulkan-drivers`, beside `libvulkan1` and a font), or with the
one whose file `VK_ICD_FILENAMES` names, and says so where there is none. It
installs nothing and asks for no root. The window is a Linux one, with no
band and no traffic lights, so `FOOTPLATE_SHOT_OTHER` changes nothing there,
and its text is as wide as Linux draws it: what a Mac's text needs is still
proved on a Mac.

A state opens the window against a fake yard serving it, instead of the
first screen, or with no yard where the state says none:

    scripts/shot-linux.sh <state> "$shot"

Several states are shot in one run, into a directory, each picture
`<dir>/<state>.png`, with every path printed at the end; the run provisions
one container, builds once and starts one sway for them all, where a run
for each state would pay for each of those again:

    scripts/shot-linux.sh plain lines settings "$(mktemp -d)"

The window is drawn in the desktop's look, which in the container is
light; `SHOT_LOOK=dark` or `SHOT_LOOK=light` in the environment draws it
in that look instead. `scripts/shot-mac.sh` takes the look as its second
argument, as above, so the two scripts differ.
`SHOT_SIZE=<width>x<height>` sets the size, which is 1280 by 800 without
it (the window's floor is 624 by 418). `SHOT_TEXT=<11 to 20>` sets the
text size, which is 14 without it; the states that write their own
settings (`OWN_SETTINGS` in `src/shot.rs`), which carry no text size,
refuse it. For dark at 1200 by 800:

    SHOT_LOOK=dark SHOT_SIZE=1200x800 scripts/shot-linux.sh <state> "$shot"

Six more variables change how a state is drawn. All three scripts take
`FOOTPLATE_SHOT_TEXT=<11 to 20>` (the text at that size, whatever settings the
state writes), `FOOTPLATE_SHOT_OTHER=1` (the window as a system that is no Mac
has it, so with the button of its own menu over the rail and no traffic
lights) and `FOOTPLATE_SHOT_HINTS=1` (the key hints drawn, which no state but
`key-hints` has without it). `scripts/shot-png.sh` alone takes
`FOOTPLATE_SHOT_HOVER=<debug selector>`, which puts the window's pointer over
the middle of that element and lets it rest until a tooltip shows, and beside
it `FOOTPLATE_SHOT_PRESS=1`, which holds the button down there; a selector the
state does not draw is an error that names it, and no picture. One that is
drawn but covered (under a sheet, or scrolled out of its pane) is not told
from one in view: the pointer is then over what covers it. It takes
`FOOTPLATE_SHOT_STEP=<step>` as well, which poses the `setup` state at another
step of the first run: `advanced` (the same step with Advanced open), `login`,
`code` (the login asking for the page's code), `folder`, `work`, `refused`
(yardr's refusal, at length), `yards` (with another yard listed, so that the
yard's button is there), or `left` (the setup left at its login, over the
stopped yard it made, with Continue Setup). On `settings-yards-rename` the
step `remove` asks the question before the yard is taken off the list. For the
rail's Crew under the pointer:

    FOOTPLATE_SHOT_HOVER='rail chat' \
        scripts/shot-png.sh decide-ask dark "$shot/decide-ask.png"

`SHOT_TRAY=with` or `without` shoots closing the window under sway, for one
state: with, waybar runs in footplate's session bus as the tray's watcher and
host; without, nothing does. The window is shot as ever, closed with `swaymsg
kill` and shot again as `<out>-closed.png`, and the script says whether
footplate still runs; with the tray, the item's `Activate` is then sent over
D-Bus (`dbus-send`), as a click on it does, and the window that comes back
from the scratchpad is shot as `<out>-shown.png`:

    SHOT_TRAY=with scripts/shot-linux.sh yardmaster "$shot"

The states are `yardmaster` (the conversation with the yardmaster, with a few
mails), `demo` (the yard to try the window by hand with: Build's flow and
groups, Decide's cards and parked beads, the pages, a conversation and the
providers' usage, all in one, with six smaller yards beside it for the
switcher's search and orders), `pieces` (every shared piece of
`src/window/ui.rs` in each of its states, beside that list), `crew` (chat with
the sidebar's groups full: crew working and stopped, a linked yard's people,
this yard's people, and unread notices), `rail-usage` (that chat with the usage
panel open from the three rings at the rail's foot), `rail-usage-kept` (that
panel once Anthropic's read failed: the yard's login with the numbers of three
hours ago, kept, beside the reviewers' own login and OpenAI read just now),
`crew-empty` (the yardmaster's conversation before a word is said in it),
`crew-none` (a yard with nobody to write to), `crew-run` (that conversation
with what the yardmaster runs on at the right of its line, `claude-opus-5-6`
and `high`), `crew-run-menu` (the menu it opens), `crew-run-harness` (that menu
with its list of harnesses open), `crew-run-switch` (the popover after Codex is
picked, with what will run and what was), `crew-run-unknown` (the same where
the yard knows neither the subscription nor the account), `crew-run-waits` (a
switch that waits until the yardmaster is idle), `thread` (a long wrapped
thread from alternating senders, the newest mail holding the whole-text
Markdown sample, above one with an image), `column` (a long conversation over
three days, grouped by sender, with short links, a correction and a code block
of one line), `column-hover` (that conversation with the pointer on the code
block's letter: Copy, the thumbs and its time beside it), `column-copy` (that
with the pointer on the block itself: its copy control shows at the block's top
right), `column-top` (that conversation scrolled to stand a letter at the top
of the list, with the pointer on it: its actions beside it), `older-unread`
(the yardmaster's conversation of 120 mails, ninety of them unread and forty of
those older than its newest fifty, opened: the window reads back to the oldest
unread mail, so the yardmaster's row shows no count while the assembly's, not
open, shows its three), `plain` (an open decision card of a plain ask),
`plain-select` (that card with a selection posed over its context), `lines`
(that card with one of jo's beads changed, so Lines carries its dot), `page`
(an open card whose note carries a page, an image and a file), `page-unset`
(that card on a yard with no web view set: a page, an MP4 and a PDF, each with
Save, and the MP4 with Play), `page-unset-many` (that card with several pages:
the sentence once under them), `mail` (a mail with a page and an image),
`image` (that mail's image open full size over the window, with its Save beside
the ×), `image-menu` (that mail's picture with the menu a right-click on it
opens), `run` (an open card of a run ask: the forged one of the run card's
test, whose question forges the yard's lines, and which carries two files),
`run-texts` (that card with its tap open, each file under its name), `frame` (a
short-command run ask with its bead's thread and image under it), `decide`
(that card with the bead's flow served), `decide-blocked` (that window with the
yardmaster at a prompt in its pane: the list's top names it, with Screen at its
right), `decide-triage` (36 parked triage issues, no asks, the first issue
open), `decide-menu` (that pane with footplate-s5b9's ⋯ menu open),
`decide-ask` (33 parked issues and three asks, the core question open),
`key-hints` (that card with the window's key hints on: the bar of keys at the
pane's foot), `other-menu` (that card in the window of a system with no menu
bar, its own menu open on Card), `decide-unfolded` (that queue with its parked
beads unfolded), `decide-none` (no asks or parked beads), `decide-clear` (the
parked issues of `decide-triage`, no asks and two answered today, no card open:
"Nothing waits for you."), `decide-next` (no card open here, two questions in
the next yard of the list and one in another: the button that leads there),
`decide-run` (the security review's run open, its real one-line command, and a
line the clerk signed onto it under the clerk's name), `decide-run-refused`
(that card with the yard's refusal of its approval), `behind` (that card in a
window behind another one: Approve and the selection grey, what waits in its
colour), `decide-many` (the last of the three asks open, above the parked
queue), `toast-done` and `toast-fault` (the core question with the previous
approval's command and result above its answer buttons), `toast-answered` (the
core question with the answer to another one just given, and Change… in the
toast), `toast-undo` (the core question with the words typed on it cleared by
Esc, and Undo in the toast), `toast-moved` (the triage queue once a bead of it
was moved: the move and the bead in the toast, with Show), `toast-kept` (a
question no longer put aside, its card read-only with the words typed on it
under "Not sent", and the toast that says they are kept, with Show),
`decide-ask-long` (the core question with its context told four times, its foot
below the fold: the pinned answer row and the next card's line),
`decide-several` (an ask that takes several open, four findings and "You
decide", the first and the third recommended and ticked),
`decide-several-decided` (that ask answered with two picks, each named),
`decide-aside` (a question put aside until tomorrow, opened from Put Aside: its
options, the recommendation chosen, "Put aside until" under the question,
Answer and Decline…), `decide-aside-decline` (a run put aside, opened there
with Decline… pressed, its words field asked for), `decide-aside-gone` (the Put
Aside row is still in the history, but the bead read no longer has its ask; the
card stands read-only with "No longer put aside"), `decide-default` (a question
the yard will take the default of open, its line and its Default mark, with a
plain question beside it, another of several picks under "Will Take Their
Default" and one under "Taken by Default"), `decide-default-taken` (the one the
yard took open, its line and Change…), `decide-default-change` (that card with
Change… pressed, its pick open), `decide-general` (a weighty general card with
two thirds of its hour left, its Approve and how long it is still good for),
`decide-ran-out` (one whose hour is over, under "Ran Out", with Ask Again where
it approved), `decide-files` (an ask with a before and an after over three
options with a picture each, as tiles; `SHOT_SIZE=624x800` stacks them),
`decide-files-texts` (two drafts of a text side by side), `decide-words` (a
question whose recommended pick needs words: its button off, with `Needs words`
beside it), `teammates` (an open card of a teammate invite), `teammates-list`
(the Yard view on Teammates: every user with their role, a paired, an invited
and an unmapped one), `teammates-invite` (that page with the Invite form open,
eve typed, and the card's sentences the preview answered), `weighty` (a weighty
run ask's card), `weighty-mapping` (a weighty mapping ask's card),
`held-message` (a mapping card that holds a stranger's mail, which the operator
reads on the card, above its options, before a pick), `delivered-message` (that
card dealt with by "Let in, once", the mail its pick released read whole under
it, as `Read Message` shows it) and `hook-message` (Yard Notices with a hook
delivery's notice read whole, as `Read Whole` shows it; these two press their
control themselves, as the script drives no pointer), `weighty-trojan` (a
weighty run ask's card whose weight line carries a line file's Trojan name,
read as letters), `yard-agents-you` (the Yard view on Agents & You, of this
machine's yard), `yard-agents-you-member` (that entry for a member on this
machine), `yard-shell-cards`, `yard-shell-cards-confirm`, `yard-shell-cards-on`
and `yard-shell-cards-old` (that entry with its Shell cards switch off, its
confirm open, on, and saying its yard is from before the switch),
`yard-shell-cards-far`, `yard-shell-cards-far-confirm` and
`yard-shell-cards-far-on` (that switch off, its confirm and on, on a yard at an
address, the style above it read-only), `yard-switches` (that entry with its
three switches: Shell cards off, General cards and Upgrade notices on),
`yard-general-cards-confirm` (General cards off, its confirm open),
`yard-depots` (the Yard view on Depots, of this machine's yard),
`yard-depots-add`, `yard-depots-edit` and `yard-depots-remove` (that page with
Add Depot…, a depot's Edit… and the question before one is removed),
`yard-depots-far` (that page for a yard at an address, which changes none),
`yard-connection` (the Yard view on Connection, of this machine's yard),
`yard-connection-edge` (that entry for that far yard, whose operator is
another, so that the list holds Agents & You and Connection alone and the head
says the window is not its operator, and whose help says how a yard behind the
edge is entered), `yard-telemetry` (the Yard view on Telemetry, on with the
install id and the next payload), `yard-telemetry-off` (that entry off, with
the consent words under its switch), `yard-start-at-login` (the Yard view on
Start at Login, off, its yardr's services not installed) and
`yard-start-at-login-on` (that entry on, the shot's yardr saying both services
are installed), `yard-stop` (the question over the Yard view before a yard is
stopped: two agents in the middle of something, by name, two idle, Leave
Running and Stop Them), `yard-stop-let-go` (that view after a stop whose
question found nobody at Stop: the quiet line under it), `pages` (the Pages
list, newest first, and its newest page beside it: two versions, the current
one's page with Open in Browser, its image and its file, and a comment under
them, the view taken as acting as the window's user), `pages-unread` (the Pages
list the yard would not give: its words, and Try Again), `pages-crew` (the same
window after a click on Crew, sent inside gpui once the page has drawn),
`pages-held` (the same with the view taken as acting as another user, so that
Open in Browser is off with its line), `pages-edge` (the same yard reached
through the stand-in edge, its shown page with a host, where Open in Browser
goes); on a Mac whose WebKit is proved the current version of the three is
yd-hqz1's script test, drawn running in the pane's web view, `pages-preedit`
(that page with a text field as its current version, on Linux where WPE is
proved: the page holds the keys and an input method's text in progress,
`nǐhǎo`, stands in the field underlined, its last syllable as the part
selected), `pages-deck` (the `pages` page as a deck, with Present beside Open
in Browser, the engine posed on any system as a Mac's whose WebKit is not
proved), `pages-comment-on` (the `pages` page as a board of three frames, the
second chosen in Comment on, and the comments open on one made on that frame in
version 1, with the choice list open over the page), `pages-checking` and
`pages-check-failed` (the `pages` page with the engine posed, on any system, as
Linux's while footplate checks its WPE build, and where the check could not run
because `/dev/net/tun` is not open: the sentence under Open in Browser),
`stopped` (the screen of this machine's yard stopped, with Start and Add
Yard…), `far` (a yard at an address, away), `add-yard` (what Add Yard… opens
over a yard that answers: the dialog at At an Address, its fields empty),
`settings` (the settings on their sections: `settings` is General, and
`settings-appearance`, `settings-yards`, `settings-notifications` and
`settings-voice` the rest but Plugins, whose states stand further down, with
`settings-voice-list` the voice section on, with a voice chosen and the list of
voices open under its field, and `settings-voice-microphone` the same with a
microphone chosen among a stand-in's and its list open), `updates-current` (the
settings on Updates, with the version that runs the newest),
`updates-available` (that section with a newer version out, and the dot on the
gear and beside Updates), `rail-update-dot` (the yardmaster's conversation with
that dot on the gear and the pointer on it, so that its tooltip names the
version), `voice` (the yardmaster's conversation with a voice session standing
in it, against the fake yard and a stand-in for OpenAI's socket, with no
microphone or speaker opened: the composer's button on Stop with `listening`
beside it, the session's minutes and what they cost at the head's right, and
the caption of what the person has said under the head, two asks with a pause
between them, which it holds together until a request takes them),
`voice-ready` and `voice-draft` (that conversation with voice on and no session
standing: the composer's button on Voice, and on Send with a line typed in the
composer), `settings-yards-rename` (the yards with the far yard's rename form
open in its card), `reconnecting` (a running yard whose server is then stopped,
with a draft in the composer, its Send held), `draft-over-edge` (the
yardmaster's conversation with a screenshot of about 3 MB on its draft, posed
as a send leaves it that the edge would not carry whole, to a yard from before
the parts: the attachment pale in the warning's frame, the reason in plain
words under it, and the line holding what was typed; `SHOT_SIZE=624x800` shoots
it where the sentence wraps), `refusal` (the Add Yard dialog at At an Address
over the screen of a yard that is away, with a pairing's http address refused
under its fields), `undelivered` (the conversation with one of a linked yard
whose mail was refused over the hour), `answered` (the Add Yard dialog at On
This Machine, filled, over the yard that answered under it), `setup` (Create
Your Yard, a step of setting up a yard here, posed: a canned doctor of two
providers, the working styles, and the yardmaster's model behind Advanced),
`setup-terminal` (the step that asks whether the line that puts `~/.local/bin`
on the PATH goes in the shell's startup file, posed on zsh with yardr, herdr
and claude in that directory), `setup-login` (the login's step at a device
sign-in: a note, the page's button and the code to type there, with Copy),
`setup-other` (the step that asks which agent the person has, posed with a
claude on PATH that is not Claude Code, what it printed, and the claude fetched
to `~/.local/bin` standing behind it), `setup-agents` (that step with none of
the four agents installed and none chosen), `setup-agents-installed` (the same
with Claude and opencode installed), `setup-blocked` (the first run at its
folder step, beside the yard it started, whose yardmaster waits at a prompt in
its pane), `setup-linux` (that step on a Linux box with no password store:
Copilot that cannot be used, herdr with its one-click install, git by hand),
`setup-copy` (that step where yardr pins no file for herdr: its line of how to
install it by hand, with Copy beside its command, pressed), `setup-no-git` (the
step that asks for a folder, at a git repository on a Linux box without git),
`hosted` (the Add Yard dialog at Hosted, its five fields filled), `signedout`
(the away screen of a hosted yard that is signed out, with Sign In Again… and
Add Yard…), `away` (the away screen of a yard at an address that no longer lets
the device in, with Pair Again… and Add Yard…), `arrivals` (Lines on All
Depots, with its tracks, chips, a flow with two beads being worked and two
waiting for a slot, and the quiet depots folded), `departures` (the Arrivals
board, the beads by when each is expected, open from its row, with its banner),
`arrival` (one bead's page opened from Lines, its body holding the whole-text
Markdown sample, its notes under it), `flow` (yardr's depot page: each of its
flows a track, and the bead in none under Elsewhere), `line-stage-edit` (the
context drawer's Instructions tab over yardr's depot page, on a line's flow
before any edit: the yard's warning of an empty `## Ask` in red beside its
mark, Edit… and Restore Prior Text…, and the text), `line-stage-review` (that
drawer with the stage file editor at its review: the change line by line, the
weight, the stage's name to type back, and Save), `line-stage-drift-drawer`
(the context drawer's Instructions tab on a store flow's stage whose file was
edited since the depot's flows were copied into the yard, with the line that
says the file differs from the repository's), `old-lines` (the Lines pane
against a yard too old to serve it, saying so in plain words), `grants` (the
Yard view on Grants, with a read, an update and an `--as` grant, and a source's
named read call and update call), `pairing` (the Yard view on Pair a Phone,
with a pairing's QR, code and minutes left), `pairing-new` (that page with no
pairing open: whom the phone is for and what it is called), `phone` (**Use It
From Your Phone** as setup ends in it), `edge-connect` (that pane as the
connect waits for the approval, with the code, its minutes and both keys),
`pair-ask` (a pairing run ask's card, with the door its approval crosses),
`pair-qr` (that approval's QR screen, with its QR, code, minutes and End),
`pair-ended` (its ended state), `secret` (an open card of a secret ask, with
the yard's lines of what its value reaches, posed with a value typed and
hidden), `secret-shown` (that card where the yard marks the value no secret:
typed and shown), `secret-refused` (that card with the yard's refusal of its
answer), `secret-harness` (the card of a harness key's ask, with no reach: its
go-line is the harness's words, not a file's), `secret-harness-empty` (that
card with nothing typed: its field says what it takes, naming the harness the
key is of), `code-card` (an open card of a harness's device sign-in: the page
to sign in on in its context, the code the yard holds drawn large under its
question with Copy beside it, and its one option, Done), `code-card-address`
(that card with a link's address of 85 characters in the code's place, which
wraps beside its Copy), `switcher` (the switcher's list open over four yards,
one of them away), `switcher-shut` (that list, shut a second after it drew as a
click outside it shuts it: the scripts drive no pointer, so the state asks the
window for what the click asks), `switcher-many` (that list over sixteen yards,
with its field and what they stand by), `lines-all-yards` (All Yards over four
yards: two with beads of their own, this machine's, and one away),
`lines-all-yards-menu-working`, `lines-all-yards-menu-held`,
`lines-all-yards-menu-waiting`, `lines-all-yards-menu-blocked` (that list with
the menu of a bead that is worked, held, asks you or is blocked),
`lines-all-yards-ask` (Ask to Resume with a reason typed),
`lines-all-yards-withdraw` (the Withdraw form), `lines-all-yards-filter` (the
list with the held beads alone), `switcher-member` (that list over an own and a
member hosted yard, the member marked with its operator's handle),
`member-pair` (the settings' yards, with the Pair This Device dialog open for a
member yard, asking for the operator-opened QR from the yard's own screen),
`refs` (the conversation with the yardmaster, naming an ask and two bead ids:
the ask's chip with its preview under the mail), `refs-default` (that
conversation with the ask taking its default where no one answers: the
preview's head waits on no one and the default's line stands under it),
`inline-ask-run` (a run card under the mail that names it),
`inline-ask-weighty` (a weighty pick with its follow-on and gate),
`inline-ask-put` (a card at its asking time between two letters that do not
name it, then an answered card between two of jo's own), `inline-ask-plain`
(the yardmaster's conversation naming a plain open option ask drawn inline with
its recommendation and default line), `inline-ask-declining` (that card while a
decline of it, begun in Decide, waits there: Decline… in its answer's place),
`inline-ask-pictures` (an inline picture-tile ask under a letter),
`inline-ask-several` (an inline several-pick ask with checkboxes),
`inline-ask-answered` (three letters naming an answered, a taken-by-default and
a taken-back ask showing their states inline with no live pick),
`inline-ask-folded` (a six-option inline ask folded past four options, with the
way to all of them in Decide), `inline-ask-words` (the card of `decide-words`
under a letter), `decisions` (the decisions list with one open ask and the
156-item history open: day groups and a folded look-alike row, its first page
of fifty and a row for the rest), `decisions-filtered` (that history with
`docs` in its filter), `decisions-more` (that history with the list at its end,
under the page's last rows, where the more row is), `decisions-ran` (the
history of three approved commands, one being carried out, one that failed,
open on its card, and one that ran, over an ask that was taken back),
`waiting` (the Decide list
with three beads parked for jo's move under the open ask, one of them open on
its card with the moves the yard offers), `waiting-end` (that card at its end,
the move back picked and its note typed), `waiting-many` (one bead served ten
plain moves, open on its card at its end, folded behind the one control),
`waiting-many-open` (that card with the moves unfolded), `old-waiting` (the
Decide list on a yard whose yardr refuses the call by name, as one from before
the call was a stable one does: no section, and the words that the yard is too
old in its place, the open ask's card open), `lines-waiting` (the same bead's
page in Lines, with the same moves in a row under its notes and Add a Note),
`lines-waiting-end` (that page with the move back picked and its note typed),
`lines-help` (the same page on a yard from before the call, which says who
moves the stage in one line), `lines-first-stage` (the page of a bead at its
flow's first stage, not in `Waiting`, with the moves `BeadMoves` serves under
its notes), `lines-asked` (the page of a bead with an open ask put to the
viewer, a card over the body to answer there), `lines-panel` (All Depots over
that yard with a second flow beside its default, holding a worked bead and a
held one, its filters with "All" picked), `lines-panel-moving` and
`lines-panel-turn` (the same page with "Moving" or "Waiting for You" picked,
the flows without such a bead gone), `lines-departures` (that yard's board with
its banner, counting the same), `lines-siding` (that yard's default flow open
from its tree: its list grouped by stage, the siding's head saying its one
waiting bead against its fold, `1 · people · 1 of 4 to fold`), `lines-arrivals`
(All Depots over the rich yard: the depots in the list, the head's filters,
each moving flow a track of stations with its beads' chips, the quiet flows as
one line each), `lines-lamps` (the same yard with footplate open in the tree,
two beads worked in default and another person's turn in contributors.pr),
`lines-no-flow` (the All Depots of a yard with three depots and no flow, with
New Line… for its first), `lines-no-flow-form` (the form of that line in All
Depots, with its Depot picker), `lines-no-flow-depot` (the page of the drafts
depot in that yard, with New Line… for it), `lines-assign-rows` (the two beads
with no flow of the rich yard, each with its Assign…), `lines-assign` (the form
of the first, with yardr's line for it), `lines-assign-new` (the form of both,
with a new line to make), `lines-flow` (yardr's default flow open from that
tree: its list grouped by stage, the empty stages folded), `lines-folded` (that
list with the backlog's group folded to its head: its count and words stay, its
chevron turns right, and the stages after it stand where its rows were),
`lines-tree` (that tree with yardr open on contributors.pr, a flow with 17 in
its backlog and three with nothing in them, yardr.dev under it with one bead on
jo, No Flow and Quiet Depots; shot at `SHOT_SIZE=624x800`), `names-flow` (a
line whose stages and flow read by name, with a bead for each reason one stands
still; `SHOT_SIZE=624x800` shoots it in a narrow window), `names-stage` (its
Build stage's drawer beside it), `names-all-yards` (that yard in All Yards,
over two more), `names-routing` (its depot's page of Routing, with two stages
that read the same), `lines-board-wide` (that flow's Board, with more stages
than the pane holds), `lines-view-failed` (Stops, a Lines view that failed on a
system that can run it, with Try Again), `lines-view-refused` (Stops on yardr's
default flow with the Linux user namespace refusal), `settings-view-refused`
(the same refusal under Stops in Settings → Plugins). The last two use the
embedded Stops fixture and simulate the refusal before the worker can launch a
renderer. They work on Linux and macOS without bubblewrap or a catalog fetch.
In Settings → Plugins, `settings-catalog-missing` shows a 404 for
`catalog.json` and `settings-catalog-down` shows a refused connection. Both
simulate the failure without fetching the catalog.

`lines-board` (footplate's depot page with its pull-request flow as one track:
a bead waiting for you at its first stage, and two terminals), `lines-context`
(All Depots with a stage's context drawer open on footplate's default flow at
new), `lines-overview` (All Depots over six sample depots at work),
`lines-depot` (footplate's page among them with its settings open), `work`
(Work over the same sample, with a bead in the sidebar), `lines-bead` (yardr's
default flow with a bead open in the sidebar beside its list), `lines-away`
(that list with a bead another yard has in the sidebar: the yard, when it was
heard from, its way there and Open There), `lines-served` (All Depots with the
drawer's Group tab open on yardr's default flow at new, its serving picker open
with a group marked), `build-rest` (yardr's default flow open from that tree in
Build: its line of five stages as a track of discs and the way back from review
to new, with the yardmaster's conversation open in the list's column;
`SHOT_SIZE=624x418` shoots it without the column, which the floor has no room
for), `build-depots` (that pane with Build's depot picker list open under its
field), `build-twelve` (that pane with a line of twelve stages, which scrolls,
a way on from approved to decide, and the same other flows; `SHOT_SIZE=624x418`
shoots either at the window's floor), `build-agent` (that five-stage line with
review picked, which agents work: its panel beside the track, its stage file
folded at eight of its twelve lines and the reviewers' prompt under it),
`build-agent-edit` (that panel's stage file open in the editor, in its sheet
under the line's name, with a bullet put in and Review… to press;
`SHOT_SIZE=624x418` shoots either of the two at the floor, where the panel is a
page of its own), `build-agent-proposal` (that change proposed by the
yardmaster in the conversation beside Build, and open in the sheet at its
review), `build-rename` (that panel with the stage's name in its field),
`build-rename-line` (that panel with the line's own name in the field, over the
track), `build-far` (that panel on a yard at an address, with the group's model
and # Agents to change, and another name for approved asked for in the
yardmaster's line beside it, unsent), `build-rename-refused` (approved's new
name with the yard's refusal of it under the field), `build-line-failed` (that
panel once the line was read again and refused: what stood stays, under the
yard's words with Try Again) and `build-worker` (that panel with the list of
who can work the stage open), `build-worker-new` (that panel with New Group…
pressed: the new group's rows, filled in), `build-group` (that panel with
another model and one more agent picked for its group, not saved: what else the
group works stands over Save), `build-command` (the same line with merged
picked, which a script works: its command whole), `build-command-edit` (that
script's Edit… pressed, with the kit's `scripts/land` typed in the field in the
panel) and `build-command-saved` (that command saved: the panel and the track
show it, with Undo in the toast), `build-person` (approved picked, which a
person works: its members and its stage file with its `## Ask`), `build-hover`
(the five-stage line with the "+" after review held in the fill the pointer
gives it, since a shot has no pointer), `build-prompt-edit` (review picked, the
reviewers' prompt in its sheet with the kit's line typed in it, and over the
field whose it is and where it is used), `build-prompt-review` (that sheet with
Review… pressed: the change line by line, where the prompt is used with the one
depot that was not read, its weight, the group's name to type back, and Save),
`build-prompt-add` (review picked, whose group has no prompt: From File… and
Add Prompt… beside the words that say so, with From File… and Edit… over the
stage file), `build-file-review` (a first prompt for that group as a Markdown
file gave it, in the sheet at its review), `build-delete-confirm` (the question
under approved, with beads going from review to merged),
`build-delete-confirm-shared` (the same question naming the footplate depot
too), `build-delete-held` (three beads in review, with Close),
`build-deleted-toast` (approved gone and Undo in the toast), `build-add-box`
(the form between review and merged with an existing worker),
`build-add-new-group` (a new people group with jo selected),
`build-add-refused` (that form with the yard's refusal over its buttons),
`build-added-toast` (approve in place with Undo), `build-new-line` (the form of
a new line for the drafts depot, which has none, as a copy of yardr's default
flow), `build-new-line-made` (the drafts depot's new line of three stages, with
Undo in the toast), `build-line-menu` (the ⋯ of yardr's default flow open,
which reads Remove from This Depot since footplate has that flow too),
`build-repo-review` (the default flow as the depot's repository holds it,
review picked, its stage file read and edited, at the review: the commit the
save makes, its weight and one Save), `build-repo-saved` (that change saved:
the commit under the file, with Restore Prior Text…), `build-repo-refused`
(that save refused by the yard, with File a Bead Instead), `build-repo-flow`
(that flow's own file open in the sheet, under the head's Edit Flow File…),
`build-typed` (the design flow, a flow of a bead type, open in Build: the "+"
between connected stages), `crew-context` (the yardmaster's conversation with
the member's context drawer open on its Role tab), `crew-prime` (that drawer on
its Prime tab: the yard's Prime answer as four numbered items, the memories
three of seven titles, and one of two depots with its rules), `keys` (Keyboard
Shortcuts open over an open card), `quick` (Go to… open over the asks of
`decide-ask`, with nothing typed), `quick-typed` (the same with `ag` typed: the
rows that leaves), `about` (the About card open over the yardmaster's
conversation, naming footplate's version and the yardr's, with its path),
`about-missing` (that card with no yardr on the machine), `feedback` (the
Feedback form open over the yardmaster's conversation, with a message typed,
against a capture of this machine's that stands in for PostHog), `search` (the
search box open over the yardmaster's conversation, with "notes" typed and
beads, a depot, a line and a crew member found), `search-done` (that box with a
done bead's row picked), `search-none` (that box with nothing found and the row
that looks inside beads), `search-old` (that box over a yard from before the
call), `agents` (the yardmaster's conversation with the rail's foot as an
operator's window has it: Yard over the rings and Settings, with its dot, since
the yard says Claude Code's sign-in was lost and Codex's 5h window used up;
`SHOT_SIZE=624x418` shoots it at the window's floor), `agents-pane` (that
window with the Yard view open in place of the list and the conversation, the
open yard's state and Stop… over its list, on its Providers entry, before the
yard's status is read: a row for each provider that a group or crew member
burns, named by its maker, with its harnesses and its uses, and the kinds not
in use under "Not in Use"), `agents-providers` (the Providers entry as this
yard runs its providers, with the yard's groups and routes read as well, so
that the list counts them: five providers in use, the sign-in and the window
that need you each a line in red under its provider and counted in the head),
`agents-groups` (the same view on its Agent Groups entry, a table of eleven
agent groups: each row with its harness, model and prompt, its ⋯ and its
switch, four paused with quiet words and the switch off, and the head's `11
groups, 4 paused`; `SHOT_SIZE=624x800` shoots it with each row in lines),
`agents-groups-menu` (that page with reviewers' ⋯ menu open over the row under
it), `agents-groups-new` (New Group… over that page, with a name typed and the
rest filled in), `agents-groups-failed` (that page with kimi-builders' resume
refused: the red triangle, Still paused under its name, and the popover at its
switch, `kimi-builders went back to paused`, the yard's `Kimi is not signed in
on this machine.` and the step that signs it in), `agents-groups-saved` (that
page once builders' limit was saved: the toast with Undo, and the foot that
says the change can be taken back), `agents-groups-edit` (that page with
builders' Edit panel open under its row, its model changed from
`claude-sonnet-5-5` to `claude-opus-5-5`, the foot showing the change as before
→ after with the weight line, Cancel and Save), `agents-groups-edit-model`
(that panel with its Model's list open, floating over the panel's lower lines
and foot, which stand where they stood), `agents-prompt` (that page with
builders' prompt open in its editor over the pane, Discuss at its head, and the
yardmaster's conversation where the list was), `agents-routing` (the same view
on its Routing entry: the stages of the yard-wide routes under the entry in the
list column, each with its count, then the depots, and the page of `new`, each
route a numbered row with its links left to right, from a yard that says
nothing of now, so no mark, no state line and no answer in the head),
`agents-routing-lines` (that entry on a yard whose 70 routes are all its eight
depots' own, the page of `footplate` with its two lines, two stages of them
with no route), `agents-routing-both` (that yard with four yard-wide routes as
well, three of them to people), `agents-routing-stage` (that page with the
routes of stage new opened under it, the depot's own in front of a yard-wide
one; `SHOT_SIZE=640x760` shoots it with each stage in lines),
`agents-routing-failed` (the page of `footplate` where its line could not be
read: the yard's words, Try Again and the routes with no verdict),
`agents-routing-none` (a yard with no route at all), `agents-routing-new`
(stage new's ten routes with what the yard says each link would do now, the
label routes held on the machine's load at 82%, the difficulty routes on
Claude's Weekly window, the head's `10 routes, the operator's plain tasks
wait`, and the third row's ⋯ menu open; a mark on each stage of the column),
`agents-routing-add` (that page with the New Route panel open under its button,
nothing chosen yet), `agents-routing-edit` (that page with the seventh row's
Edit Links… panel open under its ⋯, its three links as read with their
conditions, what follows where none takes the bead, Add Link, Cancel and Save),
`agents-routing-edit-pick` (that panel with its first group picker's list open;
`SHOT_SIZE=960x480` shoots it flipping inside a short window),
`agents-routing-delete` (that page with the seventh row's Delete Route… popover
at its ⋯), `agents-windows` (the Providers entry with the yard's status,
nothing needing the person: each provider's plan and usage windows in its row
on one line, with their target ticks, Moonshot's failed answer, and no source
reading Muse Code), `agents-needs` (that entry with Claude Code's sign-in lost
in crew shaper's session and Codex's 5h window used up, each a line in red
under its provider with its step, and counted in the head's `2 need you`; at
`SHOT_SIZE=624x800` each row stands in lines), `agents-models-unknown` and
`agents-models-earlier` (Claude Code signed in and under pace, its model list
timed out. The first shows the warning under Anthropic and the name's tooltip.
The second shows the Harness tooltip with the earlier list and why the yard
kept it), `agents-ledger` (that entry as this yard stood on 2 Dec 2026:
Anthropic read under the machine's login and a group's own, each named in words
before its windows, OpenAI under one, Moonshot's answer telling of no limit,
and Google's Antigravity, which no source reads, its fourteen models listed
under the pointer on its harness), `agents-usage` and `agents-usage-kept` (that
entry over the yard of `rail-usage`, and of `rail-usage-kept`: Anthropic's two
logins, each with its own numbers and, where they are kept, their age and why),
`agents-fresh` (the view for a yard that runs nothing: on Providers, Claude
Code installed and not signed in, with Sign In…, and Codex not installed, with
Install…, under "Not in Use"; the kinds the yard cannot bring in on the line
under the rows; the yard has no group and no route), `agents-unstaged`
(Anthropic in use, and Codex under "Not in Use": `Signed in, no stage uses it
yet`, in quiet words, and Kimi signed in with its one group paused, which says
nothing of it), `agents-menu` (Anthropic in use, and OpenAI's Codex signed in
with both its groups paused, its row's menu open over the page with Remove
Codex's Sign-In…; `SHOT_SIZE=624x800` shoots it in lines),
`agents-providers-menu`, `agents-providers-refused` and
`agents-providers-remove` (six providers, with Claude over its pace and Kimi
and Muse off: Muse's ⋯ menu open; Codex's off refused, its popover at the
switch in the yard's words for a kind crew porter runs; and the popover of
Remove Kimi's Sign-In…), `reactions` (the conversation with the parties'
reactions under three mails), `reactions-hover` (that conversation with the
actions beside one mail: Copy, the thumb up and down, its time),
`reactions-zoom` (those with the pointer on a thumb), `letters` (a long letter
of the person's and a short one), `letters-working` and `letters-blocked` (that
conversation with the yardmaster at work and blocked, as the line at its foot
says; working includes the seconds and what the yardmaster did last),
`letters-working-cut` (the same with an act too long for the line),
`letters-pictures` (letters with one picture, three of mixed shapes and seven;
shoot it at `SHOT_SIZE=960x1100`), `letters-picture-failed` (the same, with one
picture unavailable), `letters-sent` (that conversation as the window sends two
letters itself, five seconds in and a second and a half later, for a film of
their motion), `reply` (the conversation with replies among its mails, each
quoting the mail it answers where that is not the one just above), `replying`
(that conversation with the pointer on its last letter, whose row of actions
shows Reply, and the line over the box naming that letter), `notice` (the
conversation with the toast a flows view that did not answer leaves), `drawer`
(the conversation with the bead its chip names open in the drawer beside it,
under Open and Close, a picture on its newest note), `delivery` (Yard Notices
open on a hook delivery whose photo the yard holds, with a document it did not
take under the photo), `screen` (the yardmaster's screen open in the window's
main area, as Show Screen opens it, read every two seconds), `screen-live` (the
same followed on the yard's stream), `screen-hosted` (that pane on a hosted
yard from before it served the screen down the link from its edge, which
refuses the read as such, saying the screen is read on the yard's machine, with
no Show Screen offered), `screen-refused` (that pane on a yard that refuses the
read in many words, which wrap inside it), `screen-stopped` (that pane on a
session that ended after the first read: its last lines, with "Not updating" in
the head, which comes two seconds after the window opens) and `screen-wide`
(that pane on a pane of 200 columns, wider than the window, scrolled to the end
of its lines). With no state the first screen is shot, as above. A state is a
debug build's alone: the binary reads it from `FOOTPLATE_SHOT`, and a release
build does not read that variable.

In a Build shot left open with `scripts/shot-mac.sh build-rest dark hold`, try
× at approved, Delete and Undo. Both shot scripts install the same stand-in
yardr. Its flow set sends the rules to the window’s fake yard over its private
socket. The changes last until the window closes.

To add one, serve it in `src/shot.rs` (`STATES` and `populate`, or a
canned answer where no yard listens), cover it
in that file's test, and shoot it: the picture is the proof. The shot
scripts read the names from `STATES` (`scripts/shot-states.sh`), so they
need no edit. One that writes its own settings file goes in `OWN_SETTINGS`
and `own_settings` there as well, and the scripts write it none.

Attach it to a note that names the short SHA of the commit it was shot from,
passing the PNG path after `--file`, in the same shell command as the
shot, since `$shot` does not outlive it:

    yardr bead note "$YARDR_BEAD" \
      "Screenshot from $(git rev-parse --short HEAD)" \
      --file "$shot" &&
      rm -r "$(dirname "$shot")"

The temporary PNG is removed after attachment; evidence is never left in
/tmp. The yard's /private/tmp was emptied on 13 Oct, cause unknown — the
note's file is the record.

### Measuring a Mac Lines view

This proof needs a Signalbox checkout with the `signalbox-view` binary
target, Python 3 and minisign. Set `signalbox` to the checkout's path.
Use fresh directories for each bundle and package. The build leaves the
checkout alone and optimizes for size on both architectures.

    build=$PWD/dist/view-build
    CARGO_PROFILE_RELEASE_STRIP=symbols CARGO_PROFILE_RELEASE_OPT_LEVEL=s \
      cargo build --locked --release --manifest-path "$signalbox/Cargo.toml" \
      -p yard_view --bin signalbox-view --target-dir "$build" \
      --target aarch64-apple-darwin --target x86_64-apple-darwin
    arm=$build/aarch64-apple-darwin/release/signalbox-view
    view=$signalbox/crates/yard_view
    scripts/proof-view-mac.py bundle "$view" "$arm" dist/arm
    scripts/sign-view-mac.sh --dry-run dist/arm/Render.app
    scripts/proof-view-mac.py pack dist/arm dist/arm-unsigned

Only Apple silicon is for the preview. For the size comparison alone,
combine both slices and pack a second copy with the same assets.

    lipo -create "$arm" "$build/x86_64-apple-darwin/release/signalbox-view" -output "$build/universal"
    scripts/proof-view-mac.py bundle "$view" "$build/universal" dist/universal
    scripts/proof-view-mac.py pack dist/universal dist/universal-unsigned

The renderer reads `assets` under `BEVY_ASSET_ROOT`. Set that variable to
the unpacked app's absolute `Contents/Resources` path when running it.
The assets are inside the bundle so the signature seals them.

The signing step is separate from a Footplate release. After reviewing the
bundle, the person with the Developer ID Application identity and notary
profile sets both `FOOTPLATE_RELEASE_SIGN_IDENTITY` and
`FOOTPLATE_RELEASE_NOTARY_PROFILE` as for a release and runs

    scripts/sign-view-mac.sh dist/arm/Render.app
    scripts/proof-view-mac.py pack dist/arm dist/arm-signed

The script signs in place with the hardened runtime, a secure timestamp
and no entitlements. It submits a temporary zip to Apple, staples the ticket
to the app and checks it with `xcrun stapler validate` and
`spctl -a -t exec -vv`. Pack again after stapling to include the ticket.
Each proof pack above signs its one-entry catalog with a fresh test key and discards
the secret key. It keeps `test.pub` and reports the whole `.fpview` size
even over the 25 MiB limit. These packages are for local tests only.

A bundle left for a later signing run goes outside the worktree, since the
worktree is removed when its bead lands: under the yard's
`~/.yardr/artifacts/<train>/`, with the scripts it is signed with exported
beside it (`mkdir -p <that directory>/src && git archive <commit> scripts |
tar -x -C <that directory>/src`) and run from there.

To time a signed package from its download to its first frame under the
cage, build Footplate for release and run, with a new output directory,

    scripts/proof-view-install-mac.sh target/release/footplate \
      dist/arm-signed/signalbox-0.1.0-macos-aarch64.fpview \
      dist/arm-signed/test.pub request.json dist/install-proof

`request.json` is one lines-v1 request line. The script serves the package
on a free loopback port and installs it four ways: expanded once into a
read-only directory or on each launch, each with the quarantine flag set
or not. It starts the view twice for each and writes `arms.txt`. It ends
with the view run uncaged, first cold and then warm. It moves any existing
per-view cache aside before the caged runs and restores it afterward.
Under the `gpu` profile, each caged launch gets an empty cache at
`$(getconf DARWIN_USER_CACHE_DIR)dev.yardr.footplate.view.<id>`. The signed
bundle id must match the catalog id. Footplate clears this directory before
launch and after the view ends; the profile allows dirhelper, metadata reads
of its resolved parent paths and `/var` alias, and file reads and writes in
the directory. Before each caged arm, the proof seeds stale data into that
directory and records that the directory is absent after both launches.
A process started from a terminal app that is a Developer Tool skips the
exec-time Gatekeeper check (the log says `allowed via dev tool
environment`). So run it once more as a launchd job, with
`launchctl submit -l <label> -- <a script that runs it once and then
launchctl remove <label>>`, since a submitted job is started again when
it exits.

### The page check (Linux)

On Linux a kept page is painted by the system's WPE WebKit on a thread of
footplate's own (`src/wpe.rs`). WebKit aborts the whole process when its
sandbox (bubblewrap) cannot start, as in a container or on a kernel that
refuses unprivileged user namespaces, so before WebKit starts in a run,
footplate runs itself as a child with `footplate --page-check`, once a run:
it paints an empty document under the page cage and exits 0 at its first
frame, 2 where this system has nothing to draw with (no WPE, no
WPEPlatform, `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` set, or WebKit's
remote inspector turned on), and
otherwise 1 or WebKit's abort (134). A failed check is the Pages pane's
"WebKit could not start its sandbox on this system" sentence. It can be run
by hand the same way, and says why it failed on stderr:

    footplate --page-check; echo $?

A debug build also draws a file to a picture through the same check and
view, at 1280 by 800 logical pixels and the scale given, under the cage:

    footplate --page-draw src/fixtures/page-cage.html page.png 2

In a Debian sid container started as `SHOT_IMAGE=debian:sid` starts one
(above), as a user with no root, both draw; under docker's default profile
bubblewrap cannot make its namespaces, `--page-check` aborts, and
`--page-draw` says the check failed and exits 1.

### The page cage's proof

A kept page is drawn in WKWebView (`src/webview.rs`) only on a pair of macOS
version and WebKit build listed in `PROVED_WEBKIT`, and a pair gets there by
passing the proof, on that Mac, logged in, with its screen:

    scripts/test-page-cage.sh [shot.png]

It builds the debug footplate and runs it with `FOOTPLATE_PAGE_CAGE`, which
draws `src/fixtures/page-cage.html` in the web view under the kept page's cage
and counts what got out on listeners of its own (`src/cage_proof.rs`): the
mDNS group for lookups (each host the page names is under a random `.local`
label, which nobody answers), a TCP listener per row and the dead proxy for
connections, a UDP listener for WebRTC. Each listener must first hear a
control of the run's own: the lookups' a lookup of `self-check` under the
label, before the page loads. No `sudo`, and nothing of the
system's is changed. It prints the macOS version, the WebKit build, the
self-checks, each row and count, and exits 0 only where every row held and
every count is zero but the two residues mckean accepted (WebRTC's STUN
datagrams, and the empty connection a link's activation opens), which it
prints as `rec` lines, with the line to paste into `PROVED_WEBKIT`, both
counts in it. The gate
does not run it: a change to `src/webview.rs`, a move of gpui or a new WebKit
build (a Safari update) does, and its output and shot go on the bead's note.
Where the screen cannot be shot (the Mac locked), the shot is the web view's
own picture, which shows the page but not where it stands in the window.

On Windows the page is drawn in WebView2, held to the same cage, only on a
runtime whose full version is listed in `PROVED_WEBVIEW2`. The proof passed
on `158.0.4370.61` (footplate-330p).
The proof deliberately exits with its views open, so
`Failed to unregister class Chrome_WidgetWin_0. Error = 1412` after `PASS`
does not change the verdict (on the runner, an ordinary close took under
two seconds and printed no such error).
The same command runs the proof there, in Git Bash on a Windows
desktop with the Microsoft Edge WebView2 Runtime (it prints `WebView2
<version>` where the Mac prints its pair), with the same rows and counts, and
on a pass prints the line for `PROVED_WEBVIEW2`. Its shot is the web view's own
picture. The runtime updates itself with Edge: a new major every two weeks since
version 152 (August 2026), with security patches between. A line names one
full version, so it holds until that machine's next update, two weeks at the
most; a line is added by a bead whose note holds the proof's
output from a real Windows machine running the runtime a person has. The
`windows` job of `.github/workflows/windows.yml` runs the proof on its runner
where the run asks for it (`gh workflow run windows.yml --ref <branch> -f
page_cage=true`): it prints the runner's runtime, and keeps the proof's output
and picture as the run's `page-cage` artifact, and never fails the run. A pass
on the runner is a runner's, and adds no line by itself.

The Windows job also runs `scripts/test-windows-close.py` on the ordinary
debug build against a loopback yard. It closes the window with no page,
then on a listed runtime twice just after a kept page loads and once ten
seconds later. It also quits with a page open using `Ctrl+Q`. Each time the
process must exit successfully within two seconds and leave no WebView2 data
folder. This check runs even when the cage proof is off.

Windows' resolver asks a name under `.local` by its labels. On the runner
(run 49950133173), a name of three labels (`row.label.local`) went only to
the network's DNS server, so no listener of the machine could hear it, while
one of two (`row-label.local`) went to that server and the mDNS group as
well. So on Windows a row's host is joined to the label by a dash, and the
proof listens on the mDNS groups (224.0.0.251 and ff02::fb) and LLMNR's
(224.0.0.252 and ff02::1:3), printing what each heard. Where none hears the
run's own lookup, the proof does not stop: it loads the page and measures
every row and count, prints the DNS count as `no control: <why>`, and fails
on it by name, with no line for the list. A Mac's proof stops at a deaf
mDNS group, as it always has. A link the run cannot press (the page gone
from under it) fails by name too, and the run goes on. A debug build's
WebView2 view logs each navigation it decides and how it completed.

If the initial wait for `cageRead` runs out on Windows, the proof prints
the WebView2 startup stages in milliseconds from the environment request,
the last script result and, where the view exists, tries to take its picture.
To check that report, run the proof with `FOOTPLATE_PAGE_CAGE_SKIP_NAVIGATE=1`
in Git Bash. The debug proof stops short of the first `Navigate`, so the
wait should fail after the view is stored. On a Windows dispatch add
`-f page_cage_stall=true` alongside `-f page_cage=true` to check that failure
after the ordinary proof. The same artifact keeps the second run's
`stall.txt` and any `stall.png` apart from the ordinary output and picture.

Cancelling a link can cost WebView2 the whole document, including the
page's timers. The Windows proof runs the scripted links in pairs before
the real clicks. Each pair has a fresh view with the usual two script
restores. The proof fills the first timer in the initial page and the next
in its first restore. The second restore has no link timer. Both addresses
of the timed swap run in the same view. The proof reads the result only
after the timers have run, since even a read through `ExecuteScript` can
make WebView2 attribute a click to the person. Every view contributes to
the same counts.

On Linux the page is painted by the system's WPE WebKit (`src/wpe.rs`), and a
build is named by the hash of the files that carry the cage, which
`PROVED_WPE` lists with the packages they came from. A new WPE WebKit,
libsoup, GLib, bubblewrap or xdg-dbus-proxy build is proved with:

    scripts/test-page-cage-linux.sh [shot.png]

It needs no window, no root and no network. It runs `footplate
--page-proof <shot>`, of the debug build (`PAGE_CAGE_PROFILE=release` runs
the release build's, which carries the same proof), and the proof does the
rest itself, the same way whoever starts it: footplate on a build not on the
list starts it too, in a release, and keeps a pass (docs/window.md, "A page
drawn in the window, on Linux"). It enters a user, network and mount
namespace of its own (`src/netns.rs`): a TUN device is the default route of
IPv4 and IPv6 and counts every packet bound off the machine (but the kernel's
own router solicitations to `ff02::/16`), `resolv.conf` names `127.0.0.1`,
where footplate answers and counts every lookup, `nsswitch.conf` resolves a
host by `files dns` alone (no `resolve`, `mdns` or `myhostname`, which answer
outside it; the folders of systemd-resolved's, avahi's and nscd's sockets
are hidden as well), and `HOME`, `XDG_DOWNLOAD_DIR` and the rest point into a
temporary folder. It compiles `scripts/page-layout.c` (carried in footplate)
with `cc` against the installed WPE headers (`pkg-config --cflags --libs
wpe-platform-2.0`) and fails where it prints anything other than `footplate
--page-layout` (the sizes and offsets of footplate's copies of WPE's structs,
the instance sizes read through `g_type_query`); with no compiler or no
headers it fails too, and never passes with the check skipped. Each counter hears a control of the run's own first, the sink a TCP
attempt to `192.0.2.1` and `2001:db8::1`. It draws the same fixture in the WPE
view (`src/cage_proof/linux.rs`), its script rows read by
`webkit_web_view_evaluate_javascript` and its links pressed by posted pointer
events, both answered only in a process started as the proof, and passes on
the same rows, with no download started
or file written. WebRTC reaches nothing on Linux, so a STUN datagram gates
there. A link's residue is printed as two counts, at the link rows' listeners
and at the dead proxy, which on WebKitGTK's network process are the `CONNECT`
lines and the empty connections a link opens. It prints the line for
`PROVED_WPE`. With `--keep <folder>`, which footplate passes and the script
does not, a pass is kept there as a line of `proved-wpe` (written whole to a
file beside it and moved over it); any end but a pass says why on its last
line, `why  <line>`, which the pane shows.

On a Mac the script runs itself in a `debian:sid` container
(`PAGE_CAGE_IMAGE` names another) with bubblewrap's profile and
`/dev/net/tun`, and copies the shot out; that proves sid's aarch64 build. An
x86_64 build is proved by the `page-cage` job of `.github/workflows/linux.yml`,
in a container of the image asked, Arch's by default:

    gh workflow run linux.yml --ref <branch> -f page_cage=archlinux:latest

It keeps the output and the shot as the run's `page-cage-linux` artifact.
`FOOTPLATE_PAGE_CAGE_BREAK` (the job's `page_cage_breaks`), a debug build's
alone, takes belts off to show the proof failing without them: `proxy` (the lookups and packets reach
the resolver and the sink), `route` (the sink's control is not heard),
`download-policy` (served with no CSP, `decide-policy` hands a download to
WebKit, and `download-started` cancels it: the download rows hold, the
engine is not proved) and `download` (nothing cancels it: files land and the
download rows fail).

WebKit's remote inspector (`WEBKIT_INSPECTOR_HTTP_SERVER`, measured
listening on its port, or `WEBKIT_INSPECTOR_SERVER`) is refused as the
sandbox's variable is: with either set, no view opens and the Pages pane says
so.

WebView2's loader is linked into `footplate.exe` (webview2-com-sys's
`WebView2LoaderStatic.lib`), so the Windows zip carries no
`WebView2Loader.dll`.

## The icon

The icon is a capital Y drawn as a wye, the junction where a track forks in
two: yard rust (`#D3602F`) on a dusk (`#161718`) tile. It comes from yardr's
style guide, and it is never redrawn: its cuts are square. The SVGs in
`assets/` are the source and the PNGs are rendered from them, so a size wanted
later is rendered from the SVG and not scaled from a PNG. Which file goes
where:

- `icon.png`, 1024 pixels, from `footplate-macos.svg`: the macOS frame, the
  tile 824 wide in the middle with the 100 pixels of margin Apple's grid
  has, and the corners transparent. It is the dock's icon when the program
  starts, the bundle's icns from 64 pixels up, and the picture on the About
  card on every system.
- `icon-512.png`, 512 pixels, from `footplate.svg`: the full tile, edge to
  edge and rounded at 228 of 1024. It is Linux's: `footplate.png` of the
  archive, and the icon `src/taskbar.rs` installs at 512 pixels.
- `icon-small-16.png` and `icon-small-32.png`, from `footplate-small.svg`:
  the full tile with the line 112 thick where the others have 80, so that it
  does not go faint. The bundle's icns takes them at 16 and 32 pixels, and so
  does Linux: `src/taskbar.rs` installs them as the 16 and 32 pixel hicolor
  icons, and under X11 puts the 32 pixel one in the window's icon, whose
  larger sizes are the full tile scaled.
- `tray-icon.png`, 128 pixels, from `footplate-tray-symbolic.svg`: the Y
  alone in one colour, black on transparent. The menu bar item and the tray
  item draw it, and the system recolours it, or the program turns it white
  where the settings choose that (`src/tray.rs`).

The small tile is for the pixels drawn, 16 and 32, whatever the size in
points: the icns takes it for 16 points, for 16 points at twice the pixels
and for 32 points, and the macOS frame for 32 points at twice the pixels
(64) and every size above it (`scripts/bundle-mac.sh`). The style guide's
light tile is for light surfaces and footplate draws none, so it is not here.
`rsvg-convert` (librsvg) renders the PNGs, and what it renders is the style
guide's own PNGs, pixel for pixel (`icon-512.png` is that file):

    rsvg-convert -w 1024 -h 1024 assets/footplate-macos.svg -o assets/icon.png
    rsvg-convert -w 512 -h 512 assets/footplate.svg -o assets/icon-512.png
    rsvg-convert -w 16 -h 16 assets/footplate-small.svg -o assets/icon-small-16.png
    rsvg-convert -w 32 -h 32 assets/footplate-small.svg -o assets/icon-small-32.png
    rsvg-convert -w 128 -h 128 assets/footplate-tray-symbolic.svg -o assets/tray-icon.png

It stands in the window, and in the dock or the taskbar. gpui's window
options have no icon, so the program sees to it when it starts
(`src/taskbar.rs` for Linux):

- macOS: it is set on the application, which is what a bare binary
  (`cargo run`) has to show in the dock. Finder, Spotlight and the dock
  while footplate is not running show the icon of the bundle, when there is
  one: see "Building".

  The dock's icon also carries a number, when something waits for you: the
  mail you have not read and the cards to decide, over every yard footplate
  follows. They are the numbers the switcher says per yard, summed; the
  notices of a yard are not in it, nor are the beads parked for your move.
  It changes as they do, with the window behind another or hidden, and it
  is gone when nothing waits. A yard that is not reached counts what it
  last had (`src/dock.rs`). There is no setting for it, and no count on a
  Linux taskbar.
- Linux: a desktop shows the icon and the name of the desktop entry whose id
  is the window's (`footplate`). There is no installer to put one there, so
  footplate writes its own, for you alone: `footplate.desktop` under
  `$XDG_DATA_HOME/applications` (`~/.local/share` without the variable) and
  the icon in three directories of `icons/hicolor` beside it, `16x16/apps`
  and `32x32/apps` with the small tile and `512x512/apps` with the full one.
  They are written when they are missing or differ, so the entry names the
  binary that ran last. It is for the open window and not in the menu of
  applications (`NoDisplay`). The Linux archive carries an entry that does
  show in the menu, which [Installing](../README.md#installing) has you copy
  to the same place.
  footplate leaves an entry like that as it is, whichever binary ran, and
  makes over only one that hides itself or is no entry at all. Where a
  package put a `footplate.desktop` that shows in the first of the system's
  data directories (`$XDG_DATA_DIRS`, `/usr/local/share` and `/usr/share`
  without the variable) that has one, as a desktop picks it (`NoDisplay` or
  `Hidden=true` there means it does not show), footplate writes none of its
  own, which would hide that one from the menu, and deletes the one an
  earlier start wrote, if it is exactly the entry footplate writes; one of
  yours that differs, even in its `Exec` alone, is left. The icons are written as ever. A desktop that
  has not read the entry by the time the window opens, on the very first
  start, shows the icon from the next.
  Under X11 the icon is also set on the window itself (`_NET_WM_ICON`), for
  a panel that reads no desktop entries. To be rid of both, delete the four
  files, the entry and the three icons.

## The code

The files a change starts from. `AGENTS.md` says what every file holds.

| File | Holds |
|---|---|
| `src/api.rs` | the client: the calls, the stream, their JSON, by the socket or at an address over TCP and TLS; a pairing code redeemed, a Kratos account signed in at a hosted edge, the legacy member-pairing request kept for API tests; a file read from a site, and a JSON post to one, that is no yard |
| `src/feedback.rs` | what the Feedback form sends, and where: one survey answer to yardr's PostHog (EU), made as plain functions (the payload, a fresh id for each send, the words of a refusal) and sent by `api::post_json`; the write key and the survey's id are two constants, and with either empty there is no project to offer |
| `src/fetch.rs` | the yardr on this machine, as plain functions over a `Machine`: found in order by whole path, the one an older footplate kept moved, the installer fetched from yardr.dev and run; what `yardr doctor` names for a Mac or a Linux box, fetched and checked by checksum; and the yardr asked its version for the About card |
| `src/setup.rs` | the first run as yardr's commands, with no window: each run with its arguments and its JSON read, the PATH made from doctor's data, the import's questions answered, a login led by what yardr prints |
| `src/yard.rs` | which yard is opened, as plain functions: the environment's one yard or the open one of the settings, each yard's token file and its mode, a hosted yard's session file beside it |
| `src/session.rs` | following a yard on a thread, one for each yard of the settings: who the window is for, the state it starts from, trying again, or not when the device is not let in |
| `src/model.rs` | what the window shows, as plain functions: the rows, the open conversation, unread and what is acknowledged |
| `src/draft.rs` | what is not sent yet, as plain functions: for each yard each conversation's attachments and text, what is refused and why |
| `src/save.rs` | where a picture is saved and under what name, as plain functions: the Downloads folder, the file's name held to the yard's rule for names (and, on Windows, to what Windows keeps a file under: no device's name, colon or `< > " \| ? *`), and the write, which never overwrites a file or follows a link and numbers a name that is taken |
| `src/window.rs` | the window: draws the model and the draft, and makes the calls they ask for |
| `src/window/firstrun.rs` | Set Up a Yard Here: the steps of the first run, drawn where the yard will be |
| `src/window/crewrun.rs` | what a crew member runs on, beside its line: the menu, the popover of a pick and the switch |
| `src/window/commands.rs` | the window's commands in one table: each one's title, its place in the menus, its key and the systems that show it; the menus, the tooltips and Keyboard Shortcuts are read off it |
| `src/window/acts.rs` | what each command does and when it can |
| `src/window/keys.rs` | the contexts the keys answer in, how a key is written for a person, and each view's own keys |
| `src/window/go_to.rs` | Go to…: the field, the places under it, and which of them what is typed leaves, as plain functions |
| `src/window/add_yard.rs` | the dialog a yard is added in, and paired or signed in to again: the ways the system offers and the one it opens at, as plain functions, and the fields each asks for |
| `src/window/shortcuts.rs`, `src/window/app_menu.rs` | the Keyboard Shortcuts sheet, and the window's own menu on Linux and Windows |
| `src/window/layout.rs` | what stands in the window for each place, from the rail to the pane, and the layers over it |
| `src/window/layer.rs` | the one table of what stands over the panes and has the keys, the topmost first, and what rests under it |
| `src/window/ui.rs`, `src/window/metrics.rs`, `src/window/motion.rs` | the shared pieces, the measures and how what opens moves in ([the look](look.md)) |
| `src/window/place.rs` | where the window opens and the frame it comes back to, as plain functions over the displays |
| `src/window/feedback.rs` | the Feedback form over the window: its fields, and the send, off the window's thread |
| `src/window/search.rs` | the search box over the window and the magnifier that opens it: when the yard is asked, what stands in the box, and where each thing found opens |
| `src/window/agents.rs` | the operator's pages in the Yard view (the Agents view of the code): Agent Groups and Routing, the rows, menus and popovers the view's pages share, and a group's switch and Edit panel |
| `src/window/new_group.rs`, `src/window/new_agents.rs` | New Group… of the Agent Groups page, and the rows that say how a new group's agents run, which Build's forms share |
| `src/window/access.rs`, `src/window/invite.rs` | People & Access in the Yard view: Teammates with its Invite form, Grants and Pair a Phone |
| `src/window/edge.rs` | **Use It From Your Phone**, setup's last step: connecting the yard to its edge, the phone's app and the pairing |
| `src/window/yard.rs` | the Yard view's list, which entries it has and which one shows, and its pages of settings: Agents & You, Connection, Telemetry and Start at Login |
| `src/window/providers.rs` | the Providers page of the Yard view, read, with a row's steps asked of the yard: drawn from what the yard's `Providers` call says of its harness kinds, who runs each with the provider it burns, and the models its agent lists, and from what its `ProviderStatus` call says of each provider's plan and usage windows, its paused groups and its lost sign-ins, as plain functions and the rows that draw them |
| `src/select.rs` | a message's text, drawn as its blocks, and the selection the mouse makes in it |
| `src/markdown.rs` | the light Markdown a text is drawn with, as plain functions: fenced and inline code, lists one level deep, headings to the third, bold and italic; the rest stays as written |
| `src/taskbar.rs` | Linux: the desktop entry and the window's icon, for a taskbar |
| `src/shown.rs` | Linux: whether the window shows, for a voice session that does not go on under one that shows nothing: the rule as plain functions, then the X server's word on a connection of its own |
| `src/dock.rs` | macOS: the number on the dock's icon, of what waits |
| `src/titlebar.rs` | the window's title bar: its options for each platform, its measures (the band's height, where the traffic lights end, where a head may begin), and on macOS, where the content reaches up into it, the drag and the double-click on the window's top strip, as plain functions; then AppKit's move of the window, which gpui has no call for |
| `src/tray.rs` | the item in the Mac's menu bar and in a Linux desktop's tray: what it says and what its icon shows as plain functions, and its menu of the yards |
| `src/webview.rs` | macOS and Windows: a kept page in WKWebView or WebView2 held to the page cage: the cage, the scheme's answer, the navigation rule, the one-second hold, the proved WebKit builds and WebView2 runtimes, and WebView2's arguments and pieces as plain functions; then each web view at a rectangle over gpui's window: on a Mac its scheme handler, delegates, rule list and dead proxy, on Windows its InPrivate controller, answered requests, event handlers and dead proxy |
| `src/wpe.rs` | Linux: the system's WPE WebKit, opened at run time by `dlopen`: what it is (version, WPEPlatform, the build's hash) and the page thread that paints a kept page into memory under the page cage through a display, view and toplevel of footplate's own, frames out as bytes; `--page-check`, run as a child (`run_child`) before WebKit starts in footplate's own process; the rules (the frame's copy, the policy decision, where the rules compile, the hash) as plain functions |
| `src/cage_proof.rs` | debug builds on macOS and Windows, every build on Linux: the page cage's proof, the fixture drawn in the web view and every lookup, connection and datagram counted, and the verdict; on macOS and Windows in a gpui window (scripts/test-page-cage.sh) |
| `src/cage_proof/linux.rs` | Linux: the proof in WPE with no window, in a namespace of its own, with its resolver, folders and breaks (scripts/test-page-cage-linux.sh) |
| `src/netns.rs` | Linux: the namespace the proof runs in, its TUN sink counting each packet by where it was bound |
| `src/notify.rs` | the system's notifications: what is told of, that a burst is one and whether it sounds, as plain functions; then macOS's notification center and Linux's `notify-send` |
| `src/fake.rs` | a yard for the tests: a unix socket in a temp dir (what a test starts with, except on Windows, which has no socket), or a TCP port of this machine with tokens and a pairing (what a test starts with on Windows), that answers the documented JSON; a stand-in edge in front of it with the login flow, which can turn a path away as the yard's web gateway does, and with member sessions: it opens a member's pairing as the router would and refuses the code in any other session; and a stand-in for PostHog's capture, which keeps each request whole |

The tests run without a yard and without a screen. The yard a test starts
with is the fake's socket, and on Windows, which has none, its TCP port, so
a test that needs no socket runs on both. On Windows the ones that are about
the socket, make a symlink, read a file mode, run the shell stand-in for
yardr below or check what the window offers on a Mac or Linux alone are left
out (`#[cfg(unix)]`), and the rest run in the Windows job. Where only Windows
can say (a junction at the name a picture is saved under, a device's name),
a test has a `#[cfg(windows)]` block that the Windows job alone runs. The
client is tried against the
fake yard for each call, and through a stand-in edge for Kratos sign-in,
including wrong passwords and expired flows; an image and the stream, by
its socket and at an address, with a pairing, a wrong code and a removed
device, and a stream stopped while it waits, against a yard that keeps it
open when its client hangs up (the fake ends it by default, as a real yard
does, and Windows needs a stop of the client's own), the model as it is, and
the window itself on gpui's test platform, where an image on its clipboard
is pasted and the draft sent with Enter. gpui gives a test no way to make
the paths of a file drop, so the window's test hands the files to what a
drop calls and drops nothing but an empty one. The fake yard speaks no TLS:
at an address the tests run over plain HTTP on this machine, and one test
that is not run by the gate (`cargo test tls -- --ignored`) makes the
handshake with a site of the internet.

The lookup of yardr is tested on a machine under a temporary directory, with
stand-ins for yardr and the login shell: each step in order with the ones
before it taken away, no network and no write up to the installer, a broken
`<home>/binary`, a shell that fails or hangs. The installer and what doctor
names are fetched from a stand-in for the site, a port of this machine, and
yardr.dev is asked nothing: sent on from one address to another, checked, kept
or run, and refused for each reason. The move of a kept yardr is tested with
and without a login service, and failing at each step. The yardr's version is
asked of a script that stands in for it, which says what each test writes it
to say, or ends badly, or does not end.

The Feedback form is tested against a stand-in for PostHog's capture, a
port of this machine that keeps each request whole and answers with the
status a test gives it: the payload is held to the survey's answer and its
four properties, no token rides on the request, each send has an id of its
own, and a send that fails leaves the form as it was. No test uses the real
key or host.

The first run is tested against a stand-in for yardr, a script that answers
each command with the JSON a test gives it and writes down what it was
called with: the window goes from no yard to the yardmaster's conversation
against it and the fake yard, and no test fetches or runs a real yardr. One
test that the gate does not run puts the same commands to a real yardr, in
a home of its own (`a_real_yardr_takes_the_first_run_s_commands` in
`src/setup.rs` says how).

Moving a bead and editing a line are tried against a real yardr by one command,
on Linux and on a Mac, which the gate does not run:

    scripts/live-yard.sh

It builds the tests, makes seven throwaway yards in one new folder under `/tmp`,
runs `src/window/tests/live_yard.rs` against them and takes them away, in
about ten seconds once built. The window there is the real one on gpui's test
platform, so nothing shows on the screen. It moves a bead, renames a stage and a
line, adds and deletes a stage and takes each back, tries an edit over someone
else's change, switches between two yards with the same line, and asks about,
moves and withdraws the beads of one yard from All Yards with another open;
after each act the yard's own yardr is asked what stands. A yardr from v0.26.0
takes a line whole, and there the edits wait for one Save; with an older one each
is written at once. Run it with one of each where Build changed. No agent, daemon,
peer or edge is in it. It needs `python3`, and takes the yardr on the PATH, or the one
`FOOTPLATE_REAL_YARDR` names by its whole path; `LIVE_YARD_BIN` names a test
binary that is built already. Your own yard's open beads and flows are read
before and after, and never written; the script refuses to make a yard inside
its home. Where that yard's own work changed it meanwhile, its events are
looked through for the name the test writes under.
