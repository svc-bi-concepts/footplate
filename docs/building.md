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
  below).
- Windows: the MSVC toolchain (`x86_64-pc-windows-msvc`, with the version
  `rust-toolchain.toml` pins) and the Visual Studio Build Tools with the C++
  workload, which bring the linker and the Windows SDK (`gpui-pre` embeds a
  manifest with its resource compiler). A debug build compiles gpui's shaders when the window opens; a
  release build compiles them with the SDK's `fxc.exe`, which
  `GPUI_FXC_PATH` names if the build does not find it. The jobs in
  `.github/workflows/windows.yml` run `cargo build` and `cargo test` on a
  `windows-latest` runner when a release asks, or by hand, and build the
  release's zip there (below). The gate runs on a Mac and builds nothing for
  Windows, but `scripts/check-windows.sh` type-checks the tree for it, tests
  included (`cargo check --target x86_64-pc-windows-msvc --all-targets
  --locked`, with stand-ins for the C tools a Mac lacks), so a compile error
  there fails the gate. It links nothing, runs no test and shows no warning, so
  a change under `cfg(windows)` still needs a run of the workflow. Off a Mac,
  and where the pinned toolchain has no such target (`rustup target add
  x86_64-pc-windows-msvc`), it says that it skipped.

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
there. Deleting the cache loses nothing but time: the next gate run builds
from nothing and leaves a fresh copy behind it. When nothing compiled changed
since `$YARDR_BASE` (else `origin/main`): nothing under `src/`, `assets/`,
`vendor/gpui-pre-apple/` or `.cargo/`, none of `build.rs`, `Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`, `.yardr/test`, `scripts/test-gate.sh` or
`scripts/check-windows.sh`, no file named in `src/` or `build.rs`, and no
deleted file, `.yardr/test` prints a skip line and exits 0 without seeding,
running cargo or writing the cache (a missing base, git failure or empty diff
runs in full). A `*.md` file, or one under `.yardr/flows/` or `.yardr/roles/`,
counts as named in `src/` only with `../` before it, as an include writes it:
fixtures there hold such names as plain strings.

The gate also runs `sh scripts/test-view-stage.sh` on a full run and when
only the view flow or its scripts changed. It uses git, jq and Python 3
with stand-ins for the yard, cargo, Docker, minisign and the Mac tools.
In the same way it runs `sh scripts/test-shots.sh` on a full run and when only
the shot scripts, the `scripts/linux-container.sh` they source, or their tests
changed: every `scripts/test-shot-*.sh`, side by side, with stand-ins that need
no build and no display. One that cannot run on this system exits 77 and is said
to be skipped.

For a full run, `.yardr/test` asks `yardr compute` for one ticket before
touching the cache. It shares a ticket the caller already holds. A landing
asks with `--class landing` and leaves the time in the queue out of its
deadline. Without a `yardr` on PATH that knows `compute`, the gate says so
and runs without a ticket.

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
fresh from its sources' mtimes. The X11 shot above and the page cage's proof
(below) keep trees of their own for each checkout too, in the same volumes,
and a shot leaves them alone.

The container is Debian 13, the release's. `SHOT_IMAGE` names another
Debian image, as `SHOT_IMAGE=debian:sid scripts/shot-linux.sh <state>
"$shot"`: Debian 13's WPE WebKit (2.48) has no WPEPlatform, so a shot or a
run that draws a kept page needs sid's (2.54). Such an image also gets
`bubblewrap`, which WebKit puts its web process in, is started with the
docker profile bubblewrap needs to make its namespaces (`--security-opt
seccomp=unconfined --security-opt systempaths=unconfined --security-opt
apparmor=unconfined`), and keeps its build in a volume of its own
(`footplate-shot-target-<image>`), so a sid build never lands in Debian 13's
tree. `scripts/linux-container.sh` takes the image and those options as
`image` and `docker_opts`; `scripts/release.sh` sets neither and builds on
Debian 13.

A look the Linux container cannot draw — on macOS the content reaches
into the title bar and the traffic lights stand over the rail — is shot
on the Mac itself instead, with `scripts/shot-mac.sh`, from the
worktree, after the last commit and a `cargo build` (a gate that passed has
removed footplate's):

    scripts/shot-mac.sh <state> <light|dark> "$shot"

It opens the real window on this Mac, at its usual 960 by 640 or at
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

`SHOT_TRAY=with` or `without` shoots closing the window under sway, for one
state: with, waybar runs in footplate's session bus as the tray's watcher and
host; without, nothing does. The window is shot as ever, closed with `swaymsg
kill` and shot again as `<out>-closed.png`, and the script says whether
footplate still runs; with the tray, the item's `Activate` is then sent over
D-Bus (`dbus-send`), as a click on it does, and the window that comes back
from the scratchpad is shot as `<out>-shown.png`:

    SHOT_TRAY=with scripts/shot-linux.sh yardmaster "$shot"

The states are `yardmaster` (the conversation with the yardmaster, with a
few mails), `crew` (chat with the sidebar's groups full: crew working
and stopped, a linked yard's people, this yard's people, and unread
notices), `crew-run` (that conversation with what the yardmaster runs on
at the right of its line, `claude-opus-5-6` and `high`), `crew-run-menu` (the
menu it opens), `crew-run-harness` (that menu with its list of harnesses
open), `crew-run-switch` (the popover after Codex is picked, with what will
run and what was), `crew-run-unknown` (the same where the yard knows neither
the provider nor the account), `crew-run-waits` (a switch that waits
until the yardmaster is idle), `crew-run-models` (that menu with More models
open, for a yardmaster on opencode at a yard that keeps lists of models: two
providers, one model with no name, and when the list was read),
`crew-run-efforts` (the popover on Codex after a model is picked that lacks
the effort set, with that model's efforts open), `crew-run-other` (the
popover with the field for a model that no list names, as `Other model…` in
the menu opens it), `thread` (a long wrapped thread from alternating senders,
the newest mail holding the whole-text Markdown sample, above one with an
image), `column` (a long conversation over
three days, grouped by sender, with short links, a correction and a
code block of one line),
`column-hover` (that conversation with the pointer on the code block's
letter: its row of actions under it, Copy, the thumbs and its time),
`column-copy` (that with the pointer on the block itself: its copy
control shows at the block's top right),
`column-top` (that conversation scrolled to stand a letter at the top of
the list, with the pointer on it: its row of actions under it),
`older-unread` (the yardmaster's conversation of 120 mails, ninety of
them unread and forty of those older than its newest fifty, opened: the
window reads back to the oldest unread mail, so the yardmaster's row
shows no count while the assembly's, not open, shows its three),
`plain` (an open decision card of a plain ask), `plain-select`
(that card with a selection posed over its context), `lines` (that
card with one of jo's beads changed, so Lines carries its badge), `page` (an
open card whose note carries a page, an image and a file, the web view taken as
answering, so that the page's row has Open and run), `page-unset` (that
card on a yard with no web view set: a page, an MP4 and a PDF, each with
Save, and the MP4 with Play),
`page-unset-many` (that card with several pages: the sentence once under
them), `mail` (a mail with
a page and an image), `mail-files` (a mail with two named files, a PDF and an
MP4 whose name is 60 letters long), `image` (that mail's image open full size over
the window, with its Save beside the ×), `image-menu` (that mail's picture
with the menu a right-click on it opens), `run` (an
open card of a run ask: the forged one of the run card's test, whose
question forges the yard's lines, and which carries two files), `run-texts`
(that card with its tap open, each file under its name), `frame` (a short-command run ask
with its moves row and its bead's thread and image under it, its head
naming the stage alone), `decide` (that card with the bead's flow
served), `decide-blocked` (that window with the yardmaster at a prompt in its
pane: the list's top names it, with Screen at its right), `decide-triage` (36 parked triage issues, no asks, the first issue
open), `decide-ask` (33 parked issues and three asks, the core question
open), `decide-unfolded`
(that queue with its parked beads unfolded), `decide-filtered` (that queue
with `yardr` in its filter, which finds rows of two groups),
`decide-filtered-none` (with words that find nothing), `decide-none` (no asks or parked
beads), `decide-clear` (the parked issues of `decide-triage`, no asks and two
answered today, no card open: "Nothing waits for you."), `decide-run` (the security review's run open, its real one-line
command, and a line the clerk signed onto it under the clerk's name), `decide-many` (the last of the three asks open, above the parked
queue), `toast-done` and `toast-fault` (the core question with the previous
approval's command and result above its answer buttons), `decide-ask-long`
(the core question with its context told four times, its foot below the
fold: the pinned answer row and the next card's line),
`decide-decline` (the card of `plain` with Decline pressed, its words field
asked for), `decide-no-options` (that ask with no options: the words field and
its buttons alone), `decide-yard` and `decide-yard-run` (a pick and a run the
yard itself asks, each with "Ask the yardmaster" on its row), `decide-several` (an ask that takes several open, four findings and "You
decide", the first and the third recommended and ticked),
`decide-several-decided` (that ask answered with two picks, each named),
`decide-aside` (a question put aside until tomorrow, opened from Put aside:
its options, the recommendation chosen, "Put aside until" under the question,
Answer and Decline), `decide-aside-decline` (a run put aside, opened there
with Decline pressed, its words field asked for), `decide-aside-gone` (the Put
aside row is still in the history, but the bead read no longer has its ask; the
card stands read-only with "No longer put aside"),
`decide-default` (a question the yard will take the default of open, its
line and its `default` mark, with a plain question beside it, another of
several picks under "Will take their default" and one under "Taken by
default"), `decide-default-taken` (the one the yard took open, its line and
Change), `decide-default-change` (that card with Change open on its pick),
`decide-files` (an ask with a before and an after over three options with
a picture each, as tiles; `SHOT_SIZE=624x800` stacks them),
`decide-files-texts` (two drafts of a text side by side),
`decide-film` (an ask with a film over its question and a text under its
context), `decide-film-playing` (that film playing in its box, a minute of
ffmpeg's test picture with its seconds counted, 1920 by 1080, which the state
makes with the machine's own ffmpeg; left up it plays to its end) and
`decide-film-filled` (that film filling the window, paused at its twelfth
second), `decide-pictures` (an ask with six pictures over its question),
`decide-pictures-open` (that card with the second picture full size, a step
to either side of it),
`decide-words` (a question whose recommended pick needs words: its Answer
button disabled, saying `needs words`),
`teammates` (an open card of a
teammate invite), `teammates-list` (the teammates view open on its row:
every user with their role, a paired, an invited and an unmapped one),
`teammates-invite` (that view with the Invite form open, eve typed, and
the card's sentences the preview answered), `weighty` (a weighty run ask's
card beside a routine one's), `weighty-mapping` (a weighty mapping ask's
card beside a routine one's), `held-message` (a mapping card that holds a
stranger's mail, which the operator reads on the card, above its options,
before a pick), `delivered-message` (that card dealt with by "Let in,
once", the mail its pick released read whole under it, as `Read message`
shows it) and `hook-message` (the yard row with a hook delivery's notice read
whole, as `Read whole` shows it; these two press their control themselves, as
the script drives no pointer), `weighty-trojan` (a weighty run ask's
card whose weight line carries a line file's Trojan name, read as
letters, beside a routine one's), `yard-agents-you` (the yard's Config on
Agents & you, of this machine's yard), `yard-agents-you-member` (that entry
for a member on this machine), `yard-shell-cards`,
`yard-shell-cards-confirm`, `yard-shell-cards-on` and
`yard-shell-cards-old` (that entry with its Shell cards switch off, its
confirm open, on, and saying its yard is from before the switch),
`yard-shell-cards-far`, `yard-shell-cards-far-confirm` and
`yard-shell-cards-far-on` (that switch off, its confirm and on, on a yard at
an address, the style above it read-only), `yard-switches` (that entry with
its three switches: Shell cards off, General cards and Upgrade notices on),
`yard-general-cards-confirm` (General cards off, its confirm open),
`yard-connection` (the yard's Config on
Connection, of this machine's yard), `yard-connection-edge` (that entry
for a far yard whose web view is the browser's address at the edge and whose
operator is another, so that the list holds
Agents & you and Connection alone and the head says the window is not its operator, and
whose help says how a yard behind the edge is entered), `yard-telemetry`
(the yard's Config on Telemetry, on with the install id and the next payload),
`yard-telemetry-off` (that entry off, with the consent words and Turn on),
`yard-telemetry-reading` (that entry with the switch asked for and not
answered: the turning mark beside `reading the telemetry switch…`),
`yard-start-at-login` (the yard's Config on Start at login, off, its yardr's
services not installed) and `yard-start-at-login-on` (that entry on, the
shot's yardr saying both services are installed),
`pages` (the Pages list, newest first, and its newest page beside it: two
versions, the current one's page with Open, its image and its file, and a
comment under them, the view taken as acting as the window's user),
`pages-crew` (the same window after a click on Chat, sent inside gpui
once the page has drawn),
`pages-held` (the same with the view taken as acting as another user, so that
Open stands disabled with its line), `pages-edge` (the same yard reached
through the stand-in edge, its shown page with a host, where Open goes, or
Open ↗ in the head where the page is drawn), `pages-links` (that page with
its outside links open: two, the second with no address to copy, over the form
that makes one) and `pages-link-form` (the same with none, the form alone); on a Mac whose WebKit is proved the current
version of the three is yd-hqz1's script test, drawn running in the pane's
web view, `pages-preedit` (that page with a text field as its current
version, on Linux where WPE is proved: the page holds the keys and an input
method's text in progress, `nǐhǎo`, stands in the field underlined, its
last syllable as the part selected), `pages-deck` (the `pages` page as a
deck, with Present beside Open, the engine posed on any system as a Mac's
whose WebKit is not proved), `pages-comment-on` (the `pages` page as a board
of three frames, the second chosen in Comment on, and the comments open on one
made on that frame in version 1, with the choice list open over the page),
`pages-checking` and
`pages-check-failed` (the `pages` page with the engine posed, on any system,
as Linux's while footplate checks its WPE build, and where the check could not
run until the computer restarts, its page with a host as in `pages-edge`: the
sentence over Open), `pages-reading` (the `pages` page asked for and not
answered: the turning mark beside `reading…`),
`stopped` (the head with a stopped
yard), `far` (a yard at an address, away), `settings` (the settings
on each of their sections: `settings` is this window, and
`settings-appearance`, `settings-yards`,
`settings-notifications` and `settings-voice` the
rest, with `settings-voice-list` the voice section on,
with a voice chosen and the list of voices open under its field, and
`settings-voice-microphone` the same with a microphone chosen among a
stand-in's and its list open),
`updates-current` (the settings on Updates, with the version that runs the
newest), `updates-available` (that section with a newer version out, and the
dot on the gear and beside Updates), `rail-update-dot` (the yardmaster's
conversation with that dot on the gear and the pointer on it, so that its
tooltip names the version),
`voice` (the yardmaster's conversation with a voice session standing in
it, against the fake yard and a stand-in for OpenAI's socket, with no
microphone or speaker opened: the composer's button saying Stop with
`listening` beside it, the session's minutes and what they cost at the
head's right, and the caption of what the person has said under the
head, two asks with a pause between them, which it holds together until
a request takes them), `voice-ready` and `voice-draft` (that conversation with voice on
and no session standing: the composer's button saying Voice, and saying
Send with a line typed in the composer),
`settings-yards-rename` (the yards with the far yard's rename form open
in its card), `reconnecting` (a running yard whose
server is then stopped, with a draft in the composer, its Send held),
`draft-over-edge` (the yardmaster's conversation with a screenshot of
about 3 MB on its draft, posed as a send leaves it that the edge would not
carry whole, to a yard from before the parts: the attachment pale in the
warning's frame, the reason in plain words under it and in the notice over
the composer, and the line holding what was typed; `SHOT_SIZE=624x800`
shoots it where the sentence wraps),
`welcome` (the first screen, with no yard made here: the account),
`welcome-make` (its form that makes an account), `welcome-make-taken` (that
form with its handle refused), `welcome-mailed` (the sign-in after a sign-up
at an edge that mails a link), `welcome-code` (the mailed code and a password),
`welcome-code-unsure` (the end's answer was lost, and the same code and
password will be sent again), `welcome-code-wrong`, `welcome-code-password`
and `welcome-code-ended` (that with a wrong code, a refused password and a
code that has ended),
`welcome-yard` (the next: where the yard runs), `welcome-connect` (the ways to a
yard that exists), `refusal` (the way there to a yard at an address, with a
pairing's http address refused under its fields), `undelivered` (the conversation with one of
a linked yard whose mail was refused over the hour), `answered` (the
ways to a yard with one's fields open after the yard answered, with the
line that esc opens it), `setup-login` (the first run's agents, with a device sign-in open under
its row: a note, the page's button and the code to type there, with "Copy"),
`setup-other` (the agents with a claude on PATH that is not Claude Code, what
it printed, and the claude fetched to `~/.local/bin` standing behind it),
`setup-agents` (the agents with none installed), `setup-agents-installed`
(the same with Claude Code and Codex installed and Claude Code signed in),
`setup-agents-gemini` (the same with Antigravity and Google's older gemini
installed, which has no row),
`setup-blocked` (the first run at the yard's start, beside that yard, whose
yardmaster waits at a prompt in its pane), `setup-linux` (the agents on a
Linux box with no password store: Copilot that cannot be used), `setup-copy`
(the step before, where yardr pins no file for herdr: its line of how to
install it by hand, with "Copy" beside it, pressed), `setup-making` (that step as
herdr is put here, in its row of where the yard runs), `hosted` (the ways to a
yard with the hosted way's fields open and filled), `signedout` (the away
screen of a hosted yard that is signed out: the edge no longer knows its
session), `away` (the away
screen of a yard at an address that no longer lets the device in,
with a way's fields open), `arrivals` (the
arrivals panel open on the arrivals row, with its tracks, chips,
a flow with two beads being worked and two waiting for a slot, and the quiet
depots folded), `departures` (the Arrivals board, the beads by when each is expected, open from its row, with its
banner), `arrival` (one
arrival's bead open from the panel, its body holding the whole-text
Markdown sample), `flow` (yardr's line open on
its flow), `line-stage-edit` (the editor opened from the context drawer's Stage tab on a line's flow, with a bullet of its stage file made two lines), `line-stage-review` (that editor at its review: the weight, the change line by line, and Save), `old-lines` (the Lines pane against a yard too old to
serve it, saying so in plain words), `grants` (the grants view open on
its row, with a read, an update and an `--as` grant, and a source's named
read call and update call), `pairing` (the Pair a phone pane open on
its row, with a pairing's QR, code and minutes left), `phone` ("Use it from
your phone", which that row opens while the yard is not connected), `edge-connect` (that pane as the connect
waits for the approval, with the code, its minutes and both keys), `pair-ask` (a
pairing run ask's card, with the door its approval crosses), `pair-qr`
(that approval's QR screen, with its QR, code, minutes and End),
`pair-ended` (its ended state), `secret` (an open card of a
secret ask, with the yard's lines of what its value reaches, posed
with a value typed and hidden), `secret-shown`
(that card where the yard marks the value no secret: typed and
shown), `secret-refused` (that card with the yard's refusal of
its answer), `secret-harness` (the card of a harness key's ask, with
no reach: its go-line is the harness's words, not a file's),
`secret-harness-empty` (that card with nothing typed: its field says
what it takes, naming the harness the key is of),
`code-card` (an open card of a harness's device sign-in: the page to sign
in on in its context, the code the yard holds drawn large under its
question with Copy beside it, and its one option, Done),
`code-card-address` (that card with a link's address of 85 characters in the
code's place, which wraps beside its Copy),
`switcher` (the yard's
menu open over four yards: adventuretime open, this machine, droplet
away, and plantime), `switcher-shut` (that
list, shut a second after
it drew as a click outside it shuts it: the scripts drive no pointer, so
the state asks the window for what the click asks), `switcher-member`
(that list over an own and a member hosted yard, the member marked with
its operator's handle), `member-pair` (the settings' yards, with a member
yard's pair this device form open, asking for the operator-opened QR from
the yard's own screen), `refs` (the conversation with the
yardmaster, naming an ask and two bead ids: the ask's chip with its
preview under the mail), `refs-default` (that conversation with the
ask taking its default where no one answers: the preview's head waits
on no one and the default's line stands under it), `inline-ask-run`
(a run card under the mail that names it), `inline-ask-weighty` (a
weighty pick with its follow-on and gate), `inline-ask-put` (a card at
its asking time between two letters that do not name it, then an answered
card between two of jo's own), `inline-ask-plain`
(the yardmaster's conversation naming a plain open option ask drawn
inline with its recommendation and default line), `inline-ask-pictures`
(an inline picture-tile ask under a letter), `inline-ask-several` (an
inline several-pick ask with checkboxes), `inline-ask-answered` (three
letters naming an answered, a taken-by-default and a taken-back ask
showing their states inline with no live pick), `inline-ask-folded` (a
six-option inline ask folded past four options behind a link into
Decide), `inline-ask-words` (the card of `decide-words` under a letter),
`decisions` (the decisions list with one
open ask and the 156-item history open: day groups and a folded
look-alike row, its first page of fifty and a row for the rest),
`decisions-filtered` (that history with `docs` in its filter),
`decisions-more` (that history with the list at its end, under the
page's last rows, where the more row is), `waiting` (the Decide list
with three beads parked for jo's move under the open ask, one of them open
on its card with the moves the yard offers), `waiting-end` (that card at its end, where the moves and
the line for their note are), `waiting-many` (one bead served ten plain
moves, open on its card at its end, folded behind the one control),
`waiting-many-open` (that card with the moves unfolded), `old-waiting` (the
Decide list on a yard whose yardr refuses the call by name, as one from before
the call was a stable one does: no section, and the words that the yard is too
old in its place, the open ask's card open), `lines-waiting`
(the same bead's Lines details, with the same moves under its body),
`lines-waiting-end` (those
details at their end, the move back picked and its note typed),
`lines-help` (the same details on a yard from before the call, which say who
moves the stage in one line), `lines-first-stage` (the details of a bead at its
flow's first stage, not in `Waiting`, with the moves `BeadMoves` serves under
its body), `lines-asked` (the details of a bead with an open ask put to the
viewer, showing the "Answer in Decide" button in place of the plain asks
words), `lines-panel` (the arrivals panel over that
yard with a second flow beside its default, holding a worked bead and a held
one, its head's picker on "All statuses" and its counts beside it, the
three parked beads "waiting on you"), `lines-panel-moving` and
`lines-panel-turn` (the same panel with "moving" or "your turn" picked, the
flows without such a bead gone), `lines-departures` (that yard's board with its banner, counting
the same), `lines-siding` (that yard's default flow open from its tree: its
list grouped by stage, the siding's head saying its one waiting bead against
its fold, `1 · people · 1 of 4 to fold`), `lines-arrivals` (the arrivals
pane over the rich yard: the depot tree with its nested flows, the head's
stats, each moving flow a track of stations with its beads' chips, the quiet
flows as one line each), `lines-lamps` (the same yard with footplate open
in the tree, two beads worked in default and another person's turn in
contributors.pr),
`lines-flow` (yardr's default flow open from that tree: its list grouped by
stage, the empty stages folded), `lines-bead` (a bead of that list expanded
beside it from its sidebar, a session at work on it, with Close and Edit in its
foot), `lines-bead-edit` (its text in the editor with a change typed),
`lines-bead-review` (that change at its review, which names the session),
`lines-bead-reading` (that bead's sidebar while the yard has not answered for
it: the turning mark beside `Reading the bead.`),
`lines-folded` (that list with the backlog's
group folded to its head: its count and words stay, its chevron turns right,
and the stages after it stand where its rows were),
`lines-tree` (the tree as mckean's yard stood on 20 Dec 2026, for
footplate-8khq: yardr open on contributors.pr, design.design with 17 in
its backlog, three flows with nothing in them, yardr.dev next with one
bead on jo, No flow and Quiet depots; shot at `SHOT_SIZE=624x800`),
`lines-view-refused` (Stops on yardr's default flow with the Linux user
namespace refusal), `settings-view-refused` (the same refusal under Stops in
Settings → Plugins). Both shots use the embedded Stops fixture and simulate
the refusal before the worker can launch a renderer. They work on Linux
and macOS without bubblewrap or a catalog fetch.
In Settings → Plugins, `settings-catalog-missing` shows a 404 for
`catalog.json` and `settings-catalog-down` shows a refused connection.
Both simulate the failure without fetching the catalog.

`lines-board` (footplate's
board over its pull-request flow: one bead past triage, two terminals, two landings under
merged alone), `lines-context` (that pane with a stage's
context drawer open on footplate's default flow at new, over the pane),
`lines-overview` (the arrivals pane over that yard with nothing open over it:
three depots with their flows as tracks, and the quiet depots folded),
`lines-served` (that pane with the drawer's Group tab open on yardr's
default flow at new, its serving picker open with a group marked),
`build-rest` (yardr's default flow open from that tree in Build: its line of
five stages as a track of discs and the way back from review to new, with
the yardmaster's
conversation in the list's column; `SHOT_SIZE=624x418` shoots it without the
column, which the floor has no room for), `build-depots` (that pane with
Build's depot picker list open under its field), `build-twelve` (that pane
with a line of twelve stages, whose runs the pane has no room for folded
into two stops, a way on from approved to decide, and the same other
flows; `SHOT_SIZE=624x418` shoots either at the window's floor),
`build-agent` (that five-stage line with review picked, which agents work:
its panel under the track, its stage file folded at eight of its twelve
lines and the reviewers' prompt beside it), `build-agent-edit` (that panel's
stage file open in the editor, in the place of the pane, with a bullet put in;
`SHOT_SIZE=624x418` shoots either of the two at the floor), `build-agent-draft`
(that editor closed: the panel again, with the draft's card over the stage
file),
`build-command` (the same line with merged picked, which a script works: its
command whole), `build-command-edit` (that script's Edit pressed, with the
kit's `scripts/land` typed in the field in the panel) and `build-command-proposed`
(that command proposed: the disc and the read marked `proposed`, the head with
`1 change`, Undo and Save), `build-person` (approved picked, which a person
works: its members and its stage file with its `## Ask`), `build-person-none`
(that panel where the stage's group has no members), `build-hover` (the
five-stage line with the "+" after review held in the fill the pointer gives it,
since a shot has no pointer), `build-added` (a stage, `security`, added there:
dashed and proposed, with no moves, the head with `1 change`),
`build-prompt-edit` (review picked, the reviewers' prompt in the editor with the
kit's line typed in it), `build-prompt-review` (that editor with Save… pressed:
the change line by line, the prompt's weight and Confirm save),
`build-repo-review` (the default flow as the depot's repository holds it,
review picked, its stage file edited, at the review), `build-repo-saved` (that
change saved in the yard, with what is in force under the file), `build-gap`
(the default flow in the yard, with another in the repository: the head says
that they differ, with its two buttons), `build-gap-alone` (the design flow,
which only the yard has), `build-gap-apply` (the files that differ, under
Apply mine to the repository), `build-gap-file` (the first of them open, the
flow file with the yard's stages under the repository's comments),
`build-gap-take` (what Take the repository's changes, before it is pressed),
`build-command-card` (the script's command proposed as `scripts/land` and Save
pressed), `build-role` (review picked: its role, its `max`, which is the
depot's own, its `pace` and its rule for some beads), `build-flow-review` (a
stage added with its text and another's `max` changed, at the review: what
changes, the depots that follow the flow too, and Save), `build-flow-saved`
(that saved: what is in force under the line's name), `build-flow-refused`
(that save refused as stale, with the changes kept), `build-plus-types`
(the "+" after review pressed: its four type tiles), `build-plus-ready` (AI
picked: "Write a new one" over the ready stages of two lines),
`build-plus-pick` (the first ready stage picked: its name, its first outcome
led to approved, and the line's group chosen as a new group), `build-typed`
(the design flow, a flow of a bead type, open in Build: the "+" after each of
its four stages, as the default's has them) and `build-typed-added` (a stage,
`brand`, added there after `critique`: dashed and proposed, the head with
`1 change`),
`crew-context` (the yardmaster's conversation with the member's context
drawer open on its Role tab, over the pane), `crew-prime` (that drawer on its
Prime tab: the yard's Prime answer as four numbered items, the memories
three of seven titles, and one of two depots with its rules),
`keys` (the cheatsheet open over an open card),
`about` (the About card open over the yardmaster's conversation,
naming footplate's version and the yardr's, with its path), `about-missing`
(that card with no yardr on the machine), `feedback` (the Feedback form open over
the yardmaster's conversation, with a message typed, against a capture of
this machine's that stands in for PostHog), `search` (the search box open over
the yardmaster's conversation, with "notes" typed and beads, a depot, a line
and a crew member found), `search-done` (that box with a done bead's row
picked), `search-none` (that box with nothing found and the
row that looks inside beads), `search-old` (that box over a yard from before
the call), `agents` (the yardmaster's
conversation with the rail as an operator's window has it, the dot
on the yard's chip, since the yard says Claude
Code's sign-in was lost and Codex's 5h window used up; `SHOT_SIZE=624x418`
shoots it at the window's floor), `agents-pane` (that window with the
yard's Config open in place of the list and the conversation, the open yard's
head over its list, on its
"Providers" entry, before the yard's status is read: a band for each provider
that a group or crew member burns, named by its maker, with each kind's chip
and its uses, and the kinds not in use on a line),
`agents-providers` (the "Providers" entry as this yard runs its providers,
with the yard's groups and routes read as well, so that the list counts them:
five providers in use, the sign-in and the window that need you red in
their bands and counted in the head's red pill),
`agents-groups` (the same view on its "Agent groups" entry, on the eleven
agent groups of yardr-design's held frame (direction 3,
`3-track-plan-groups.png`) in its order, and the yardmaster under Crew: each
band with its harness, account, model and prompt, its ⋯ and its switch, four paused with quiet words and the switch off,
the head's `● 7  ○ 4` and the key hint bar at the foot; `SHOT_SIZE=624x800`
shoots it with the fields wrapped), `agents-groups-menu` (that page with
reviewers' ⋯ menu open over the band under it: Edit… `⏎` and Copy command
`⌘C`), `agents-groups-failed` (that page with kimi-builders' resume
refused: its lamp and edge red and the popover at its switch, `kimi-builders
went back to paused`, the yard's `Kimi is not signed in on this machine.` and
`Sign in to Kimi…`; shoot both at `SHOT_SIZE=1200x800` beside the frame),
`agents-groups-edit` (that page with builders' Edit panel open under its band,
its model changed from `claude-sonnet-5-5` to `claude-opus-5-5`, the foot
showing the change as before → after with the weight line, Cancel and Save, and
its account to read, `the yard's own`),
`agents-groups-edit-model` (that panel with its Model's list open, floating
over the panel's lower lines and foot, which stand where they stood),
`agents-groups-edit-list` (the same at a yard that keeps lists of models: they
stand by name), `agents-groups-edit-other` (that panel with the id of a model
that no list names typed in its field, and the change in the foot),
`agents-groups-edit-offers` (copilot-builders' Edit panel, nothing changed, its
Model's list open: Copilot's agent lists no models, so the list is the two its
harness file offers, under the default and the group's own),
`agents-routing` (the same view on its "Routing" entry: the stages of the
yard's default routes under the entry in the list column, `new`, `review`,
`draft` and `review-security`, each with its count, and the page of `new`,
each route a numbered band with its links left to right, from a yard that
says nothing of now, so no lamp, no state line and no answer in the head; the
route of the depot `web`'s own, the two to a person's group or a script
alone and the two seats' are not drawn), `agents-routing-new`
(yardr-design's held Routing frame, 585f's `6-held-routing.png`: stage new's
ten routes with what the yard says each link would do now, the label routes held on the machine's load at 82%,
the difficulty routes on Claude's Weekly window, the head's `a plain task:
waits`, and the third band's ⋯ menu open; a lamp on each stage of the column;
shoot it at `SHOT_SIZE=1200x800` beside the frame), `agents-routing-edit`
(that page with the seventh band's Edit links… panel open under its ⋯, its
three links as read with their conditions, `wait` at the end, `+ else`,
Cancel and Save), `agents-routing-edit-pick` (that panel with its first
group picker's list open; `SHOT_SIZE=960x480` shoots it flipping inside a
short window), `agents-routing-delete` (that page with the seventh band's
Delete route… popover at its ⋯; shoot both at `SHOT_SIZE=1200x800` in dark
beside the frame, which draws neither, so that the bands around them are
checked),
`agents-windows` (the "Providers" entry with the yard's status,
nothing needing the person: each provider's plan, age and usage windows in
its band on one line, with their target ticks, Moonshot's failed answer, and no
source reading Muse Code; the design's state 1), `agents-needs` (that entry
with Claude Code's sign-in lost in crew shaper's session and Codex's 5h window
used up, each in its provider's band, its lamp red, and counted in the head's
red pill; the design's state 2, and at `SHOT_SIZE=624x800` its state 4,
each band wrapped), `agents-models-unknown` and `agents-models-earlier`
(Claude Code signed in and under pace, its model list timed out. The first
shows the warning under Anthropic and the name's tooltip. The second
shows the Harness tooltip with the earlier list and why the yard kept it),
`agents-ledger` (that entry as this yard stood on
2 Dec 2026: Anthropic read under the machine's login and a group's own, each
named in words before its windows, OpenAI under one, Moonshot's answer telling
of no limit, and Google's Antigravity, which no source reads, its fourteen
models listed behind its chip's pointer),
`agents-fresh` (the view for a yard that runs nothing: on "Providers", Claude
Code installed and not signed in, with its Sign in, and Codex not installed,
with its Install, under "Not in use"; the kinds the yard cannot bring in on the
line under the bands; the yard has no group and no route, which the other two
entries say in a line each), `agents-unstaged` (Anthropic in use, and Codex
installed and signed in with no group a route names: `no stage uses it yet`,
in quiet words, and Kimi signed in with its one group paused, which says
nothing of it; `agents-needs` shows `Sign in again` in Anthropic's band),
`agents-menu` (Anthropic in use, and OpenAI's Codex signed in with both its
groups paused, its band's menu open over the page with Remove sign-in…;
`SHOT_SIZE=624x800` shoots it wrapped), `agents-providers-menu`,
`agents-providers-refused` and `agents-providers-remove` (the six providers of
yardr-design's held Providers frame, 585f's `6-held.png`, with Claude over its
pace and Kimi and Muse off: Muse's ⋯ menu open; Codex's off refused, its
popover at the switch in the yard's words for a group removed since; and
Kimi's Remove sign-in… popover; shoot them at `SHOT_SIZE=1200x800` beside the
frame),
`agents-accounts`, `agents-accounts-states`, `agents-accounts-new` and
`agents-accounts-none` (the Providers entry by account, as yardr-design's frames
`providers`, `states`, `new` and `none` of `directions/7-accounts.html` have it:
a full yard with the first account's ⋯ menu open, the states without windows
with a lost sign-in of an env file, a new yard with one account, and one with
none; shoot them at `SHOT_SIZE=1200x800` beside the frames and at
`SHOT_SIZE=624x418`; the entry's other states above are of a yard that tells no
accounts),
`agents-harnesses`, `agents-harnesses-remove` and `agents-harnesses-new` (the
Harnesses entry as yardr-design's frames `harnesses`, `remove` and
`harnesses-new` of `directions/7-accounts.html` have it: Claude Code's two
lists open with Codex's ⋯ menu, Codex's Remove sign-in… popover, and a new
yard; shoot them at `SHOT_SIZE=1200x800` beside the frames, and the last at
`SHOT_SIZE=624x418` too),
`reactions` (the conversation with
the parties' reactions under three mails), `reactions-hover` (that
conversation with the row of actions under one mail: Copy, the thumb up
and down, its time), `reactions-zoom`
(that row with the pointer on a thumb), `letters` (a long letter of the
person's and a short one), `letters-working` and `letters-blocked` (that
conversation with the yardmaster at work and blocked, as the line at its
foot says; working includes elapsed seconds and what the yardmaster did
last), `letters-working-cut` (the same with an act too long for the line), `letters-pictures` (letters
with one picture, three of mixed shapes and seven; shoot it at
`SHOT_SIZE=960x1100`), `letters-picture-failed` (the same, with one picture
unavailable), `letters-sent` (that
conversation as the window sends two letters itself, five seconds in and a
second and a half later, for a film of their motion), `reply` (the conversation
with replies among its mails, each quoting the mail it answers where
that is not the one just above), `replying` (that conversation with the
pointer on its last letter, whose row of actions shows Reply, and the line
over the box naming that letter), `notice` (the
conversation with the notice a flows view that did not answer
leaves under the mail), `drawer` (the conversation with the
bead its chip names open in the drawer beside it, on its Activity tab,
a picture on its newest note), `delivery`
(the yard row open on a hook delivery whose photo the yard holds,
with a document it did not take under the photo), `screen`
(the yardmaster's screen open in the window's main area, as its Screen
control opens it, read every two seconds), `screen-live` (the same followed on
the yard's stream, with Type in its head), `screen-typing` (that one while
its keys go to the pane), `screen-typing-refused` (that one after a key the
yard did not type), `screen-hosted` (that pane on a hosted
yard from before it served the screen down the link from its
edge, which refuses the read as such, saying the screen is read
on the yard's machine, with no Screen offered), `screen-refused`
(that pane on a yard that refuses the read in many words, which wrap
inside it), `screen-stopped` (that pane on a session that ended after
the first read: its last lines, with "Not updating" in the head, which
comes two seconds after the window opens) and `screen-wide` (that pane
on a pane of 200 columns, wider than the window, scrolled to the end of
its lines).
With no state the first
screen is shot, as
above. A state is a debug build's alone: the
binary reads it from `FOOTPLATE_SHOT`, and a release build does not read
that variable.

To add one, serve it in `src/shot.rs`: name it in `STATES` and put its
answers in a function of their own, called from its arm in `populate_state`
(written out in that function, every arm's values take room in the one frame,
and in time a test's stack overflows), or give it a canned answer where no
yard listens. Cover it in that file's test, say here what it shows (the test
fails on a state with no words here, and nothing else lists them), and shoot
it: the picture is the proof. The shot scripts read the names from `STATES`
(`scripts/shot-states.sh`), so they need no edit. One that writes its own
settings file goes in `OWN_SETTINGS` and `own_settings` there as well, and
the scripts write it none.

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
otherwise 1 or WebKit's abort (134). The Pages pane says what a failed check
failed of (`check_fault`): a library the system does not have, by its name,
where the output says so; the sandbox, where WebKit aborted; and otherwise
only that WebKit stopped. It can be run by hand the same way, and says why it
failed on stderr:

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
namespace of its own (`src/netns.rs`): the namespace's own loopback device is
the default route of IPv4 and IPv6, and a packet socket on it counts every
packet bound off the machine as it goes out (but the kernel's own router
solicitations to `ff02::/16`; those to the namespace's own addresses are the
listeners' to count), so no device is made and no kernel module needed for
one. Packet sockets are the kernel's: Arch, Manjaro, Debian, Kali and openSUSE
Tumbleweed have them in their default state, openSUSE as a module, which it
can lose to an update until it restarts. A packet the socket lost for want of
room fails the run (`the sink lost 12 packets, so its count is not whole`), as
does a count of them that cannot be read. `resolv.conf` names `127.0.0.1`,
where footplate answers and counts every lookup, `nsswitch.conf` resolves a
host by `files dns` alone (no `resolve`, `mdns` or `myhostname`, which answer
outside it; the folders of systemd-resolved's, avahi's and nscd's sockets
are hidden as well), and `HOME`, `XDG_DOWNLOAD_DIR` and the rest point into a
temporary folder. Each counter hears a control of the run's own first, the
sink a TCP attempt to `192.0.2.1` and `2001:db8::1`.

Then comes the layout check, `footplate --page-layout`, in a child: it asks
the installed library itself whether footplate's copies of its structs fit,
so it needs no compiler and no headers. It registers a subclass of each of the
four WPE types footplate subclasses, with a recorder in every slot, calls
WPE's own public functions, and holds each of the 11 slots footplate fills to
the one that was reached: the copy's, once, with the arguments given. GLib's
structs it asks of GLib: the sizes through `g_type_query`, `GTypeInfo` and
`GTypeQuery` by a type registered and read back, `GObjectClass.constructed` by
an object made, `GError` by an error GLib wrote. It prints a line for each
thing asked and says its failing line last (`this WPE calls
WPEViewClass.render_buffer otherwise than footplate's copy has it`); a child
that crashes fails the proof by its signal, and one that asked nothing is no
pass. A slot footplate fills and does not ask for fails a unit test. It does
not see the type a function answers with. It can be run by itself, on any
system with WPE WebKit 2.54.

The proof draws the same fixture in the WPE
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
(`PAGE_CAGE_IMAGE` names another) with bubblewrap's profile, and copies the
shot out; that proves sid's aarch64 build. An
x86_64 build is proved by the `page-cage` job of `.github/workflows/linux.yml`,
in a container of the image asked, Arch's by default:

    gh workflow run linux.yml --ref <branch> -f page_cage=archlinux:latest

It keeps the output and the shot as the run's `page-cage-linux` artifact.
`FOOTPLATE_PAGE_CAGE_BREAK` (the job's `page_cage_breaks`), a debug build's
alone, takes belts off to show the proof failing without them: `proxy` (the lookups and packets reach
the resolver and the sink), `route` (the sink's control is not heard), `drop`
(the sink's buffer is too small for a burst sent before it is read, and the
run fails on the packets lost), `layout` (the layout check has footplate's
`render_buffer` and `set_cursor_from_name` changed over, and names the slot),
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
  starts, the bundle's icns from 64 pixels up, and the picture the window
  shows of itself (the About card and the away screen) on every system.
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

| File | Holds |
|---|---|
| `src/api.rs` | the client: the calls, the stream, their JSON, by the socket or at an address over TCP and TLS; a pairing code redeemed, a Kratos account signed in at a hosted edge, the legacy member-pairing request kept for API tests; a file read from a site, and a JSON post to one, that is no yard |
| `src/feedback.rs` | what the Feedback form sends, and where: one survey answer to yardr's PostHog (EU), made as plain functions (the payload, a fresh id for each send, the words of a refusal) and sent by `api::post_json`; the write key and the survey's id are two constants, and with either empty there is no project to offer |
| `src/fetch.rs` | the yardr on this machine, as plain functions over a `Machine`: found in order by whole path, the one an older footplate kept moved, the installer fetched from yardr.dev and run; what `yardr doctor` names for a Mac or a Linux box, fetched and checked by checksum; and the yardr asked its version for the About card |
| `src/setup.rs` | the first run as yardr's commands, with no window: each run with its arguments and its JSON read, the PATH made from doctor's data, a login led by what yardr prints |
| `src/yard.rs` | which yard is opened, as plain functions: the environment's one yard or the open one of the settings, each yard's token file and its mode, a hosted yard's session file beside it |
| `src/session.rs` | following a yard on a thread, one for each yard of the settings: who the window is for, the state it starts from, trying again, or not when the device is not let in |
| `src/model.rs` | what the window shows, as plain functions: the rows, the open conversation, unread and what is acknowledged |
| `src/draft.rs` | what is not sent yet, as plain functions: for each yard each conversation's attachments and text, what is refused and why |
| `src/film.rs` | a film decoded with the system's ffmpeg and ffprobe, as child processes: which programs, their arguments, what the probe says, which frame shows at a place in the sound and what is late, as plain functions; then the player over the two children, its temporary file and its speaker |
| `src/window/film.rs` | that film in the window: its box, the bar, the layer that fills the window, and the line where the system's player has it |
| `src/save.rs` | where a picture is saved and under what name, as plain functions: the Downloads folder, the file's name held to the yard's rule for names (and, on Windows, to what Windows keeps a file under: no device's name, colon or `< > " \| ? *`), and the write, which never overwrites a file or follows a link and numbers a name that is taken |
| `src/window.rs` | the window: draws the model and the draft, and makes the calls they ask for |
| `src/window/welcome.rs` | what a computer with no yard opens on, a question a screen: the account, where the yard runs, and the ways to a yard that exists |
| `src/window/firstrun.rs` | "Make a yard here": the steps of the first run, from getting the computer ready to the yard's start |
| `src/window/edge.rs` | "Use it from your phone", which Pair a phone opens on a yard with no edge: connecting the yard to its edge, the phone's app and the pairing |
| `src/window/feedback.rs` | the Feedback form over the window: its entry at the rail's foot, its fields, and the send, off the window's thread |
| `src/window/search.rs` | the search box over the window: when the yard is asked, what stands in the box, and where each thing found opens |
| `src/window/agents.rs` | the operator's pages in the yard's Config (the Agents view of the code): Providers, Agent groups and Routing, their shared bands and menus, the group limit switch and route edits |
| `src/window/yard.rs` | the yard's Config: its head, listing rule and entry choice, and the Connection pages moved from Settings: the open yard's web view and run base, kept in this machine's settings |
| `src/window/providers.rs` | the Providers page of the Agents view, read, with a row's steps asked of the yard: drawn from what the yard's `Providers` call says of its harness kinds, who runs each with the provider it burns, and the models its agent lists, and from what its `ProviderStatus` call says of each provider's plan and usage windows, its paused groups and its lost sign-ins, as plain functions and the bands that draw them |
| `src/select.rs` | a message's text, drawn as its blocks, and the selection the mouse makes in it |
| `src/markdown.rs` | the light Markdown a text is drawn with, as plain functions: fenced and inline code, lists one level deep, headings to the third, bold and italic; the rest stays as written |
| `src/taskbar.rs` | Linux: the desktop entry and the window's icon, for a taskbar |
| `src/shown.rs` | Linux: whether the window shows, for a voice session that does not go on under one that shows nothing: the rule as plain functions, then the X server's word on a connection of its own |
| `src/dock.rs` | macOS: the number on the dock's icon, of what waits |
| `src/titlebar.rs` | the window's title bar: its options for each platform, its measures (the band's height, where the traffic lights end, where a head may begin), and on macOS, where the content reaches up into it, the drag and the double-click on the window's top strip, as plain functions; then AppKit's move of the window, which gpui has no call for |
| `src/tray.rs` | the item in the Mac's menu bar and in a Linux desktop's tray: what it says and what its icon shows as plain functions, and its menu of the yards |
| `src/webview.rs` | macOS and Windows: a kept page in WKWebView or WebView2 held to the page cage: the cage, the scheme's answer, the navigation rule, the one-second hold, the proved WebKit builds and WebView2 runtimes, and WebView2's arguments and pieces as plain functions; then each web view at a rectangle over gpui's window: on a Mac its scheme handler, delegates, rule list and dead proxy, on Windows its InPrivate controller, answered requests, event handlers and dead proxy |
| `src/wpe.rs` | Linux: the system's WPE WebKit, opened at run time by `dlopen`: what it is (version, WPEPlatform, the build's hash) and the page thread that paints a kept page into memory under the page cage through a display, view and toplevel of footplate's own, frames out as bytes; `--page-check`, run as a child (`run_child`) before WebKit starts in footplate's own process; the rules (the frame's copy, the policy decision, where the rules compile, the hash) as plain functions |
| `src/cage_proof.rs` | debug builds: the page cage's proof, the fixture drawn in the web view and every lookup, connection and datagram counted, and the verdict; on macOS and Windows in a gpui window (scripts/test-page-cage.sh) |
| `src/cage_proof/linux.rs` | Linux, debug builds: the proof in WPE with no window, in a namespace of its own, with its resolver, folders and breaks (scripts/test-page-cage-linux.sh) |
| `src/netns.rs` | Linux: the namespace the proof runs in, its sink on loopback counting each packet by where it was bound, and those it lost |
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
