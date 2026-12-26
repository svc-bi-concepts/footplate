#!/bin/sh
# A shot state drawn off screen to a PNG: the window of scripts/shot-mac.sh
# with nothing put on the screen, no pointer moved and no screen recorded,
# for a Mac whose screen cannot be shot or is in use, and for a Linux machine
# with no docker for scripts/shot-linux.sh. The window is drawn by gpui's
# headless renderer with the system's own text system (the ignored test
# a_shot_state_is_drawn_to_a_png in src/shot.rs), at twice its size in
# pixels as a Retina display has it. What the system draws itself is not in
# the picture: the traffic lights, a web view's page.
# On Linux it needs no display either: it draws in software, with Mesa's
# Vulkan driver (lavapipe, Debian's mesa-vulkan-drivers) unless
# VK_ICD_FILENAMES names another, and the window is a Linux one.
#
#   scripts/shot-png.sh <state> <light|dark> <out.png> [milliseconds]
#
#   state         a FOOTPLATE_SHOT state, as docs/building.md names them
#   milliseconds  how long the window stands before the picture (default 2500);
#                 the picture is then taken once its frame holds still
#
# SHOT_SIZE=<width>x<height> in the environment draws the window at that size
# (its usual one is 960x640). SHOT_BIN names the test binary; without it the
# script builds it (cargo test --no-run), which takes a build's time once and
# no time when nothing changed. Several run side by side: each has a
# directory and a fake yard of its own.
#
# In the environment too, for any state: FOOTPLATE_SHOT_TEXT=<11 to 20> (the
# text at that size), FOOTPLATE_SHOT_OTHER=1 (the window as a system that is
# no Mac has it) and FOOTPLATE_SHOT_HINTS=1 (the key hints drawn), as
# scripts/shot-mac.sh and scripts/shot-linux.sh take them; and here alone
# FOOTPLATE_SHOT_HOVER=<debug selector>, which puts the window's pointer over
# the middle of that element and lets it rest until a tooltip shows, with
# FOOTPLATE_SHOT_PRESS=1 to hold the button down there. A selector that is
# not drawn fails the picture, by its name; one that is drawn but covered, or
# scrolled out of its pane, does not: the pointer is over what covers it.
# FOOTPLATE_SHOT_STEP=advanced|login|code|folder|work|yards|refused|left poses the setup state at
# another step of the first run, with its defaults open, with a second yard listed, or left at
# the login over the stopped yard it made. On settings-yards-rename,
# FOOTPLATE_SHOT_STEP=remove asks the question before the yard is taken off the list. On switcher-many,
# FOOTPLATE_SHOT_STEP=beads|activity|name|machine is what its yards stand by.
set -eu

caller=$PWD
shot_rs=$(dirname "$0")/../src/shot.rs
. "$(dirname "$0")/shot-states.sh"
if [ $# -lt 3 ]; then
    echo "shot-png.sh: usage: shot-png.sh <state> <light|dark> <out.png> [milliseconds]" >&2
    exit 2
fi
state=$1
look=$2
out=$3
wait_ms=${4:-2500}
if ! is_state "$state"; then
    echo "shot-png.sh: no such state: $state ($states)" >&2
    exit 2
fi
case "$look" in light|dark) ;; *)
    echo "shot-png.sh: the look must be light or dark" >&2
    exit 2
    ;;
esac
size=${SHOT_SIZE:-}
if [ -n "$size" ] && ! printf '%s\n' "$size" | grep -E -q '^[1-9][0-9]*x[1-9][0-9]*$'; then
    echo "shot-png.sh: SHOT_SIZE must be WIDTHxHEIGHT using positive integers" >&2
    exit 2
fi
if ! printf '%s\n' "$wait_ms" | grep -E -q '^(0|[1-9][0-9]*)$'; then
    echo "shot-png.sh: the wait must be a whole number of milliseconds" >&2
    exit 2
fi
case "$out" in /*) ;; *) out=$caller/$out ;; esac
cd "$(dirname "$0")/.."
root=$PWD

# Who starts what at login there, as the canned status below says it.
manager=launchd
unit=plist
icd=
if [ "$(uname -s)" = Linux ]; then
    manager=systemd
    unit=service
    # Mesa's software driver alone, so that every machine draws the same.
    # Its file has the machine's architecture in its name on some systems.
    icd=${VK_ICD_FILENAMES:-}
    if [ -z "$icd" ]; then
        for file in /usr/share/vulkan/icd.d/lvp_icd*.json /etc/vulkan/icd.d/lvp_icd*.json; do
            if [ -f "$file" ]; then
                icd=$file
                break
            fi
        done
    fi
    if [ ! -f "$icd" ]; then
        echo "shot-png.sh: no software Vulkan driver (${icd:-lvp_icd*.json}): Debian has it in mesa-vulkan-drivers" >&2
        exit 1
    fi
fi

bin=${SHOT_BIN:-}
if [ -z "$bin" ]; then
    # rustup installs into the home, which not every session has on PATH.
    PATH="$HOME/.cargo/bin:$PATH"
    if ! command -v cargo >/dev/null 2>&1; then
        echo "shot-png.sh: cargo is not on PATH, and SHOT_BIN names no test binary" >&2
        exit 1
    fi
    bin=$(cargo test --no-run --bin footplate --message-format=json-render-diagnostics \
        | sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -1)
fi
if [ -z "$bin" ] || [ ! -x "$bin" ]; then
    echo "shot-png.sh: no test binary (cargo test --no-run --bin footplate)" >&2
    exit 1
fi

# The run leaves nothing behind, however it ends: the window's process goes
# first, so that it writes nothing into a folder that is being removed.
T=
drawing=
cleanup() {
    if [ -n "$drawing" ]; then
        kill "$drawing" 2>/dev/null || true
        wait "$drawing" 2>/dev/null || true
    fi
    [ -z "$T" ] || rm -rf "${T:?}"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
T=$(mktemp -d /tmp/fp-png.XXXXXX)

# The same isolated run scripts/shot-mac.sh makes: a home, a config and a
# yard of its own, and the canned yardr ahead of the system's.
mkdir -p "$T/home/.local/bin" "$T/config/footplate/bin" "$T/data" "$T/tmp" "$T/yard"
bin_dir="$T/home/.local/bin"
cp "$root/scripts/shot-yardr.sh" "$bin_dir/yardr"
chmod +x "$bin_dir/yardr"
printf '%s\n' '{"yard": false, "machine": []}' > "$bin_dir/doctor.json"
printf '%s\n' '[{"key": "operator_style", "value": "show", "from": "set"}, {"key": "operator_note", "value": "I review every merge myself", "from": "set"}]' > "$bin_dir/settings-get.json"
case "$state" in stopped|setup) up=false ;; *) up=true ;; esac
case "$state" in yard-start-at-login-on) login=true ;; *) login=false ;; esac
printf '%s\n' '{"home": "/tmp/shot-yard", "name": "shot", "operator": "Jo", "server": {"running": '"$up"', "cli_build": "shot"}, "daemon": {"running": '"$up"', "pid": 0, "service": {"supported": true, "manager": "'"$manager"'", "name": "dev.yardr.shot", "file": "/tmp/shot.'"$unit"'", "installed": '"$login"', "loaded": false}}, "herdr_login_service": {"supported": true, "manager": "'"$manager"'", "name": "dev.herdr.shot", "file": "/tmp/shot-herdr.'"$unit"'", "installed": '"$login"', "loaded": false}, "web": {"views": [], "service": {"supported": true, "manager": "'"$manager"'", "name": "dev.yardr.shot-web", "file": "/tmp/shot-web.'"$unit"'", "installed": false, "loaded": false}}}' > "$bin_dir/status.json"
case "$state" in
    far|settings-yards-rename)
        printf '{"yards": [{"name": "far", "address": "https://yard.example.net", "token_file": "far.token"}], "open": "far", "look": "%s"}\n' "$look" > "$T/config/footplate/settings.json"
        ;;
    *)
        # A state that writes its own settings refuses a file that stands.
        if ! writes_own_settings "$state"; then
            printf '{"look": "%s"}\n' "$look" > "$T/config/footplate/settings.json"
        fi
        ;;
esac

env -i \
    HOME="$T/home" \
    USER=shot \
    LOGNAME=shot \
    XDG_CONFIG_HOME="$T/config" \
    XDG_DATA_HOME="$T/data" \
    YARDR_HOME="$T/yard" \
    TMPDIR="$T/tmp" \
    PATH="$T/home/.local/bin:/usr/bin:/bin" \
    SHOT_LOOK="$look" \
    SHOT_SIZE="$size" \
    SHOT_OUT="$out" \
    SHOT_WAIT="$wait_ms" \
    FOOTPLATE_SHOT_TEXT="$shot_text" \
    FOOTPLATE_SHOT_OTHER="$shot_other" \
    FOOTPLATE_SHOT_HINTS="$shot_hints" \
    FOOTPLATE_SHOT_HOVER="${FOOTPLATE_SHOT_HOVER:-}" \
    FOOTPLATE_SHOT_PRESS="${FOOTPLATE_SHOT_PRESS:-}" \
    FOOTPLATE_SHOT_STEP="${FOOTPLATE_SHOT_STEP:-}" \
    FOOTPLATE_SHOT="$state" \
    VK_ICD_FILENAMES="$icd" \
    "$bin" --ignored --exact shot::picture::a_shot_state_is_drawn_to_a_png --test-threads=1 --nocapture \
    > "$T/run.log" 2>&1 &
drawing=$!
# Two minutes past the wait asked for, in tenths of a second: a picture takes
# seconds, and one that hangs would hold the session that asked for it.
left=$((1200 + wait_ms / 100))
while kill -0 "$drawing" 2>/dev/null; do
    if [ "$left" -le 0 ]; then
        echo "shot-png.sh: no picture after two minutes; its log:" >&2
        cat "$T/run.log" >&2
        exit 1
    fi
    left=$((left - 1))
    sleep 0.1
done
code=0
wait "$drawing" || code=$?
drawing=
if [ "$code" -ne 0 ]; then
    echo "shot-png.sh: the picture was not drawn; its log:" >&2
    cat "$T/run.log" >&2
    exit 1
fi
# A frame that never held still is a picture all the same. The test's own
# line stands before the words on theirs.
sed -n 's/.*\(shot: the frame.*\)/\1/p' "$T/run.log" >&2
echo "$out"
