#!/bin/sh
# A picture of footplate's first screen, drawn on Linux with no display: a
# Debian container holds a headless sway with one fixed output, footplate
# runs in it against a throwaway home, and grim writes the PNG. gpui draws
# through Vulkan, and the container has no GPU, so footplate is pointed at
# Mesa's software driver (lavapipe) alone: the picture proves that is enough.
# Run it on the Mac, from anywhere: `scripts/shot-linux.sh [<state>] [output.png]`,
# or `scripts/shot-linux.sh <state> <state>... <dir>` for several states in
# one container, one build and one sway, each picture `<dir>/<state>.png`.
# A state opens the window against a fake yard serving it (src/shot.rs),
# in the debug build alone, or with no yard where the state says none:
# `yardmaster` (the conversation with the
# yardmaster), `crew` (chat with the sidebar's groups full), `crew-run`,
# `crew-run-menu`, `crew-run-harness`, `crew-run-switch`, `crew-run-unknown`
# and `crew-run-waits` (what the yardmaster runs on beside its line: at rest,
# its menu, that with the harnesses open, the popover after a new harness,
# that with nothing known of it, and a switch that waits), `crew-run-models`
# and `crew-run-efforts` (the menu's list of models and the popover's list of
# efforts, from a yard that keeps lists of models), `crew-run-other` (the
# popover with a model's id to type), `thread`
# (a long wrapped thread from alternating senders,
# the newest mail with an image), `column` (a long conversation over
# three days, grouped, with short links, a correction and a code block
# of one line), `column-hover` (that conversation with the pointer on
# the code block, a letter under its head), `column-copy` (that with the
# pointer on the block itself: its copy control shows beside the bar),
# `column-top` (that conversation scrolled to stand a letter's head at the
# top of the list, with the pointer on it: its bar of reactions stops at
# the list's top, clear of the Screen control in the header),
# `older-unread` (the conversation of 120 mails, ninety of them
# unread and forty of those older than its newest fifty, opened: the
# window reads back to the oldest unread mail, so the yardmaster's row
# shows no count while the assembly's, not open, shows its three),
# `plain` (an open decision card of a plain ask), `plain-select`
# (that card with a selection posed over its context), `lines` (that
# card with one of jo's beads changed, so Lines carries its badge), `page` (an
# open card whose note carries a page, an image and a file), `page-unset` (that
# card on a yard with no web view set: a page, an MP4 and a PDF, each with
# Save, and the MP4 with Play),
# `page-unset-many` (that card with several pages: the sentence once under
# them), `mail` (a mail with
# a page and an image), `image` (that mail's image open full size over
# the window), `image-menu` (that mail's picture with the menu a right-click
# on it opens, where the pointer stood), `run` (an
# open card of a run ask), `run-texts` (that card with the files it carries
# open under its tap), `decide-blocked` (Decide open on its card with the
# yardmaster at a prompt in its pane: the list's top names it, with Screen),
# `teammates` (an open card of a teammate invite), `teammates-list` (the teammates view open on its row),
# `held-message` (a mapping card that holds a stranger's mail, which the
# operator reads on the card above its options before a pick),
# `delivered-message` (that card dealt with by "Let in, once", the mail
# it released read whole under it) and `hook-message` (the yard row with
# a hook delivery's notice read whole),
# `yard-agents-you` (the Yard view on Agents & you),
# `yard-agents-you-member` (that entry for a member on this machine), `yard-shell-cards`,
# `yard-shell-cards-confirm`, `yard-shell-cards-on` and
# `yard-shell-cards-old` (that entry's Shell cards switch off, its confirm
# open, on, and from before the switch), `yard-switches` (that entry with its
# three switches) and `yard-general-cards-confirm` (General cards' confirm
# open),
# `yard-connection` (the Yard view on Connection), `yard-connection-edge`
# (that entry for a far yard of another operator's, whose web view is the
# browser's address at the edge), `yard-telemetry` (the Yard view on
# Telemetry, on with the install id and the next payload),
# `yard-telemetry-off` (that entry off, with the consent words and Turn
# on), `yard-start-at-login` (the Yard view on Start at login, off) and
# `yard-start-at-login-on` (that entry on, as the shot's yardr says), `stopped` (a stopped yard), `far`
# (a yard at an address, away), `settings` (the settings on each of
# their sections: `settings` is this window, and `settings-appearance`,
# `settings-yards`, `settings-notifications` and
# `settings-voice` the rest, with
# `settings-voice-list` the voice section on, with a voice chosen and the
# list of voices open under its field, and `settings-voice-microphone` the
# same with a microphone chosen among a stand-in's and its list open),
# `updates-current` (the settings on Updates, nothing newer out),
# `updates-available` (that section with a newer version out) and
# `rail-update-dot` (the dot on the gear, with its tooltip),
# `voice` (the yardmaster's conversation with a voice session standing in
# it, against a stand-in for OpenAI's socket: the composer's button
# saying Stop, `listening` beside it, the session's minutes and the
# caption of what is said: two asks with a pause between them, held
# together), `voice-ready` and `voice-draft` (that
# conversation with voice on and no session: the composer's button
# saying Voice, and Send with a line typed), `settings-yards-rename` (the yards
# with the far yard's rename form open in its card), `reconnecting` (a
# running yard whose server
# is then stopped, with a draft in the composer, its Send held),
# `draft-over-edge` (the yardmaster's conversation with a screenshot of about
# 3 MB on its draft, posed as a send leaves it that the edge would not carry
# whole, to a yard from before the parts: the attachment pale in the warning's
# frame, the reason in plain words under it and in the notice over the
# composer, and the line holding what was typed), `refusal` (the
# first screen's way to a yard at an address, with a pairing's http
# address refused under its fields), `undelivered` (the conversation
# with one of a linked yard whose mail was refused over the hour),
# `answered` (the first screens' ways to a yard, with one's fields open after
# the yard answered, with the line that esc opens it), `welcome` (the first
# screen: the account), `welcome-make` (its form that makes an account),
# `welcome-make-taken` (that form with its handle refused), `welcome-mailed`
# (the sign-in after a sign-up at an edge that mails a link), `welcome-code`
# (the mailed code and a password), `welcome-code-unsure` (the end's answer
# was lost, and the same code and password will be sent again),
# `welcome-code-wrong`, `welcome-code-password` and `welcome-code-ended` (that
# with a wrong code, a refused password and a code that has ended),
# `welcome-yard` (where the yard
# runs), `welcome-connect` (the ways to a yard that exists),
# `setup-login` (the first run's agents, with a device sign-in open under
# its row: a note, the page's button and the code to type there, with "Copy"),
# `setup-other` (the agents with a claude on PATH that is not Claude Code, what
# it printed, and the claude fetched to `~/.local/bin` standing behind it),
# `setup-agents` (the agents with none installed), `setup-agents-installed`
# (the same with Claude Code and Codex installed and Claude Code signed in),
# `setup-agents-gemini` (the same with Antigravity and Google's older gemini
# installed, which has no row),
# `setup-blocked` (the first run at the yard's start, beside that yard, whose
# yardmaster waits at a prompt in its pane), `setup-linux` (the agents on a
# Linux box with no password store: Copilot that cannot be used), `setup-copy`
# (the step before, where yardr pins no file for herdr: its line of how to
# install it by hand, with "Copy" beside it, pressed), `setup-making` (that
# step as herdr is put here, in its row of where the yard runs),
# `hosted` (the first screen with the hosted way's fields open and
# filled), `signedout` (the away screen of a hosted yard that is
# signed out), `away` (the away screen of a yard at an address that
# no longer lets the device in, with a way's fields open),
# `arrivals` (the arrivals panel open on the arrivals
# row, with its tracks, chips and the quiet depots folded),
# `departures` (the departures board open under the toggle, with its
# banner), `arrival` (one arrival's bead open from the panel), `flow`
# (yardr's line open on its flow), `old-lines` (the Lines pane against
# a yard too old to serve it, saying so in plain words), `grants` (the
# grants view open on its row, with a read, an update and an `--as`
# grant, and a source's named read call and update call), `pairing`
# (the Pair a phone pane open on its row, with a pairing's QR, code
# and minutes left), `phone` ("Use it from your phone", which that row
# opens while the yard is not connected), `edge-connect` (that pane, waiting for the approval), `secret` (an
# open card of a secret
# ask, with the yard's lines of what its value reaches, posed with a
# value typed and hidden), `secret-shown` (that
# card where the yard marks the value no secret: typed and shown),
# `secret-refused` (that card with the yard's refusal of its answer),
# `secret-harness` (the card of a harness key's ask, with no reach: its
# go-line is the harness's words, as a file's is not),
# `secret-harness-empty` (that card with nothing typed: its field says
# what it takes, naming the harness the key is of),
# `switcher` (the switcher's list open over four yards, one away),
# `switcher-shut` (that list, shut a second after it drew as a click
# outside it shuts it: the script drives no pointer, so the state asks the
# window for what the click asks), `switcher-member` (that list over an own
# and a member hosted yard, the member marked with its operator's handle),
# `member-pair` (the settings' yards, with a member yard's pair this device
# form open, asking for the operator-opened QR from the yard's own screen),
# `refs` (the conversation naming an ask and two bead ids, the ask's
# chip with its preview under the mail), `refs-default` (that conversation
# with the ask taking its default where no one answers: the preview's head
# waits on no one and the default's line stands under it), `decisions` (the decisions
# list with one open ask and the 156-item history open: day groups
# and a folded look-alike row, its first page of fifty and a row for
# the rest), `decisions-filtered` (that history with `docs` in its
# filter), `decisions-more` (that history with the list at its end,
# under the page's last rows, where the more row is), `waiting` (the
# Decide list with three beads parked for jo's move under the open ask,
# one of them open on its card with the moves the yard offers),
# `waiting-end` (that card
# at its end, where the moves and the line for their note are),
# `waiting-many` (one bead served ten plain moves, open on its card
# at its end, folded behind the one control),
# `waiting-many-open` (that card with the moves unfolded),
# `old-waiting` (the Decide list on a yard whose yardr refuses the call by
# name, as one from before the call was a stable one does: no section, and
# the words that the yard is too old in its place, the open ask's card open),
# `lines-waiting` (the same bead's Lines details, with the same moves under
# its body), `lines-waiting-end` (those details at their end, the move
# back picked and its note typed), `lines-help` (the same details on a yard
# from before the call, which say who moves the stage in one line), `lines-panel`
# (the arrivals panel over that yard, its stats counting the open ask
# with the three parked beads after it), `lines-departures` (that yard's board
# with its banner, counting the same), `lines-siding` (that yard's default
# flow open from its tree: its list grouped by stage, the siding's head saying
# its one waiting bead against its fold, `1 · people · 1 of 4 to fold`),
# `lines-arrivals` (the arrivals pane over the rich yard: the depot tree
# with its nested flows, the head's stats, each moving flow a track of
# stations with its beads' chips, the quiet flows as one line each),
# `lines-flow` (yardr's default flow
# open from that tree: its list grouped by stage, the empty stages
# folded), `lines-folded` (that list with the backlog's group folded to
# its head), `lines-board` (footplate's board over its pull-request flow:
# one bead past triage, two terminals, two landings under merged
# alone), `lines-context` (that pane with a stage's context drawer open
# on footplate's default flow at new, over the pane), `lines-served` (that
# pane with the drawer's Group tab open on yardr's default flow at new, its
# serving picker open with a group marked), `build-rest` (yardr's default
# flow open from that tree in Build: its line of five stages as a track of
# discs, the way back from review to new, and the depot's other flows under
# it as route strips), `build-twelve` (that pane with a line of twelve
# stages, whose runs the pane has no room for folded into two stops, and a
# way on from approved to decide), `build-agent` (that five-stage line with
# review picked: its panel under the track, its stage file folded at eight
# lines and its prompt beside it), `build-agent-edit` (that stage file open
# in the editor), `build-agent-draft` (that editor closed, with its draft's
# card), `build-command` (merged picked, a script's:
# its command whole), `build-command-edit` (that command's Edit pressed, with
# `scripts/land` typed in its field in the panel), `build-command-proposed`
# (that command proposed: the disc and the read marked, the head with its
# Undo and Save), `build-person` (approved picked, a person's: its
# members and its stage file with its `## Ask`), `build-hover` (that
# five-stage line with the "+" after review held in the pointer's fill),
# `build-added` (a stage added there, dashed and proposed), `build-prompt-edit`
# (review's group prompt in its sheet, a line typed in it),
# `build-prompt-review` (that sheet with Save… pressed: its review),
# `build-repo-review` (a repository's stage file edited, at its review),
# `build-repo-saved` (that change saved in the yard),
# `build-gap` (a flow that differs from the repository's, as the head says),
# `build-gap-alone` (one that only the yard has), `build-gap-apply` (the files
# that differ), `build-gap-file` (the first of them open at its review),
# `build-gap-take` (what going back to the repository changes),
# `build-command-card` (the script's command proposed and Save pressed) and
# `build-role` (a stage's role, `max` and `pace`), `build-flow-review` (a stage
# added with its text, at the review of a flow other depots follow),
# `build-flow-saved` (that saved), `build-flow-refused` (that save refused as
# stale), `build-typed` (the
# design flow, a flow of a bead type, in Build, with the "+" after each
# stage), `build-typed-added` (a stage added there, dashed and proposed),
# `crew-context` (the
# yardmaster's conversation with the member's context drawer open on its
# Role tab, over the pane), `crew-prime` (that drawer on its Prime tab,
# listing the yard's Prime answer), `keys`
# (the cheatsheet open over an open card), `about` (the About card open over the yardmaster's
# conversation, naming footplate's version and the kept yardr's),
# `about-missing` (that card with no yardr on the machine), `feedback` (the
# Feedback form open over the yardmaster's conversation, with a message
# typed, against a capture of this machine's that stands in for
# PostHog), `search`, `search-none` and `search-old` (the search box over
# that conversation: things of all four kinds found, nothing found, and a
# yard from before the call), `reactions` (the
# conversation with the parties' reactions under three mails),
# `reactions-hover` (that
# conversation with the bar of reactions to tap floating over one mail),
# `reactions-zoom` (that bar with the pointer on one emoji),
# `reply` (the conversation with replies among its mails, each head
# saying which mail it answers), `replying` (that conversation with the
# pointer on its last letter and the line over the box naming it, as Reply
# leaves it), `notice` (the conversation with the notice a flows view that did not
# answer leaves under the mail), `drawer` (the conversation with the
# bead its chip names open in the drawer beside it), `delivery` (the
# yard row open on a hook delivery whose photo the yard holds, with a
# document it did not take under the photo), `screen` (the
# yardmaster's screen open in the window's main area, as its Screen control
# opens it, read every two seconds), `screen-live` (the same followed on
# the yard's stream, with Type in its head), `screen-typing` (that one while
# its keys go to the pane), `screen-typing-refused` (that one after a key the
# yard did not type), `screen-hosted` (that pane on a hosted yard from before
# it served the screen down the link from its edge, which refuses the
# read as such, saying the screen is read on the yard's machine, with
# no Screen offered), `screen-refused` (that pane on a yard that
# refuses the read in many words, which wrap inside it),
# `screen-stopped` (that pane on a session that ended after the first
# read: its last lines, with "Not updating" in the head) and
# `screen-wide` (that pane on a pane wider than the window, scrolled to
# the end of its lines).
# With no state the first
# screen is shot, as ever.
# The switch's yardr answers canned JSON, so the status row draws the
# same on every shot, and a release's version to --version, which the
# About card shows.
# The picture goes to the file named, else to footplate-shot.png under a
# fresh directory of its own; its path is printed at the end either way.
# Every run provisions a fresh container and builds footplate in it; the
# container is removed when the shot ends, so a shot leaves nothing behind
# but the picture. The container is capped at 4 CPUs (and CARGO_BUILD_JOBS=4)
# so other builds can run beside a shot; SHOT_CPUS overrides that cap.
# Cargo's home lives in a volume every shot shares, and
# each checkout keeps its own build tree in another, so a checkout's first
# shot builds for minutes and its later ones only rebuild what changed. One
# shared build tree would shoot another checkout's binary: cargo takes a
# package as fresh from its sources' mtimes, not their contents. A
# checkout's release, X11 shot and page cage proof keep trees of their own
# in these volumes too, which a shot leaves alone.
# SHOT_IMAGE names another Debian image than debian:13, the release's, as
# `SHOT_IMAGE=debian:sid` for a system whose WPE WebKit has WPEPlatform
# (docs/design/2026-12-16-footplate-fpfs-linux-page-view.md). Such an image
# also gets bubblewrap for WebKit's sandbox, the docker profile that lets
# bubblewrap make its namespaces (seccomp, AppArmor and the masked /proc
# relaxed), and builds in a volume of its own, so its build never lands in
# Debian 13's tree.
set -e

caller=$PWD
# The states src/shot.rs serves, read from its own list: scripts/shot-states.sh
# sets `states` and is_state, so a state added there is served here at once.
shot_rs=$(dirname "$0")/../src/shot.rs
. "$(dirname "$0")/shot-states.sh"
state=""
# Several states and a directory: every argument but the last is a state,
# shot in the order given into the one container. `shots` lists them, and
# stays empty for the one-state forms below, which are as they ever were.
shots=""
shot_dir=""
if [ $# -ge 3 ]; then
    while [ $# -gt 1 ]; do
        if ! is_state "$1"; then
            echo "shot-linux.sh: no such state: $1 ($states)" >&2
            exit 2
        fi
        shots="$shots $1"
        shift
    done
    shot_dir=$1
    shift
    case "$shot_dir" in
        /*) ;;
        *) shot_dir=$caller/$shot_dir ;;
    esac
elif [ $# -ge 2 ]; then
    if is_state "$1"; then
        state=$1
        shift
    else
        echo "shot-linux.sh: no such state: $1 ($states)" >&2
        exit 2
    fi
elif [ $# -eq 1 ] && is_state "$1"; then
    state=$1
    shift
fi
# No file: one under a fresh directory of its own. Every builder on
# this Mac shares /tmp, and under one fixed name there two shots at once
# would overwrite each other, and a note could carry another bead's picture.
# The path is printed at the end, as with an argument.
if [ -z "$shots" ]; then
    out=${1:-$(mktemp -d)/footplate-shot.png}
    case "$out" in
        /*) ;;
        *) out=$caller/$out ;;
    esac
fi
cd "$(dirname "$0")/.."
root=$PWD
. ./scripts/linux-container.sh
# SHOT_SIZE is two positive whole numbers joined by an x, as
# scripts/shot-mac.sh takes it.
size=${SHOT_SIZE:-1280x800}
case "$size" in
    *[!0123456789x]*)
        echo "shot-linux.sh: SHOT_SIZE must be WIDTHxHEIGHT using positive integers" >&2
        exit 2
        ;;
esac
if ! printf '%s\n' "$size" | LC_ALL=C grep -E -q '^[1-9][0-9]*x[1-9][0-9]*$'; then
    echo "shot-linux.sh: SHOT_SIZE must be WIDTHxHEIGHT using positive integers" >&2
    exit 2
fi
width=${size%x*}
height=${size#*x}
# SHOT_LOOK draws the window in that look instead of the desktop's: light
# or dark, as the settings name them. Empty is the desktop's, as ever.
look=${SHOT_LOOK:-}
case "$look" in ""|light|dark) ;; *)
    echo "shot-linux.sh: SHOT_LOOK must be light or dark" >&2
    exit 2
    ;;
esac
# SHOT_TEXT draws the window at that text size, 11 to 20 as the settings
# name them. Empty is the usual 14, as ever.
text=${SHOT_TEXT:-}
case "$text" in
    ""|11|12|13|14|15|16|17|18|19|20) ;;
    *)
        echo "shot-linux.sh: SHOT_TEXT must be 11 to 20" >&2
        exit 2
        ;;
esac
# SHOT_TRAY shoots closing the window under sway (docs/window.md "Closing
# the window"), in the one-state form alone: `with` starts waybar, whose
# tray module is the StatusNotifierWatcher and the host, in footplate's
# session bus; `without` starts none. The window is shot as ever, then
# closed with `swaymsg kill` and shot again (`<out>-closed.png`), and the
# script says whether footplate still runs. With the tray, the item's
# Activate is then sent over D-Bus, as a click on it sends it, and the
# window that comes back is shot (`<out>-shown.png`).
tray=${SHOT_TRAY:-}
case "$tray" in ""|with|without) ;; *)
    echo "shot-linux.sh: SHOT_TRAY must be with or without" >&2
    exit 2
    ;;
esac
if [ -n "$tray" ] && [ -n "$shots" ]; then
    echo "shot-linux.sh: SHOT_TRAY shoots one state" >&2
    exit 2
fi
# The states that write their own settings (OWN_SETTINGS, src/shot.rs) carry
# no text size in them, so one asked of them would be dropped without a word:
# it is refused here, before any container is touched. A run of several
# states asks it of each, so one refused state fails the run before any
# build.
for refused in $state $shots; do
    if [ -n "$text" ] && writes_own_settings "$refused"; then
        echo "shot-linux.sh: SHOT_TEXT is not read for the $refused state, which writes its own settings: shoot it at the usual text size" >&2
        exit 2
    fi
done
if ! command -v docker >/dev/null 2>&1; then
    echo "shot-linux.sh: docker is not on PATH" >&2
    exit 1
fi

# The trees one checkout keeps in the volumes, for the live list below: a
# shot's own, a release's (scripts/release.sh), the X11 shot's
# (scripts/shot-x11.sh) and the page cage's proof's
# (scripts/test-page-cage-linux.sh). One not named here goes at once.
checkout_trees() {
    _tree=$(tree_name "$1")
    printf '%s\nrelease-%s\nx11-%s\npage-cage-%s\n' "$_tree" "$_tree" "$_tree" "$_tree"
}
# One container per checkout, from its directory's name: two builders' shots
# never share one, and a container always looks at the checkout that made it.
# SHOT_CONTAINER names another one. The container is removed when the shot
# ends; cargo's home lives in a volume every shot shares instead, so each
# build warms from the last one's registry, and the build trees live in
# another volume with one directory per checkout, so no shot builds or runs
# another checkout's binary.
suffix=$(basename "$root")
suffix=$(printf '%s' "$suffix" | tr -c 'a-zA-Z0-9_.-' '-' | tr 'A-Z' 'a-z')
image=${SHOT_IMAGE:-debian:13}
cargo_vol=footplate-shot-cargo
if [ "$image" = debian:13 ]; then
    name=${SHOT_CONTAINER:-footplate-shot-$suffix}
    target_vol=footplate-shot-target
    docker_opts=""
    image_pkgs=""
    image_bins=""
else
    # Cargo's home is shared (the toolchain and the registry are the same on
    # any Debian of the arch); the build tree is the image's own.
    image_tag=$(printf '%s' "$image" | tr -c 'a-zA-Z0-9_.-' '-' | tr 'A-Z' 'a-z')
    name=${SHOT_CONTAINER:-footplate-shot-$suffix-$image_tag}
    target_vol=footplate-shot-target-$image_tag
    docker_opts="--security-opt seccomp=unconfined --security-opt systempaths=unconfined --security-opt apparmor=unconfined"
    image_pkgs=" bubblewrap"
    image_bins=" bwrap"
fi
# The checkout's own build tree under the shared target volume. The hash of
# the checkout's path keeps two checkouts with the same directory name
# apart; only the registry and git checkouts in cargo's home are still
# shared, and cargo locks those.
tree=$(tree_name "$root")
target_dir=/target/$tree
target_marker=/target/.shot-active/$tree-$$
live_file=/target/.shot-live-$$

# The shot leaves nothing behind: the container goes when the script ends,
# however it ends.
cleanup() {
    # Let later shots prune this tree once this shot has finished using it.
    docker exec "$name" rm -f "$target_marker" >/dev/null 2>&1 || true
    docker exec "$name" rm -f "$live_file" >/dev/null 2>&1 || true
    docker rm -f "$name" >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

# Beyond the build's own packages, which the provisioning brings itself,
# the shot wants the compositor's (sway, grim, seatd), Vulkan's (the
# loader, the software driver, vulkaninfo to say which driver answers) and
# fonts, so the window's words are drawn as words and not as boxes: one
# for text, and one for emoji, which mail and reactions carry. WPE WebKit
# too: Debian 13's has no WPEPlatform, so the Pages shots show the sentence a
# Linux system with WPE says over Open, as `src/wpe.rs` reads it; another
# image's (SHOT_IMAGE) may draw, with bubblewrap for its sandbox.
platform=""
cpus=${SHOT_CPUS:-4}
cargo_home=/cargo
extra_bins="sway grim seatd vulkaninfo dbus-run-session$image_bins"
extra_pkgs="sway grim seatd mesa-vulkan-drivers libvulkan1 vulkan-tools dbus fonts-dejavu-core fonts-noto-color-emoji libwpewebkit-2.0-1$image_pkgs"
if [ "$tray" = with ]; then
    extra_bins="$extra_bins waybar"
    extra_pkgs="$extra_pkgs waybar"
fi
linux_provision "$name"
echo "shot-linux.sh: container $name of $image, volumes $cargo_vol $target_vol" >&2

# Build trees of checkouts long gone are pruned before building: each costs
# GBs no shot will warm from. The depot's live checkouts go to the helper,
# so a removed checkout's tree goes at once; a live checkout's tree keeps
# the 7-day rule. Never this shot's own or another active shot's, and the
# helper says what went.
live_arg=""
if live_paths=$(git -C "$root" worktree list --porcelain 2>/dev/null); then
    live_names=$(printf '%s\n' "$live_paths" | sed -n 's/^worktree //p' | {
        while IFS= read -r live_checkout; do
            [ -n "$live_checkout" ] || continue
            checkout_trees "$live_checkout"
        done
        # This checkout runs this shot, so it is live even where git did
        # not list it.
        checkout_trees "$root"
    })
    if [ -n "$live_names" ] \
        && printf '%s\n' "$live_names" | docker exec -i "$name" sh -c "cat > $live_file" >/dev/null 2>&1; then
        live_arg=$live_file
    else
        echo "shot-linux.sh: could not write the live list; pruning as before" >&2
    fi
else
    echo "shot-linux.sh: could not list the depot's checkouts; pruning as before" >&2
fi
if [ -n "$live_arg" ]; then
    docker exec "$name" sh /src/scripts/shot-linux-prune.sh /target "$target_dir" "$target_marker" shot-linux.sh "$live_arg" >&2
    docker exec "$name" rm -f "$live_arg" >/dev/null 2>&1 || true
else
    docker exec "$name" sh /src/scripts/shot-linux-prune.sh /target "$target_dir" "$target_marker" >&2
fi

docker exec "$name" sh -c 'cd /src && /cargo/bin/cargo build --locked' >&2

# seatd lends the device-less session its seat; sway will not start without
# one.
docker exec "$name" sh -c 'mkdir -p /run/user/1000 /tmp/shots && chown shot:shot /run/user/1000 /tmp/shots && chmod 700 /run/user/1000
    if ! { [ -f /tmp/shots/seatd.pid ] && kill -0 "$(cat /tmp/shots/seatd.pid)" 2>/dev/null; }; then
        seatd -u shot -g shot >/tmp/shots/seatd.log 2>&1 & echo $! > /tmp/shots/seatd.pid
        sleep 1
    fi' >&2
docker exec "$name" sh -c "printf 'output HEADLESS-1 resolution %sx%s\nxwayland disable\n' '$width' '$height' > /tmp/shots/sway-config && chown shot:shot /tmp/shots/sway-config" >&2
if ! docker exec "$name" sh -c '{ [ -f /tmp/shots/sway.pid ] && kill -0 "$(cat /tmp/shots/sway.pid)" 2>/dev/null; }'; then
    docker exec "$name" sh -c 'rm -f /run/user/1000/sway-ipc.*.sock; su shot -c "WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 XDG_RUNTIME_DIR=/run/user/1000 sway -c /tmp/shots/sway-config >/tmp/shots/sway.log 2>&1 & echo \$!" > /tmp/shots/sway.pid' >&2
    sleep 5
fi

# shoot_state <state> <out>: one footplate launched in the running sway with
# that state, shot until its frame settles, and the picture copied to <out>.
# Everything above is once a run; this is once a state, so a run of several
# states pays for one container, one build and one sway.
shoot_state() {
    state=$1
    out=$2
    # The pidfile holds dbus-run-session's PID. Stop its Footplate child first:
    # the last state's window, where this run shot one.
    docker exec "$name" sh /src/scripts/shot-linux-stop.sh /tmp/shots/footplate.pid >&2

    # The window opens against a throwaway home, as docs/yards.md's "Trying the
    # setup without touching your yard" has it: nothing of this yard's socket or
    # pairing is in reach. VK_ICD_FILENAMES leaves lavapipe as the only Vulkan
    # driver, so the picture is drawn in software and says so. A state opens it
    # against a fake yard serving that state instead, which the debug build
    # alone reads; empty, the first screen is shot.
    # Under SHOT_TRAY footplate starts through tray-session.sh, in the same
    # session bus: it keeps the bus's address for the D-Bus call below, names
    # sway's socket as sway would, and with the tray starts waybar first,
    # then becomes footplate.
    launch=""
    if [ -n "$tray" ]; then
        launch="sh /tmp/shots/tray-session.sh"
        docker exec -i "$name" sh -c 'cat > /tmp/shots/waybar.json' <<'JSON'
{"layer": "top", "height": 28, "modules-right": ["tray"], "tray": {"icon-size": 22}}
JSON
        {
            echo '#!/bin/sh'
            echo 'echo "$DBUS_SESSION_BUS_ADDRESS" > /tmp/shots/tray-bus'
            # What sway tells what it starts; footplate starts outside it here.
            echo 'SWAYSOCK=$(ls /run/user/1000/sway-ipc.*.sock | head -n 1); export SWAYSOCK'
            if [ "$tray" = with ]; then
                echo 'waybar -c /tmp/shots/waybar.json >/tmp/shots/waybar.log 2>&1 &'
                echo 'sleep 3'
            fi
            echo 'exec "$@"'
        } | docker exec -i "$name" sh -c 'cat > /tmp/shots/tray-session.sh && rm -f /tmp/shots/tray-bus'
    fi
    # Whether the state writes its own settings, asked here since the
    # container's script has no list to ask.
    own=""
    if writes_own_settings "$state"; then own=1; fi
    docker exec -e "SHOT_OWN=$own" -e "SHOT_LOOK=$look" -e "SHOT_TEXT=$text" -e "SHOT_LAUNCH=$launch" "$name" sh -c 'export XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1
    export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
    scratch=$(mktemp -d /tmp/shots/scratch.XXXXXX)
    # config/footplate is made here, since the settings file written below
    # goes into it, and a write into a directory that is not there is lost.
    mkdir -p "$scratch/home" "$scratch/config/footplate" "$scratch/data"
    chown -R shot:shot "$scratch"
    echo "$scratch" > /tmp/shots/last-scratch
    # The yardr of the shot, where the installer puts it: doctor and
    # status answer canned JSON, so the status row draws the same on
    # every shot. Stopped says nothing runs; every other state says the
    # yard runs, and none but yard-start-at-login-on starts at login.
    bin="$scratch/home/.local/bin"
    mkdir -p "$bin"
    printf "%s\n" "#!/bin/sh" "# yardr for a shot alone: doctor, status, edge and settings answer canned JSON, and --version the version of a release." "# Anything else is refused: a shot takes no click." "D=\$(dirname \"\$0\")" "case \"\$1\" in" "doctor) cat \"\$D/doctor.json\" ;;" "status) [ -f \"\$D/status.json\" ] || { echo \"{\\\"error\\\":\\\"no yard here yet\\\"}\"; exit 2; }; cat \"\$D/status.json\" ;;" "edge) echo \"{\\\"connected\\\": false}\" ;;" "--version) echo \"v0.14.0 (cbceebd22919)\" ;;" "settings) case \"\$2\" in get) cat \"\$D/settings-get.json\" ;; set) echo {} ;; *) echo \"{\\\"error\\\":\\\"a shot takes no settings \$2\\\"}\"; exit 1 ;; esac ;;" "*) echo \"{\\\"error\\\":\\\"a shot takes no \$1\\\"}\"; exit 1 ;;" "esac" > "$bin/yardr"
    chmod +x "$bin/yardr"
    printf "%s\n" "{\"yard\": false, \"machine\": []}" > "$bin/doctor.json"
    printf "%s\n" "[{\"key\": \"operator_style\", \"value\": \"show\", \"from\": \"set\"}, {\"key\": \"operator_note\", \"value\": \"I review every merge myself\", \"from\": \"set\"}]" > "$bin/settings-get.json"
    case "'"$state"'" in stopped|setup) up=false ;; *) up=true ;; esac
    case "'"$state"'" in yard-start-at-login-on) login=true ;; *) login=false ;; esac
    # The first screens stand where no yard was made: status finds none there.
    case "'"$state"'" in welcome*|refusal|hosted|setup-copy|setup-making) status=no-yard.json ;; *) status=status.json ;; esac
    printf "%s\n" "{\"home\": \"/tmp/shot-yard\", \"name\": \"shot\", \"operator\": \"Jo\", \"server\": {\"running\": $up, \"cli_build\": \"shot\"}, \"daemon\": {\"running\": $up, \"pid\": 0, \"service\": {\"supported\": true, \"manager\": \"systemd\", \"name\": \"dev.yardr.shot\", \"file\": \"/tmp/shot.service\", \"installed\": $login, \"loaded\": false}}, \"herdr_login_service\": {\"supported\": true, \"manager\": \"systemd\", \"name\": \"dev.herdr.shot\", \"file\": \"/tmp/shot-herdr.service\", \"installed\": $login, \"loaded\": false}, \"web\": {\"views\": [], \"service\": {\"supported\": true, \"manager\": \"systemd\", \"name\": \"dev.yardr.shot-web\", \"file\": \"/tmp/shot-web.service\", \"installed\": false, \"loaded\": false}}}" > "$bin/$status"
    # A yard at an address opens from the settings: one far yard, open.
    # The rename shot opens that same far yard, with its form open in
    # its card. A look or a text size for the shot rides in the same
    # file where one is asked for. A state that writes its own settings
    # (OWN_SETTINGS, src/shot.rs) refuses a file that stands, so none is
    # written where SHOT_OWN says it is one: the look is its to read from
    # SHOT_LOOK in the window environment, and a text size was refused above.
    shot_settings=""
    if [ -n "$SHOT_LOOK" ]; then shot_settings="\"look\": \"$SHOT_LOOK\""; fi
    if [ -n "$SHOT_TEXT" ]; then
        if [ -n "$shot_settings" ]; then shot_settings="$shot_settings, "; fi
        shot_settings="$shot_settings\"text\": $SHOT_TEXT"
    fi
    if [ -n "$shot_settings" ]; then shot_json=", $shot_settings"; else shot_json=""; fi
    if [ "'"$state"'" = far ] || [ "'"$state"'" = settings-yards-rename ]; then printf "%s\n" "{\"yards\": [{\"name\": \"far\", \"address\": \"https://yard.example.net\", \"token_file\": \"far.token\"}], \"open\": \"far\"$shot_json}" > "$scratch/config/footplate/settings.json"; fi
    if [ -n "$shot_settings" ] && [ -z "$SHOT_OWN" ] && [ "'"$state"'" != far ] && [ "'"$state"'" != settings-yards-rename ]; then printf "%s\n" "{$shot_settings}" > "$scratch/config/footplate/settings.json"; fi
    chown -R shot:shot "$scratch"
    su shot -c "HOME=$scratch/home XDG_CONFIG_HOME=$scratch/config XDG_DATA_HOME=$scratch/data YARDR_HOME=$scratch/yard PATH=$scratch/home/.local/bin:/usr/bin:/bin XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json SHOT_LOOK='$SHOT_LOOK' FOOTPLATE_SHOT='"$state"' dbus-run-session -- $SHOT_LAUNCH '"$target_dir"'/debug/footplate >$scratch/footplate.log 2>&1 & echo \$!" > /tmp/shots/footplate.pid' >&2

    # The window is waited for, not slept for: sway's tree names it by app_id.
    # Three seconds past that, the first paint is up, and grim shoots until
    # the frame settles.
    i=0
    while [ "$i" -lt 45 ]; do
        if docker exec "$name" sh -c 'SWAYSOCK=$(ls /run/user/1000/sway-ipc.*.sock | head -n 1); su shot -c "XDG_RUNTIME_DIR=/run/user/1000 SWAYSOCK=$SWAYSOCK swaymsg -t get_tree"' 2>/dev/null | grep -q '"app_id"'; then
            break
        fi
        i=$((i + 1))
        sleep 2
    done
    if [ "$i" -ge 45 ]; then
        echo "shot-linux.sh: no window in 90 seconds; footplate's log:" >&2
        docker exec "$name" sh -c 'cat "$(cat /tmp/shots/last-scratch)/footplate.log"' >&2
        exit 1
    fi
    sleep 3
    # The first paint is not the settled frame: under load the card's bead
    # read answers after grim's first shot, so shoot until two frames in a row
    # agree (grim's bytes are deterministic for identical pixels: two shots of
    # a settled window cmp equal). A round compares two frames; at most ten
    # rounds, then the last frame is kept with a warning, since a loaded
    # machine must still get a picture.
    docker exec "$name" sh -c 'su shot -c "XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 grim /tmp/shots/footplate.png"' >&2
    docker exec "$name" sh -c 'cp /tmp/shots/footplate.png /tmp/shots/prev.png' >&2
    i=0
    settled=0
    while [ "$i" -lt 10 ]; do
        sleep 1
        docker exec "$name" sh -c 'su shot -c "XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 grim /tmp/shots/footplate.png"' >&2
        i=$((i + 1))
        if docker exec "$name" cmp -s /tmp/shots/prev.png /tmp/shots/footplate.png; then
            settled=1
            break
        fi
        docker exec "$name" sh -c 'cp /tmp/shots/footplate.png /tmp/shots/prev.png' >&2
    done
    if [ "$settled" -eq 0 ]; then
        echo "shot-linux.sh: frame never settled after 10 tries; look at the picture" >&2
    fi
    docker cp "$name:/tmp/shots/footplate.png" "$out"
}

# grim_settled <out>: the screen shot until two frames in a row agree, or
# the fifth, and copied to <out>.
grim_settled() {
    grim_cmd='su shot -c "XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 grim /tmp/shots/footplate.png"'
    docker exec "$name" sh -c "$grim_cmd && cp /tmp/shots/footplate.png /tmp/shots/prev.png" >&2
    i=0
    while [ "$i" -lt 5 ]; do
        sleep 1
        docker exec "$name" sh -c "$grim_cmd" >&2
        i=$((i + 1))
        if docker exec "$name" cmp -s /tmp/shots/prev.png /tmp/shots/footplate.png; then
            break
        fi
        docker exec "$name" cp /tmp/shots/footplate.png /tmp/shots/prev.png >&2
    done
    docker cp "$name:/tmp/shots/footplate.png" "$1"
}

# footplate_runs: whether a process called footplate runs in the container.
footplate_runs() {
    docker exec "$name" sh -c 'for comm in /proc/[0-9]*/comm; do [ "$(cat "$comm" 2>/dev/null)" = footplate ] && exit 0; done; exit 1'
}

# tray_steps <out>: the window shot by shoot_state is closed as a person
# closes it, by sway's kill, shot, and with the tray brought back by the
# item's Activate and shot again.
tray_steps() {
    base=${1%.png}
    swaymsg='SWAYSOCK=$(ls /run/user/1000/sway-ipc.*.sock | head -n 1); su shot -c "XDG_RUNTIME_DIR=/run/user/1000 SWAYSOCK=$SWAYSOCK swaymsg'
    docker exec "$name" sh -c "$swaymsg kill\"" >&2
    sleep 3
    if footplate_runs; then
        echo "shot-linux.sh: footplate still runs after the close" >&2
    else
        echo "shot-linux.sh: footplate quit at the close" >&2
    fi
    grim_settled "$base-closed.png"
    echo "$base-closed.png"
    [ "$tray" = with ] || return 0
    # ksni names the item org.kde.StatusNotifierItem-<pid>-<n> on the bus.
    bus='DBUS_SESSION_BUS_ADDRESS=$(cat /tmp/shots/tray-bus); export DBUS_SESSION_BUS_ADDRESS;'
    item=$(docker exec "$name" su shot -c "$bus dbus-send --session --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.ListNames" \
        | grep -o 'org\.kde\.StatusNotifierItem-[0-9-]*' | head -n 1)
    if [ -z "$item" ]; then
        echo "shot-linux.sh: no tray item on the bus; footplate's log:" >&2
        docker exec "$name" sh -c 'cat "$(cat /tmp/shots/last-scratch)/footplate.log"' >&2
        exit 1
    fi
    echo "shot-linux.sh: Activate on $item" >&2
    docker exec "$name" su shot -c "$bus dbus-send --session --type=method_call --dest=$item /StatusNotifierItem org.kde.StatusNotifierItem.Activate int32:0 int32:0" >&2
    sleep 3
    # What footplate said of the close and the show, where it said anything.
    docker exec "$name" sh -c 'grep "^footplate: \(closing\|the window\)" "$(cat /tmp/shots/last-scratch)/footplate.log"' >&2 || true
    grim_settled "$base-shown.png"
    echo "$base-shown.png"
}

if [ -z "$shots" ]; then
    shoot_state "$state" "$out"
    echo "$out"
    if [ -n "$tray" ]; then
        tray_steps "$out"
    fi
else
    mkdir -p "$shot_dir"
    for shot in $shots; do
        shoot_state "$shot" "$shot_dir/$shot.png"
    done
    # Each picture's path on its own line, once all are shot.
    for shot in $shots; do
        echo "$shot_dir/$shot.png"
    done
fi
