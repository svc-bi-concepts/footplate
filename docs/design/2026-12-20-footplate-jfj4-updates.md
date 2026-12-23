# footplate updates itself from its signed releases: Settings, Updates

Design footplate-jfj4, proposed 2026-12-20. A proposal as it was decided on, not a description of what the code does today; the decision is on the bead.

Design for bead footplate-jfj4 (flow `design.design`, stage `draft`), for the wish footplate-2b09, which tracks GitHub issue footplate#10 and stays open as the work item. footplate is yardr's native window, written in Rust on gpui. A release is one version of footplate as the release flow publishes it: an archive for each system, a `checksums.txt` listing each archive's SHA-256 sum, and `checksums.txt.minisig`, a minisign signature of that list by the release key. minisign is a small signing tool whose public key is a one-line string. yardr.dev is yardr's site, and it serves each release beside a `latest.json` that names the newest. A managed install is one footplate may replace with a newer release; an unmanaged install is one something else put there (cargo, a package manager, a build in a checkout), which footplate never replaces.

The sketches in this document are in `2026-12-20-footplate-jfj4-updates/`, each in light and dark, drawn from yardr-design's tokens and its footplate-window kit. `mock.html` there draws any frame at 1280 by 800 (`mock.html?f=available&t=dark`). The versions, sizes, times and release notes in them are made up. The words of the controls are the ones proposed here.

Nothing in this design, and nothing done to write it, installs, replaces or publishes anything on any real machine. mckean's words: "This is a request for the feature, not approval to change my installation or publish anything."

## 1. The question

mckean, by mail on 20 December 2026 (mail 385605, kept as note 43834 on footplate-2b09): "I want updating footplate itself to be as easy as updating a plugin. Please design Settings → Updates below Plugins, with installed and available versions, release notes, Check for updates, Download and restart, and Later. Show a small orange dot on Settings when a newer release is available. Check on start and daily by default, with an off switch. Make background auto-download optional and off by default. Let me choose when to restart and preserve my windows, selected yard and work. Reuse the release signing infrastructure. Verify the signed checksums and matching package before installing, protect against downgrades and recover to the previous working version if the new one fails to launch. Include Linux and macOS from the start and account for Windows in the design. Respect package managers and developer builds. I use a Cargo install on Linux, so include an explicit way to switch to managed releases, never silently replace that build. Please cover failed updates, recovery and non-managed installs in review and testing."

The issue that started it says he runs 0.10.0 from `/Applications/Footplate.app` on his Mac, found no way to learn that a newer release exists, and asks that footplate install one "verified the same way as `yardr upgrade`". The bead puts eight points to settle, each with one answer: discovery and trust, when it checks, where the release notes come from, the swap and restart on each system, recovery, the installs footplate does not manage, where it shows, and how it is tested.

## 2. What exists today

### 2.1 Releases and what yardr.dev serves

`scripts/release-stage` is the release flow's script (docs/building.md, "Releases"). Its `build` step builds every archive, tags the version and makes the GitHub release with the release bead's body as its notes (`gh release create … --notes-file`, around line 298). The person who holds the key signs `checksums.txt` by hand with minisign and uploads `checksums.txt.minisig`. Its `verify` step downloads the release, checks the signature against the release key, checks every archive's sum against `checksums.txt`, and on a Mac checks each app and disk image with `xcrun stapler validate` and `spctl -a -vv -t exec` (or `-t open` for an image), requiring spctl to name `source=Notarized Developer ID` (lines 340 to 475). Its `publish` step files a yardr.dev bead that runs yardr.dev's `scripts/sync-release`.

`sync-release` (in the yardr.dev repository) copies the files into `public/releases/footplate/v<version>/`, checks each against `checksums.txt`, and writes `public/releases/footplate/latest.json`. As it stands for v0.12.0, latest.json holds `version` (`"v0.12.0"`), `date`, `checksums` and `signature` (paths under `/releases/footplate/v0.12.0/`), `targets` for `darwin_arm64` and `darwin_amd64` (a `.zip` holding `Footplate.app`), `linux_arm64` and `linux_amd64` (a `.tar.gz`) and `windows_amd64` (a `.zip`), each with `path`, `size` and `sha256`, and `images` for the two Mac disk images. It carries no release notes.

The Linux archives are larger than the 25 MiB a file Cloudflare serves, so yardr.dev does not hold them: `public/_redirects` sends each one's path on to the GitHub release with a 302. The Linux archive holds seven files: `footplate`, `footplate.desktop`, `footplate.png`, `footplate.policy`, `README.md`, `LICENSE` and `NOTICE` (`scripts/release.sh`, line 479). The Mac zip holds `Footplate.app`, whose `Info.plist` names `CFBundleIdentifier` `dev.yardr.footplate` and `CFBundleShortVersionString` the version (`scripts/bundle-mac.sh`). The Windows zip holds `footplate.exe`, `README.md`, `LICENSE` and `NOTICE`, and the exe carries no Authenticode signature.

### 2.2 Verification already in footplate

`src/plugins.rs` checks Lines views, which are signed the same way. `RELEASE` (line 19) is the public half of the release key, `RWSzUPGBbv7MDqH+nnbNmYdOm20UTkuk7eC5e6XuVtYRwZtaEZRlV/WB`, the same key yardr's releases use. `key()` (line 27) answers `FOOTPLATE_DEMO_PLUGIN_KEY` instead, in a debug build compiled with that variable set (`option_env!`), and `get()` then reads the catalog from a `catalog` folder beside the binary instead of the site. `verify()` (line 191) does two things at once: it checks a minisign signature with the `minisign-verify` crate (pinned at 0.3.2 in `Cargo.toml`), and it parses and checks the catalog.

`src/fetch.rs` has the rest. `SITE` is `https://yardr.dev`. `get()` (line 673) reads one file from one site over TLS and takes any answer that is not 200, a redirect among them, as a refusal. `sha256()` (line 691) is the sum in small hex. `member()` (line 704) takes one file out of a gzipped tar held in memory, size-capped, and refuses an archive that holds any other name. `keep()` (line 810) writes a file beside its place and moves it there. `program_with_progress()` (line 908) fetches what `yardr doctor` names: it reads the file with `api::download`, then holds it to the size and sum yardr wrote down before keeping it.

`api::download` (`src/api.rs`, line 4537) is the reader for a file from a maker's address. It follows up to five redirects (`HOPS`), only to `https://`, reads at most the bytes it is given, and gives up after 30 minutes (`DOWNLOAD_LONGEST`). Whatever it reads is trusted for nothing until the caller checks it.

`src/view_install.rs` has the Mac's two calls for installing a signed bundle. `mac::check_code` (line 197) creates a static code object for the bundle (`SecStaticCodeCreateWithPath`) and checks it with `SecStaticCodeCheckValidity` against a requirement string. `requirement()` (line 123) asks for Apple's Developer ID anchor and mckean's team, `TEAM` (`BEV9284CFF`, line 25). `exchange()` (line 289) swaps two paths in one call with `renamex_np(…, RENAME_SWAP)`.

### 2.3 yardr's own rule

`internal/cli/upgrade_release.go` in yardr (its top comment and `upgradeFetchRelease`) is `yardr upgrade` on a machine with no checkout. It treats latest.json as discovery only. It checks the signature of `checksums.txt` before it downloads the archive, so a release that is not signed costs no download. It makes the archive's name from the version, `yardr_<version>_<target>.tar.gz`, and refuses a latest.json whose path names another file, so that the version latest.json claims is the version that was signed. It takes the archive's sum from the signed `checksums.txt` and never from latest.json. It refuses a release older than the one running and does nothing for the same one. Its comment says it follows footplate's fetch.

### 2.4 Settings, the rail and the About card

`Section` in `src/settings.rs` (line 287 on) has six sections in its side list: This window, Appearance, Notifications, Yards, Voice and Plugins. A file naming a section that does not exist opens the first (`From<String> for Section`, held by the test `a_file_naming_a_section_that_is_gone_opens_the_first_and_reads_on`). Plugins' rows are `plugin_settings` in `src/window/plugin_settings.rs`: a title, the line "Signed by yardr", the kit's small outline Buttons "Check for updates" and "Install from file…", a busy line ("Checking for updates…", "Verifying and installing…"), a refusal line in the warn colour, and Installed and Available headings with an Update button for a view whose newer version the catalog lists. The work runs on gpui's background executor and comes back to the view.

The rail's foot, top to bottom, is Feedback (where a build offers it), Pages, Yard and the gear with its label Settings (`Footplate::rail` in `src/window/chrome.rs`, around line 7450). The gear's tooltip is `Settings (cmd+,)`. The Yard tile carries a 6-pixel dot in the accent where Providers needs the person (`RAIL_DOT`, `src/window/metrics.rs`, line 152; drawn in `agents_tile`, `src/window/agents.rs`). The gear carries nothing today.

The About card (`about_dialog`, `src/window/chrome.rs`, line 7189) shows footplate's version, `CARGO_PKG_VERSION`, and the version of the yardr on this machine.

### 2.5 What a restart keeps today

`settings.json` (`Settings` in `src/settings.rs`) keeps the list of yards, the one that was open (`open`), the mode open in each yard (`modes`), what was seen in Decide and Timetable, the open settings section, and every setting. A new process opens the same yard in the same mode.

It does not keep the drafts. `src/draft.rs` holds each conversation's typed text and attachments in memory and writes nothing to disk, so a restart today loses them. It does not keep which conversation was open, the window's size and place (`src/main.rs` opens the window centred, line 370), an open editor's text, Build's proposed changes (`model::Change`, "kept through a yard lost and found and nowhere else"), or a voice session. The bead's note that the window "already restores its windows, yard and drafts" holds for the yard and its mode only.

footplate takes no lock against a second copy of itself, so two processes can run at once.

### 2.6 Where footplate is installed

| System | How | Where the binary is |
| --- | --- | --- |
| macOS | the dmg or the zip, dragged to Applications | `/Applications/Footplate.app` or `~/Applications/Footplate.app` |
| Linux | the tar.gz, by README.md's steps | `~/.local/bin/footplate` |
| Linux | the AUR's `footplate-bin` or `footplate-git` (`packaging/arch/`) | `/usr/bin/footplate`, owned by pacman |
| Linux | `cargo install` (mckean's own machine) | `~/.cargo/bin/footplate`, listed in `~/.cargo/.crates2.json` |
| Windows | the zip, extracted anywhere | wherever the person put `footplate.exe` |
| any | `cargo build` in a checkout | `<checkout>/target/debug/footplate` or `target/release/footplate` |

A Mac app opened from a quarantined download outside Applications runs from a read-only copy under `/private/var/folders/…/AppTranslocation/`, which macOS makes and removes.

## 3. The proposal

The smallest version is a seventh Settings section, Updates, drawn the way Plugins is, over one new module that does what `yardr upgrade` does with the pieces footplate already has. The minisign check, the release key and the Mac's code check move into that module, so Plugins and Updates share one verifier. What is new: the section, the dot on the gear, a reader for one file out of a tar of several, a handoff file that carries the drafts and the open conversation across a restart, and a restart in which the old process waits for the new one to draw its window and puts itself back if it does not. One file is new on yardr.dev, the release notes.

### 3.1 Discovery and trust (point 1)

A check and an install go in this order, and any refusal stops it with nothing kept:

1. Read `/releases/footplate/latest.json` from yardr.dev with `fetch::get` (one host, TLS, no redirects), at most 64 KiB. It is discovery only: it says which version is newest and where its files are, and nothing in it is trusted for what it says.
2. Parse `version` as `v<major>.<minor>.<patch>` and compare it with `env!("CARGO_PKG_VERSION")` using the `semver` crate, as `Manifest::newer_than` does. Equal is "This is the newest version", and nothing more is fetched. Older is refused with "yardr.dev names 0.9.0, older than this footplate (0.10.0): nothing was installed". There is no downgrade and no reinstall of the same version. A check ends here: steps 3 to 7 run when the person presses Download and restart, or when Download in the background is on.
3. Make the archive's name from the version and this system, as yardr does: `Footplate_<v>_darwin_<arch>.zip`, `footplate_<v>_linux_<arch>.tar.gz` or `footplate_<v>_windows_amd64.zip`, where `<arch>` is `arm64` or `amd64`. Refuse a latest.json whose target `path` ends in another name, or whose `checksums` path is not under `/releases/footplate/`.
4. Read `checksums.txt` (at most 64 KiB) and `checksums.txt.minisig` (at most 8 KiB) from yardr.dev with `fetch::get`, and check the signature against the pinned key before anything else is downloaded. A missing signature is "the release at yardr.dev is not signed, so nothing shows who made it". A bad one is "checksums.txt is not signed with yardr's release key".
5. Find the archive's name in the signed `checksums.txt` and take its sum from there. latest.json's `sha256` and `size` are not used.
6. Download the archive with `api::download`, capped at 64 MiB, following yardr.dev's redirect to the GitHub release for a Linux archive. Holding the bytes to the signed sum is what makes another host safe, as `fetch::program` already relies on for doctor's programs. A sum that differs is figure 5's sentence.
7. Unpack it into a fresh staging folder of footplate's own in the install's folder (3.4, the folder and the transaction) and check what came out there. On Linux, take `footplate` alone out of the tar with a reader that skips the other six members but keeps `member()`'s other rules (no links, no name twice, nothing after the end, size-capped). On a Mac, unpack with `/usr/bin/ditto -x -k`, which keeps the bundle's symlinks and extended attributes as Apple's tools made them, and then check three things. Its `Info.plist` must name `dev.yardr.footplate` and the version of step 2. `SecStaticCodeCheckValidity` with the flags `kSecCSCheckAllArchitectures | kSecCSCheckNestedCode | kSecCSStrictValidate` must pass against the requirement `anchor apple generic and identifier "dev.yardr.footplate" and certificate leaf[subject.OU] = "BEV9284CFF" and certificate 1[field.1.2.840.113635.100.6.2.6] exists and notarized`. The last clause, `notarized`, is the requirement language's own test for a notarization ticket, and the release staples one. That is the in-process form of release-stage's `stapler validate` and `spctl`. footplate does not run spctl: a download footplate makes itself carries no quarantine flag, so Gatekeeper would not look at it, and this check stands in its place.

What moves where, so that there is one verifier:

- A new `src/release.rs` holds the release key (`RELEASE`, moved from `src/plugins.rs`) with its debug override, `minisign(data, sig) -> Result<()>` (the first half of `plugins::verify`, which then calls it before it parses the catalog), the latest.json and `checksums.txt` parsers, the archive's name, the version compare and the tar reader. Its Mac part holds `check_code(bundle, requirement)` and `swap(a, b)`, moved from `view_install.rs`'s `mac` module, which then calls them. The words of a refusal stay each caller's.
- `src/fetch.rs` keeps `get`, `sha256` and `keep`, and gains `members()`, the reader for one file out of a tar of several, beside `member()`.
- `api::download` gains a progress callback: bytes read so far, every 256 KiB at most. It is what the bar in figure 3 counts, and `fetch::program` passes none.

### 3.2 When it checks (point 2)

Two switches stand under a Checking heading in Updates. "Check on start and every day" is on by default. "Download in the background" is off by default. Both are kept in `settings.json` as `update_check` and `update_download`, each left out of the file while it is at its default, as `menu_bar` is.

With checking on, the window checks once its first frame is drawn, and then once a day while it is open. The daily check is a gpui timer in the window: it wakes every hour and checks when 24 hours have passed since the last check that got an answer, so a machine that slept through the hour still checks when it wakes. The time of that last answer and its version are kept in `settings.json` as `update_seen` (`{"version": "0.12.0", "at": <unix seconds>}`), so the dot stands from the first frame of a start with no network.

A check that gets no answer says nothing and keeps the last answer. That holds for the start check and the daily one. Check for updates, pressed by the person, does say why it failed, on the busy line's place, as Plugins does ("yardr.dev did not answer (…)"), and keeps the last answer above it.

With Download in the background on, a check that finds a newer version goes on through steps 3 to 7 of 3.1 at once, in the background, and stops at Ready to restart (figure 4). It never restarts by itself.

A developer build checks only when the person presses Check for updates (3.6, rule 1). Whether it then shows the dot is open question 5.

### 3.3 Release notes (point 3)

The notes come from a file yardr.dev serves, `/releases/footplate/v<version>/notes.md`, which latest.json names as `notes`. `sync-release` writes it from the GitHub release's body, which release-stage made from the release bead's body, so it is the same text in either place. That is one change in the yardr.dev depot, bead 8.

The other choice, reading the body from GitHub's API, would make api.github.com a second host footplate talks to on every check, with its rate limit of 60 calls an hour for an address that is not signed in, and nothing else in the update needs GitHub. Through yardr.dev, a check reads one host.

The notes are not signed. They are words to read before pressing a button, not something installed, so they carry the same trust as latest.json: discovery only. They are read with the check, at most 64 KiB, and drawn with `src/markdown.rs`, as a message is. Only the newest version's notes are shown. Under them one line names the GitHub releases page for the versions between, when the installed version is more than one minor version behind. A release with no `notes` in latest.json, v0.12.0 among them, shows "yardr.dev has no notes for 0.12.0." in their place.

### 3.4 Swap and restart, per platform (point 4)

**The folder and the transaction.** The bytes renamed into the install must be the bytes checked in 3.1. Two rules carry that, and both hold before anything is downloaded.

First, footplate updates only an install whose folder no other account can write. The install and its folder are owned by this user, and the folder grants write to no one else: on macOS and Linux its mode has no group or other write bit, and on Windows its access list grants write, delete or add-file to no account but this user's, SYSTEM and Administrators. The one exception is a Mac's `/Applications`, owned by root and writable by the `admin` group: its other writers are the Mac's administrators, who can already replace any app there through sudo or the installer, so they stand with root. Any other folder that another account can write is unmanaged (3.6, rule 4). An account that can write the install's folder could replace footplate there at any time with no update at all, so this rule keeps an update from widening who can put bytes in footplate's place.

Second, between the check and the rename footplate trusts no path it would build again:

- The staging folder is made fresh for each update with a random name, `.footplate-update-<16 hex digits>`, by one `mkdir` with mode 0700 that fails if anything stands at that name. It is opened once as a directory handle (`O_DIRECTORY | O_NOFOLLOW`), and footplate checks through the handle that it is the folder it made: owned by this user, mode 0700, not a link. The install's folder is opened as a handle in the same way. Every later step names files relative to those two handles (`openat`, `linkat`, `unlinkat`, `renameat`, and on a Mac `renameatx_np`), so a name renamed or replaced under the folder after the check moves nothing into the install.
- On Linux the new binary is written into the staging folder from the bytes already held to the signed sum in memory, created there with `O_EXCL` and mode 0755, and synced before the rename. Nothing is read back from a path. On a Mac, `ditto` unpacks into the staging folder, which only this user can write, the code check of 3.1's step 7 runs on the bundle there, and the swap renames that same bundle through the staging handle.
- The aside copy's name (`.Footplate-previous.app` on a Mac, `.footplate-previous` on Linux, `.footplate-previous.exe` on Windows) is reached through the install folder's handle as well. Whatever stands at that name before an update, a file, a folder or a link, is removed as a name (`unlinkat`, a folder's contents through handles opened under it), and never followed.

Each rename stays on one file system and is one call. The aside copy is hidden, named with a leading dot, so that a person browsing the folder sees one footplate. A staging folder no ready update names (a crash between the unpack and the swap) is removed at the next update or start, by its `.footplate-update-` prefix and only where it is a folder owned by this user. A ready update kept across a start (Later, below) names its staging folder in `settings.json` as `update_ready`; at the start that folder is opened by handle and checked again as above, and what it holds is checked again: on Linux, the folder keeps the archive, `checksums.txt` and its signature beside the binary, so the signature, the archive's sum and the binary's match with the archive's member are checked again; on a Mac the code check is run again on the bundle. If either fails, the folder is removed and the section goes back to Available.

**macOS.** The install is the `.app` that holds the running binary, `<dir>/Footplate.app`, found from `std::env::current_exe()` by its `Contents/MacOS/footplate`. The new bundle is unpacked to `Footplate.app` inside the staging folder and checked there (3.1, step 7). The swap is one `renameatx_np(staging, "Footplate.app", dir, "Footplate.app", RENAME_SWAP)`: in one call the checked bundle takes the install's name and the running one moves into the staging folder, from which it is renamed to `.Footplate-previous.app` in the install's folder. The running process keeps working from the moved bundle, because it has loaded what it needs.

**Linux.** The install is the binary itself, `~/.local/bin/footplate` in a release install. The new `footplate` is written into the staging folder as `footplate` (above). The running binary is hard-linked to `.footplate-previous` (`linkat` through the install folder's handle), and then one `renameat` from the staging folder replaces `footplate` in one call. The running process keeps its open file. The other six files of the archive are not installed: the desktop entry and the icons are written by `src/taskbar.rs` when the new binary runs, as they are today, and `footplate.policy` needs root, which an update never asks for.

**Windows** (accounted for, built after the other two). A running `.exe` cannot be overwritten or deleted, but it can be renamed within its folder. So the order differs: rename `footplate.exe` to `.footplate-previous.exe` first, then rename the checked `footplate.exe` out of the staging folder into its place. Both renames go by handle (`SetFileInformationByHandle` with `FileRenameInfoEx` and the install folder's handle as the root), and the staging folder is made with an access list that grants this user alone, as 0700 does. A failure between the two renames is put right by renaming the first back. Windows' zip carries no Authenticode signature, so the minisign check over `checksums.txt` is the whole check. A folder under `Program Files` is not writable without elevation, so it is unmanaged, which is point 6's last rule. The aside copy can only be deleted once the old process has exited, so the new one deletes it on its next update or start.

**The restart is the person's choice.** In Available (figure 2) the person presses Download and restart, or Later, which leaves things as they are with the dot on. Download and restart downloads and checks (figure 3; Cancel stops it and keeps nothing), and then stops at Ready to restart with Restart now and Later (figure 4). The download can take a minute, and the person may be typing by then, so the restart is asked once more. Later keeps the checked update in its staging folder (named as `update_ready`, and checked again at each start, as the transaction above says). It installs at the next Restart now, and Updates and the dot keep saying it is ready, across a start too.

**What a restart keeps.** Everything `settings.json` keeps already (2.5), and, through a handoff file, the rest of what mckean calls his windows and his work:

- the window's size, place and display, and whether it was full screen;
- each yard's open conversation or card (`Selected`), and the open sheet, so a window that was on Settings opens on Settings;
- each conversation's draft: its typed text and its attachments.

The handoff file is `restart/` in footplate's own state folder (the log's folder, `state_folder`), made 0700, holding `restart.json` and the attachments' bytes as files beside it. The old process writes it just before it starts the new one, and the new one reads it once, in its first frame, and deletes it. A start that finds one older than 10 minutes deletes it unread, so an old draft never comes back from a crash long ago.

Restart now is held, with a sentence naming the first reason, while there is something it would not keep:

- a stage file or prompt editor holds text not saved: "Save or cancel the stage file you are editing first: a restart does not keep it.";
- Build holds changes not mailed;
- a voice session stands;
- a write is with the yard and not answered (`Model::sending`), or an attachment is uploading.

The yards themselves keep running. Restarting stops only the window's process, and each yard's session reconnects in the new one as it does after any start.

### 3.5 Recovery (point 5)

The old process is what notices a failed start, by waiting for the new one.

On Restart now the old process writes the handoff file and an `update.json` beside it naming the two versions, the install and the aside copy. It swaps (3.4), then hides its window, its menu-bar or tray item and its Dock icon, stops following the yards and writes nothing more to `settings.json`. Then it starts the new install: on a Mac through NSWorkspace's `openApplication(at:configuration:)` with `createsNewApplicationInstance` set, which answers the new process's pid; on Linux and Windows as a child of its own in a new session. It waits for that pid with a deadline of 60 seconds. The new process writes `drawn` into `update.json` after its first window frame, the point the window tests already wait on ("the first frame drawn").

- If `drawn` comes, the old process exits. The aside copy stays. One version is kept aside, the one before this one, and the next update replaces it. That leaves the person a way back by hand, which docs/window.md names.
- If the new process exits first, or the minute passes without `drawn`, the old process stops the new one (by its pid, if it still runs), swaps the aside copy back into the install's name with the same one-call rename, deletes the new version's files and the staging folder, and shows its own window again, on Settings, Updates, with figure 6's sentence. The person's windows, yard and drafts are as they left them, because the process that holds them never quit. It keeps `update_failed: "0.12.0"` in `settings.json`, so Download in the background does not fetch that version again and the dot stays off for it until a newer version comes out. "Try 0.12.0 again" runs the update again by hand.

If the old process is itself gone before `drawn` (the person logs out or force-quits it in that minute, or the machine loses power), nothing is waiting: the new version stays installed and the aside copy stays where it is. Whether a check on the next start puts it back is open question 4, with its options. Until that is answered the design covers the case only by docs/window.md naming the aside copy and how to put it back by hand.

Two processes run during that minute, and footplate takes no lock against it (2.5). The old one is quiet: it draws nothing and calls no yard.

### 3.6 Installs footplate does not manage (point 6)

At start, footplate works out what kind of install it runs from, once, as a plain function of the binary's path, the build and the files around it. These rules are checked in order, and the first that holds decides:

1. **A developer build.** `cfg!(debug_assertions)`, or the binary's path has a `target` folder with a `debug` or `release` folder under it, and a `Cargo.toml` stands beside that `target`. Updates says "This is a developer build, from `<checkout>`, so footplate will not replace it. It is updated from its checkout, with git and cargo." with the command that builds the release that is out (figure 10). A developer build makes no check by itself: its "Check on start and every day" switch stands off and disabled, with the line "A developer build checks only when you press Check for updates, so a build run for a test or a screenshot reads nothing from yardr.dev." Check for updates, pressed, runs 3.1's steps 1 and 2 as any install's check does, so the section shows the installed version (Cargo.toml's, `CARGO_PKG_VERSION`) and the available one with its notes. Every test, every shot and every `cargo run` is a debug build, and none of them reaches yardr.dev unless a person presses the button. Whether a developer build shows the dot once a pressed check has found a newer release is open question 5. Either way its dot never comes from `update_seen`, which the installed footplate's own checks write to the same `settings.json`.
2. **Cargo.** The binary is in `$CARGO_HOME/bin` (`~/.cargo/bin` without the variable), or `$CARGO_HOME/.crates2.json` lists a package whose `bins` hold `footplate` installed at the binary's path (a `cargo install --root` elsewhere). Updates names the source `.crates2.json` records and the command that updates from it (figure 7).
3. **A package manager.** On Linux, a binary outside the person's home folder is not footplate's. To name who put it there, footplate asks the first of `pacman -Qqo`, `dpkg-query -S` and `rpm -qf` that is on the system, with the path, within five seconds. Only the sentence depends on the answer. A binary outside the home is unmanaged whatever the answer is, and with no answer the sentence says "installed by your system's package manager". pacman's package name says whether it came from the AUR: `footplate-bin` and `footplate-git` are the two `packaging/arch/` publishes (figure 8).
4. **Not footplate's alone to write.** The folder that holds the install does not let this user create a file in it (tested by creating and removing `.footplate-write-test` there, which is the one truthful test), or another account can write it (3.4, the folder and the transaction: the install or its folder is not owned by this user, or the folder's mode or access list lets another account write, `/Applications`'s `admin` group excepted), or on a Mac the bundle runs from AppTranslocation. Updates says which: "footplate cannot write to /Applications, so it cannot update itself there: drag the new Footplate from the disk image, or move Footplate to ~/Applications.", "Other accounts on this machine can write to /srv/tools, so footplate will not update itself there: move it to a folder of your own, such as ~/.local/bin." or "macOS runs this copy from a read-only place, because it was opened where it was downloaded: move Footplate to Applications, then open it there."
5. Anything else is **managed**: a Mac bundle whose `Info.plist` names `dev.yardr.footplate`, or on Linux and Windows a regular file (not a link), in a folder this user owns and no other account can write.

**On Windows** the same five rules hold, with Windows' paths. Rule 1 is the same test, with `target\debug` or `target\release` beside a `Cargo.toml`. Rule 2's folder is `%CARGO_HOME%\bin`, else `%USERPROFILE%\.cargo\bin`, and the same `.crates2.json`. Rule 3 asks nothing on Windows: footplate is published to no Windows package manager (no winget, Scoop or Chocolatey package), so there is no owner to name, and a copy someone put under `Program Files` falls to rule 4, since that folder is not writable without elevation. Rule 4's write test is the same file made and removed, and its other-writers test reads the folder's access list (`GetSecurityInfo` on the folder's handle), granting only this user, SYSTEM and Administrators. A Cargo install on Windows gets the words and Copy command but no Switch to release builds…, which is drawn for macOS and Linux only (Left out says why). The rules are one plain function of paths for all three systems, tested on every system with paths written out in the test (bead 2); what needs a real Windows file system, the write test and drive-letter paths, is tested on Windows by bead 7.

An unmanaged install of the other kinds (Cargo, a package manager, a folder footplate cannot write) checks on start and daily as a managed one does, and shows the dot, because a newer version is available to it and the person has something to do about it. Updates shows the installed and available versions, the notes, and a sentence saying how this install is updated, and it has no Download and restart. Background download is not offered.

**Switching a Cargo install to release builds.** Under the cargo sentence stand Copy command and "Switch to release builds…". The switch never acts on the first press: it opens a popover from the button (`agents.rs`'s `confirm_popover`, floated by `kit_hang`, as Remove sign-in… is) that says exactly what will happen (figure 7). It installs 0.12.0 to `~/.local/bin/footplate`, checked as every update is, and restarts into it, with the same wait and recovery as 3.5. From then on that copy is managed and updates itself. The cargo binary at `~/.cargo/bin/footplate` is left exactly as it is. A terminal that finds it first on PATH still runs it, and `cargo uninstall footplate` removes it. Open question 2 asks whether the switch should offer more than that. On a Mac the switch installs to `~/Applications/Footplate.app`. Only Cargo has a switch: a package manager's install is updated by that package manager, and a developer build by its checkout.

### 3.7 Where it shows (point 7)

The orange dot on the gear means one thing: a newer footplate than the running one is available, by the last answer kept. It is the Yard tile's mark (`RAIL_DOT`, 6 pixels, the accent, the tile's top right). The gear's tooltip gains the reason, `Settings (cmd+,) · footplate 0.12.0 is available` (figure 9). The Updates entry in the Settings side list carries the same dot. While the dot shows, opening Settings opens it on Updates, but once only: a section the person picks after that stays picked.

The dot is off with checking switched off, and for a version that failed to start (3.5). It is on for every unmanaged install but a developer build, by the same rule as a managed one. A developer build makes no check by itself, so it has a dot at most after a pressed check, and whether it has one then is open question 5.

The About card gains one line under footplate's version where the dot shows: "0.12.0 is available: Settings, Updates." It stays words, not a link, as the Yard entry's design (footplate-wccm, 3.6) keeps sentences that point at a place.

### 3.8 Testing (point 8)

Nothing in a test or a shot touches a real install, the person's own settings or a real release.

- **The rules are plain functions, tested with no network:** the version compare, the archive name, latest.json's and `checksums.txt`'s parsing and their refusals, the tar reader on archives built in the test, the install kinds from paths in a temporary folder (a fake `target/` with a `Cargo.toml`, a fake `$CARGO_HOME` with a `.crates2.json`, a folder made read-only, a path outside a fake home), the handoff file written and read, and the hold reasons.
- **A stand-in site.** `src/fake.rs` gains `Releases`, a site on a free loopback port that serves a latest.json, `checksums.txt`, its signature, the archive and notes, and can be told to send another sum, no signature, a redirect, an older version or a cut-short archive. It signs with a key made for the test, as `src/plugins.rs`'s tests sign their catalog with `TEST`.
- **A debug-only key and site override.** A debug build compiled with `FOOTPLATE_DEMO_RELEASE_KEY` checks against that key, and one with `FOOTPLATE_RELEASE_SITE` (an `http://127.0.0.1:<port>` address) reads latest.json and the rest from there. Both are `option_env!`, as `FOOTPLATE_DEMO_PLUGIN_KEY` is, so a release build has neither and cannot be pointed elsewhere at run time.
- **A scratch install.** The swap, the wait and the recovery take the install's path, the state folder and the program to start as arguments, so the tests run them on a scratch install in a temporary folder: a stand-in "new version" that writes `drawn`, one that exits at once, and one that never writes it, with the deadline shortened by the test. On a Mac the code check is tested with a bundle signed by no one, which must fail, as `view_install.rs`'s `a_bundle_signed_by_no_one_fails_the_requirement` does. The transaction of 3.4 is tested there too: a scratch install whose folder is made group- or other-writable is refused before any request reaches the stand-in site; a link or a file planted at the aside name is removed as a name and its target left as it was; a folder planted at a staging name is not used; and a test hook between the check and the rename moves the staging folder away and puts another folder with other bytes at its name, after which the install holds the checked bytes, byte for byte.
- **Window tests** on gpui's test platform drive the section through each state against the stand-in site, and the dot, the tooltip and the About line.
- **Shot states** in `src/shot.rs`, against the stand-in site: `updates-current`, `updates-available`, `updates-downloading`, `updates-ready`, `updates-failed`, `updates-recovered`, `updates-cargo` (with the popover open), `updates-package`, `updates-developer` and `rail-update-dot`. They are listed in docs/building.md with the others.
- **One proof by hand per system**, in a container or a VM and never on mckean's machines: a release built from the branch, served by the stand-in site, installed over the one before, in each of the three outcomes. Its log goes on the bead.

**Review paths.** The swap, the verifier and the install kinds go through security review. `src/release.rs` and `src/update.rs` are added to `.yardr/security_paths` under "Processes started, and what they fetch or install", in the same bead that makes them. `src/fetch.rs`, `src/view_install.rs`, `src/plugins.rs`, `src/settings.rs` and `src/draft.rs` are already listed, so a change to any of them is reviewed too. A change to `.yardr/security_paths` is itself reviewed twice.

### 3.9 What a person sees

| Light | Dark |
| --- | --- |
| ![Figure 1, light: Updates when up to date](2026-12-20-footplate-jfj4-updates/current-light.png) | ![Figure 1, dark](2026-12-20-footplate-jfj4-updates/current-dark.png) |
| ![Figure 2, light: an update available, with its notes, Download and restart and Later](2026-12-20-footplate-jfj4-updates/available-light.png) | ![Figure 2, dark](2026-12-20-footplate-jfj4-updates/available-dark.png) |
| ![Figure 3, light: downloading and verifying, step by step](2026-12-20-footplate-jfj4-updates/downloading-light.png) | ![Figure 3, dark](2026-12-20-footplate-jfj4-updates/downloading-dark.png) |
| ![Figure 4, light: ready to restart, with Restart now and Later](2026-12-20-footplate-jfj4-updates/ready-light.png) | ![Figure 4, dark](2026-12-20-footplate-jfj4-updates/ready-dark.png) |
| ![Figure 5, light: a failed verification, nothing kept](2026-12-20-footplate-jfj4-updates/failed-light.png) | ![Figure 5, dark](2026-12-20-footplate-jfj4-updates/failed-dark.png) |
| ![Figure 6, light: a recovered start, the previous version running again](2026-12-20-footplate-jfj4-updates/recovered-light.png) | ![Figure 6, dark](2026-12-20-footplate-jfj4-updates/recovered-dark.png) |
| ![Figure 7, light: a Cargo install, with Switch to release builds… asking first](2026-12-20-footplate-jfj4-updates/cargo-light.png) | ![Figure 7, dark](2026-12-20-footplate-jfj4-updates/cargo-dark.png) |
| ![Figure 8, light: an AUR package's install, words only](2026-12-20-footplate-jfj4-updates/package-light.png) | ![Figure 8, dark](2026-12-20-footplate-jfj4-updates/package-dark.png) |
| ![Figure 9, light: the dot on the gear, with its tooltip](2026-12-20-footplate-jfj4-updates/rail-light.png) | ![Figure 9, dark](2026-12-20-footplate-jfj4-updates/rail-dark.png) |
| ![Figure 10, light: a developer build after a pressed check, the versions and notes, drawn with no dot as open question 5's option A has it](2026-12-20-footplate-jfj4-updates/developer-light.png) | ![Figure 10, dark](2026-12-20-footplate-jfj4-updates/developer-dark.png) |

The section is drawn the way Plugins is, so it reads as its sibling: a title with the signer under it, the two versions, the kit's Buttons, a busy or refusal line, and headings over the notes and the switches. The foot of the sheet, which today names the settings file, names the install while Updates is open, and says whether footplate updates it. The frames draw a Mac's paths, and the Cargo, package and developer frames draw Linux's. Figure 10 draws open question 5's option A; under option B the gear would carry figure 9's dot as well.

On mckean's Mac, after bead 4 lands and a release carries it: the gear has a dot, its tooltip says 0.12.0 is available, and Settings opens on Updates. He reads the notes, presses Download and restart, sees the three checks tick over in a minute, and presses Restart now when he is ready. The window goes, and comes back on the same yard and conversation with his half-typed reply in the composer, and the About card says 0.12.0. On his Linux machine, where footplate came from cargo, Updates says so and offers Switch to release builds…, which asks before it does anything.

## 4. Left out

**Installing at quit.** With Download in the background on, an update could install itself when the person quits instead of at Restart now. That needs a second way to notice a failed start, because no old process would be waiting. It is open question 1, and left out until he answers it.

**Updating yardr.** footplate goes on using the yardr it finds (`src/fetch.rs`'s top comment).

**The phones.** TestFlight and Play update them.

**Changing what the release flow publishes,** but for the one notes file of 3.3.

**Delta updates, a second channel (betas), and rolling back from Updates** to the version kept aside. One full archive a version is 15 to 27 MB, there is one channel, and the aside copy is for recovery.

**The Linux archive's other files.** An update installs the binary alone (3.4). A person who copied `footplate.policy` by hand keeps the one they copied.

**Switch to release builds… on Windows.** A Windows Cargo install is detected and never replaced, and Updates gives it the cargo command. The switch is not offered there: the depot has no Windows install place of its own today (the zip is extracted wherever the person likes), and choosing one, `%LOCALAPPDATA%\Programs\footplate`, is a change to the Windows install that belongs with a Windows install bead, not this one.

**A Windows Authenticode signature** for the zip's exe. minisign covers it as it covers the others, and signing it is a release change of its own.

**Updating a package manager's install.** footplate says how, and does nothing (3.6).

## 5. Open questions

1. **With Download in the background on, does an update also install when footplate quits?**

   Option A: no. It installs only on Restart now. Every install has its old process watching, with 3.5's recovery, and the build is as sketched. A person who never presses Restart now runs the old version until they do, with the dot on.

   Option B: yes. A checked update installs as footplate quits, and the next start is the new version. A quit that is a log-out has seconds at most, so the swap must be done in the quit itself and the start left to the next open. Nothing is waiting to notice a failed start, so this needs the next-start check of open question 4's option B as well (bead 9), whatever question 4's answer is, and that check still cannot help a binary that dies before `main`.

   Option C: B, but only when the person ticks a third switch, "Install when footplate quits", under Download in the background.

   I would take A. mckean asked to choose when to restart, and A keeps every install under the one press and the one recovery that has its old process watching.

2. **What does Switch to release builds… do with the Cargo binary?**

   Option A: leave it as it is and say so, as drawn. Nothing of cargo's is touched. A terminal that finds `~/.cargo/bin` first on PATH still runs the old version, and the popover says so and names `cargo uninstall footplate`.

   Option B: offer a second, separate press after the switch has started the new version: "Remove the cargo build", which runs `cargo uninstall footplate`. It ends the confusion of two footplates on PATH. It also means footplate running cargo, a second program it would need to find and wait on, for a step the person can type.

   Option C: rename the cargo binary aside (`footplate.cargo-0.10.0`), so that PATH finds the release build. It is quick, but it changes cargo's files behind cargo's back: `.crates2.json` would still list a binary that is not there.

   I would take A. He asked never to have that build replaced silently, and A does not touch it at all.

3. **Can a person skip a version?**

   Option A: no. The dot means a newer version is available, and it goes when the person installs it or switches checking off. It is a quiet mark, and one release a week or two is the pace.

   Option B: a "Skip this version" button beside Later. It hides the dot for that version until the next one. It is one more state to draw and test, and a person who skipped a version with a fix in it is not told again.

   I would take A.

4. **If the old process is gone before the new one draws, does the next start put the previous version back?**

   The case (3.5): the old process is quit, by a log-out, a force-quit or a power cut, in the minute it waits, and the new version never draws its window. Without more, the new version stays at the install's name and the previous one stays aside.

   Option A: no next-start check. docs/window.md names the aside copy (`.Footplate-previous.app`, `.footplate-previous`) and the one rename that puts it back. It costs nothing to build, and it leaves the person to find out by hand that the new version is broken, on the one occasion two things went wrong together.

   Option B: a next-start check, early in `main`, before any window. The new process writes its pid into `update.json` as it starts and `drawn` after its first frame, as 3.5 has it. A start that finds `update.json` naming its own version as the new one, with no `drawn`, its watcher's pid gone and the earlier new process's pid gone too, knows the earlier start of this version never drew: it swaps the aside copy back (the same one-call rename) and starts the previous version, which shows figure 6's sentence and keeps `update_failed`. A start that finds `drawn` deletes `update.json`. It covers every new version that reaches `main` and then fails to draw, which is the failure a release is likely to have (a panic opening the window, a GPU or display it cannot use). It cannot help a binary that dies before `main` (a missing library, the wrong architecture), but 3.1's checks make that unlikely, since the archive is the signed one built for this system. It is one more bead, about +200 lines, tested on a scratch install as bead 5 is, and it is also what open question 1's options B and C need.

   Option C: B, and a small launcher program in every install that runs the check before footplate's own binary, so that it covers a binary that dies before `main` too. It changes what each release ships and how a Mac bundle and the Linux install are laid out, for a case B already makes rare.

   I would take B. The bead asks that the previous version be put back whenever the new one does not reach its first window, and B does that for every new version that runs at all, for one bead's cost.

5. **Does a developer build show the dot after a pressed check finds a newer release?**

   The case (3.6, rule 1): a developer build never checks by itself, so this is only after the person pressed Check for updates and yardr.dev named a version newer than the checkout's `CARGO_PKG_VERSION`. Either way the dot of a developer build never comes from `update_seen`, which the installed footplate writes to the same `settings.json`, or every older checkout would carry the installed copy's dot.

   Option A: no dot, as figure 10 draws it. The section shows both versions and the notes, and the gear stays plain. A checkout is often at or ahead of the newest release, and the person working in it knows from git what has been released. It is an exception to "the dot means a newer version is available", and one more rule to test.

   Option B: the dot, for the rest of that run, as any install has it. The dot then has one meaning everywhere, as the request puts it, and it comes only after the person asked. It costs nothing to build but the run-only rule above, and it leaves a dot on a build the person cannot update from Updates, as it does on a Cargo or package install.

   I would take B. The request gives the dot one meaning, and a dot that follows only the person's own press is not noise.

## 6. The beads it would become

Ten beads, in the order they would land. Each hangs on footplate-2b09 (discovered from it). Linux and macOS come first: beads 1 to 6 are both, with each system's part in the same bead, and bead 7 is Windows. Bead 8 is yardr.dev's and can land at any time before bead 3's notes are needed. Bead 9 waits for open question 4, or for question 1's B or C. Bead 10 waits for question 1. Bead 3's dot on a developer build follows question 5. The line counts are estimates. The builder restates them from the numstat.

**1. footplate: one release verifier, shared with Plugins.** Platform: macOS and Linux (and every build, since it is plain Rust).

Goal: `src/release.rs` holds the release key with its debug override (`FOOTPLATE_DEMO_RELEASE_KEY`, falling back to `FOOTPLATE_DEMO_PLUGIN_KEY` so the plugin tests and scripts keep working), `minisign`, latest.json and `checksums.txt` parsing, the archive name, the version compare and `members`, the tar reader for one file of several. `plugins::verify` calls `release::minisign`. On a Mac, `check_code` and `swap` move from `view_install.rs` into it. Nothing new is shown.

Where to look: `src/plugins.rs` (`RELEASE`, `key`, `verify`, the `TEST` key and its tests), `src/fetch.rs` (`member`, `sha256`), `src/view_install.rs` (`mac::check_code`, `requirement`, `exchange`), yardr's `internal/cli/upgrade_release.go` for the order and its refusals' words, yardr.dev's latest.json for its shape, `.yardr/security_paths`.

Done when: every existing plugins and view-install test passes unchanged. New tests hold the refusals of 3.1: a latest.json naming another file, an unsigned and a mis-signed `checksums.txt`, a name missing from it, an older, equal and newer version (no downgrade, no reinstall), and a tar with links, a name twice or data after its end. `src/release.rs` is in `.yardr/security_paths`, and AGENTS.md lists it. `.yardr/test` passes.

Depends on nothing. Lines: about +420 −90 product Rust (its tests counted with it), +20 −5 docs, +2 −0 other.

**2. footplate: what kind of install this is.** Platform: macOS and Linux, with Windows' rules in the same plain function (bead 7 proves them on Windows).

Goal: `src/update.rs` answers, as a plain function of paths, which of the five kinds of 3.6 the running binary is, on all three systems (Windows' rules included, as 3.6 gives them), with the words Updates will show for each, and the Linux package query behind `cfg(target_os = "linux")`.

Where to look: `std::env::current_exe`, `CARGO_HOME` and `.crates2.json`'s format (cargo's own documentation of `cargo install`), `packaging/arch/` for the package names, `src/taskbar.rs` for how footplate already reads the system's data folders, AppTranslocation's path.

Done when: tests in temporary folders hold each kind: a debug build, a `target/release` beside a `Cargo.toml`, `$CARGO_HOME/bin` and a `.crates2.json` listing, a path outside a fake home with and without a stand-in `pacman` on PATH, a read-only folder, a folder with a group or other write bit (unmanaged, with rule 4's sentence), a binary or folder owned by another user (as far as the test can make one: a stand-in owner read through the same function), a root-owned `admin`-writable `/Applications` written out as metadata (managed), a translocated path, and a managed bundle and binary; and, as paths written out in the test and run on every system, Windows' `target\debug` beside a `Cargo.toml`, `%USERPROFILE%\.cargo\bin`, a `.crates2.json` listing and `Program Files`. The query is given five seconds and its absence changes only the words. `src/update.rs` is in `.yardr/security_paths`. `.yardr/test` passes.

Depends on bead 1. Lines: about +300 −0 product Rust, +10 −0 docs, +1 −0 other.

**3. footplate: Settings, Updates, the check and the dot.** Platform: macOS and Linux.

Goal: the seventh section, after Plugins, with figures 1, 2, 7 and 8 and the Checking switches. The start and daily checks of 3.2 with `update_check`, `update_seen` and the timer. The dot on the gear and on the Updates entry, the tooltip, opening on Updates once, and the About line. The notes from `notes`, or the line for a release with none. No download yet: a managed install's Available state shows the versions and the notes, and Download and restart and Later come with bead 4.

Where to look: `src/window/plugin_settings.rs` as the model, `Section` in `src/settings.rs`, `talk_settings` and `Footplate::rail` in `src/window/chrome.rs`, `agents_tile` for the dot, `about_dialog`, `src/markdown.rs`, `src/fake.rs` for the stand-in site, `src/shot.rs` and `scripts/shot-*.sh`, docs/window.md (Settings and the rail), docs/look.md, the footplate-screen skill, and figures 1, 2, 7, 8, 9 and 10.

Done when: a file naming `updates` opens it, and the gone-section test still holds. Against the stand-in site the section shows each state of figures 1, 2, 7, 8 and 10. A developer build makes no check until Check for updates is pressed (a test asserts the stand-in site saw no request), then shows both versions and the notes, and puts the dot or not as open question 5 is answered, never from `update_seen`. A failed automatic check says nothing and keeps the last answer, while a failed press of Check for updates says why. The timer checks after 24 hours, which a test drives with a clock it holds. The dot stands from the first frame with no network, and is off with checking off and for a developer build that has pressed no check in this run. The shot states `updates-current`, `updates-available`, `updates-cargo`, `updates-package`, `updates-developer` and `rail-update-dot` exist, are in docs/building.md, and the note carries them in light and dark, read against these figures. `.yardr/test` passes.

Depends on bead 2, on open question 5, and on bead 8 for real notes (the stand-in site serves its own before then). Lines: about +650 −20 product Rust, +40 −10 docs, +10 −0 other.

**4. footplate: download, verify and swap on macOS and Linux.** Platform: macOS and Linux.

Goal: Download and restart runs 3.1's steps 3 to 7 with the progress of figure 3, Cancel, the failure of figure 5 and the ready state of figure 4. Restart now swaps as 3.4 has it, writes the handoff file and starts the new version. The new version reads the handoff and restores the window's size and place, each yard's open row and sheet, and each conversation's draft, text and attachments. The holds of 3.4. The background download switch.

Where to look: `api::download`, which gains its progress callback, `fetch::keep`, `release::swap` and `check_code`, `src/draft.rs`, `Selected` and the window's bounds in `src/main.rs`, `Model::sending`, `src/log.rs`'s `state_folder`, and NSWorkspace's `openApplication(at:configuration:)`.

Done when: on a scratch install, a checked update replaces the install in one rename and leaves one aside copy, and a refused one leaves the install, the aside copy and the staging folder as they were. A sum that differs, a missing signature and a cut-short download each end at figure 5 with nothing kept. The transaction tests of 3.8 hold: a staging folder made 0700 with a random name and refused if one stands there, every step by handle, a planted aside link removed and not followed, and a staging folder substituted between the check and the rename leaving the checked bytes installed. A staging folder left by a crash is removed at the next start, and a ready one kept by Later is checked again at the start and removed if its bytes or its folder changed. The handoff round-trips drafts with attachments, the open rows, the sheet and the bounds, is deleted after its read, and is ignored and deleted when older than 10 minutes. Restart now is held with each sentence of 3.4. Background download stops at Ready and never restarts. A test bundle signed by no one is refused on a Mac. The shot states `updates-downloading`, `updates-ready` and `updates-failed` exist, and the note carries them in light and dark. A proof by hand on a Linux container and a scratch Mac account (never mckean's own) installs a branch build over the one before, and its log is on the note. `.yardr/test` passes, and the Linux workflow passes on the branch (the depot's rule for `cfg(target_os = "linux")` code).

Depends on bead 3. Lines: about +800 −30 product Rust, +40 −10 docs, +10 −0 other.

**5. footplate: the old process waits, and puts itself back.** Platform: macOS and Linux.

Goal: 3.5 as written. The old process hides and goes quiet, waits up to 60 seconds for `drawn`, and on a failure swaps back, deletes the new files and shows itself on Updates with figure 6's sentence and `update_failed`. The new process writes `drawn` after its first frame. One aside copy is kept until the next update.

Where to look: bead 4's swap and handoff, the window's first frame (the tests' "the first frame drawn" wait in `src/window.rs`), `src/tray.rs` and `src/dock.rs` for hiding the item and the icon, `src/session.rs` for stopping the yards' sessions.

Done when: on a scratch install with stand-in new versions, one that writes `drawn` leaves the new version and one aside copy. One that exits at once, and one that never writes `drawn` (with the deadline shortened by the test), each leave the old version at the install's name, no new files, and the old window shown on Updates with the sentence. A version that failed is not fetched again by background download and puts no dot until a newer one. Try again runs it again. The shot state `updates-recovered` exists, in light and dark. The hand proof of bead 4 is repeated with a release that exits at start, and its log is on the note. `.yardr/test` and the Linux workflow pass.

Depends on bead 4. Lines: about +350 −10 product Rust, +25 −5 docs, +5 −0 other.

**6. footplate: Switch to release builds.** Platform: Linux first, and the Mac's `~/Applications` path in the same bead.

Goal: the Cargo kind's Copy command and Switch to release builds…, its popover with figure 7's words, and the install to `~/.local/bin/footplate` (or `~/Applications/Footplate.app`) through beads 4 and 5's path, leaving the cargo binary as it is (or as open question 2 decides).

Where to look: `confirm_popover` and `kit_hang` in `src/window/agents.rs`, bead 2's kinds, README.md's Linux install steps.

Done when: the first press opens the popover and acts on nothing. Cancel and esc shut it. Install writes to the stated path only, starts the new copy, and recovers as bead 5 does. A test asserts that the cargo binary and `.crates2.json` are byte for byte as they were. After it, the new copy is managed. docs/window.md says what the switch does. `.yardr/test` and the Linux workflow pass.

Depends on bead 5 and open question 2. Lines: about +200 −10 product Rust, +20 −0 docs.

**7. footplate: updates on Windows.** Platform: Windows.

Goal: the swap of 3.4's Windows paragraph (rename the running exe aside, then the new one into its place), the old process's wait with a child process, the aside copy deleted at the next start, and 3.6's install kinds proved on a real Windows file system: a developer build, a Cargo install and an unwritable folder are each detected and never replaced, and each shows its words with no Download and restart.

Where to look: beads 4 and 5, the Windows parts of `src/main.rs`, `.github/workflows/windows.yml`.

Done when: the scratch-install tests of beads 4 and 5 run on Windows. Tests on Windows, in temporary folders, hold that a writable `target\debug\footplate.exe` beside a `Cargo.toml` is a developer build, a writable `.cargo\bin\footplate.exe` under a fake `USERPROFILE` (and one listed in a fake `CARGO_HOME`'s `.crates2.json`) is a Cargo install, a folder this user cannot write is unwritable, and a folder whose access list grants write to another account is unmanaged with rule 4's sentence, and that for each the swap refuses and leaves the files byte for byte as they were. The staging folder's access list grants this user alone, both renames go by handle, and the substitution test of 3.8 passes on NTFS. A run of `windows.yml` on the branch passes and its address is on the note, and a hand proof on a Windows VM installs a branch build over the one before. `.yardr/test` passes.

Depends on bead 5. Lines: about +180 −10 product Rust, +15 −0 docs.

**8. yardr.dev: serve each footplate release's notes.** Platform: none (the site), in the yardr.dev depot.

Goal: `scripts/sync-release` writes `public/releases/footplate/v<version>/notes.md` from the GitHub release's body (`gh release view <v> --json body`) and adds `"notes": "/releases/footplate/v<version>/notes.md"` to footplate's latest.json. yardr's own releases are left as they are.

Where to look: yardr.dev's `scripts/sync-release` (the footplate product's `targets` and where it writes latest.json), `public/releases/footplate/`.

Done when: a sync of a release writes the file and the key, a body that is empty writes neither, and the script's test (or a dry run on v0.12.0) shows both. Nothing about the archives or `checksums.txt` changes.

Depends on nothing. Lines: about +25 −2 other.

**9. footplate: the next start puts the previous version back** (built if open question 4 is answered B, or if open question 1 is answered B or C, whatever question 4's answer is). Platform: macOS and Linux, and its Windows part after bead 7.

Goal: open question 4's option B, which open question 1's options B and C need as well. Early in `main`, before any window, a start that finds `update.json` naming its own version, with no `drawn` and neither the watcher's nor the earlier new process's pid alive, swaps the aside copy back and starts the previous version, which shows figure 6's sentence and keeps `update_failed`. A start that finds `drawn` deletes `update.json`.

Where to look: bead 5's `update.json`, swap and figure 6, `src/main.rs`'s start (where `--version` and `--page-check` are answered before the window), `src/log.rs`'s `state_folder`.

Done when: on a scratch install, on macOS and Linux (and on Windows, in `windows.yml`, once bead 7 has landed), with the watcher killed by the test, a stand-in new version that exits before its first frame is put back at the next start: the previous version is at the install's name, the new files are gone, and the previous version opens on Updates with the sentence. One that drew is left in place and its `update.json` deleted. One whose earlier process still runs is left alone. A start with no `update.json` does nothing and reads nothing more than one missing file. `.yardr/test` and the Linux workflow pass.

Depends on bead 5, and on open question 4 answered B or open question 1 answered B or C. Its Windows part depends on bead 7 as well, so that the two do not build Windows' start and swap twice: the macOS and Linux part may land before bead 7, and the Windows part lands with or after it. Lines: about +200 −5 product Rust, +10 −0 docs.

**10. footplate: install at quit** (only if open question 1 is answered B or C). Platform: macOS and Linux.

Goal: as the answer says, with bead 9's next-start check.

Done when: as the answer to question 1 says, tested on a scratch install the way bead 5 is.

Depends on bead 9 and open question 1.
