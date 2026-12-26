#!/bin/sh
# shot-png.sh refuses what it cannot draw in words, hands its run the state,
# the look and the size, and leaves no process and no folder behind, however
# it ends. The test binary, uname and the Vulkan driver are stand-ins, so this
# draws nothing and needs no display, no driver and no build, on any system.
set -eu

script_dir=$(CDPATH='' cd "$(dirname "$0")" && pwd)
script=$script_dir/shot-png.sh
tmp=$(mktemp -d)
running=
cleanup() {
    [ -z "$running" ] || kill "$running" 2>/dev/null || true
    rm -rf "${tmp:?}"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
mkdir -p "$tmp/bin" "$tmp/home"

fail() {
    echo "test-shot-png.sh: $1" >&2
    exit 1
}

printf '#!/bin/sh\necho "$MOCK_SYSTEM"\n' > "$tmp/bin/uname"
# The stand-in for the test binary: it notes what the run gave it, beside
# itself, since env -i leaves it no other place, then does what `mode` says.
cat > "$tmp/bin/footplate" <<'MOCK_FOOTPLATE'
#!/bin/sh
{
    echo "pid=$$"
    echo "folder=${HOME%/home}"
    echo "asked=$FOOTPLATE_SHOT $SHOT_LOOK $SHOT_SIZE $SHOT_WAIT"
    echo "driver=$VK_ICD_FILENAMES"
    echo "settings=$(cat "$XDG_CONFIG_HOME/footplate/settings.json")"
    echo "manager=$(grep -o '"manager": "[a-z]*"' "$HOME/.local/bin/status.json" | sort -u)"
    echo "yard=$(env | grep '^YARDR_' | grep -v '^YARDR_HOME=')"
} > "$0.part"
mv "$0.part" "$0.log"
case "$(cat "$0.mode")" in
    draw) echo picture > "$SHOT_OUT" ;;
    moving) echo picture > "$SHOT_OUT"; echo 'test a_shot_state ... shot: the frame never held still; look at the picture' ;;
    fail) echo 'the renderer said no'; exit 101 ;;
    hang) echo 'still at it'; exec /bin/sleep 60 ;;
esac
MOCK_FOOTPLATE
chmod +x "$tmp/bin/uname" "$tmp/bin/footplate"
: > "$tmp/lvp_icd.json"

export MOCK_SYSTEM=Linux VK_ICD_FILENAMES="$tmp/lvp_icd.json" SHOT_BIN="$tmp/bin/footplate"
export YARDR_BEAD=not-for-the-window
unset SHOT_SIZE FOOTPLATE_SHOT_TEXT FOOTPLATE_SHOT_OTHER FOOTPLATE_SHOT_HINTS
unset FOOTPLATE_SHOT_HOVER FOOTPLATE_SHOT_PRESS
PATH="$tmp/bin:$PATH"
export PATH

# shoot <mode> <exit> <words> [arguments]: a run in that mode ends so and
# says that. A variable for one run is exported in a subshell around it, never
# put in front of the call: a Mac's sh keeps one set in front of a function for
# every run after it. `|| exit 1` ends the test with a check that failed there.
shoot() {
    echo "$1" > "$tmp/bin/footplate.mode"
    want=$2
    words=$3
    shift 3
    rm -f "$tmp/bin/footplate.log" "$tmp/shot.png"
    code=0
    said=$("$script" "$@" 2>&1) || code=$?
    [ "$code" -eq "$want" ] || fail "'$*' ended in $code, not $want: $said"
    case "$said" in *"$words"*) ;; *) fail "'$*' did not say '$words': $said" ;; esac
}
noted() {
    grep -F -x -q -- "$1" "$tmp/bin/footplate.log" || fail "the run lacks '$1': $(cat "$tmp/bin/footplate.log")"
}
# The run that just ended left neither its folder nor its process.
nothing_left() {
    folder=$(sed -n 's/^folder=//p' "$tmp/bin/footplate.log")
    pid=$(sed -n 's/^pid=//p' "$tmp/bin/footplate.log")
    case "$folder" in /tmp/fp-png.*) ;; *) fail "$1 ran in '$folder'" ;; esac
    [ ! -e "$folder" ] || fail "$1 left $folder"
    ! kill -0 "$pid" 2>/dev/null || fail "$1 left process $pid"
}

# Refused before anything runs.
shoot draw 2 'no such state: nowhere' nowhere dark "$tmp/shot.png"
shoot draw 2 'light or dark' plain grey "$tmp/shot.png"
(export SHOT_SIZE=wide; shoot draw 2 'WIDTHxHEIGHT' plain dark "$tmp/shot.png") || exit 1
shoot draw 2 'whole number of milliseconds' plain dark "$tmp/shot.png" 2.5s
(export VK_ICD_FILENAMES="$tmp/none.json"; shoot draw 1 'mesa-vulkan-drivers' plain dark "$tmp/shot.png") || exit 1
# A PATH with what the script needs up to there, and no cargo in it.
mkdir "$tmp/few"
for tool in sh dirname basename sed tr grep; do
    ln -s "$(command -v "$tool")" "$tmp/few/$tool"
done
ln -s "$tmp/bin/uname" "$tmp/few/uname"
code=0
said=$(SHOT_BIN='' HOME=$tmp/home PATH=$tmp/few "$tmp/few/sh" "$script" plain dark "$tmp/shot.png" 2>&1) || code=$?
[ "$code" -eq 1 ] || fail "a shot with no cargo ended in $code: $said"
case "$said" in *'cargo is not on PATH'*) ;; *) fail "a shot with no cargo said: $said" ;; esac
[ ! -e "$tmp/bin/footplate.log" ] || fail "a refused shot ran the binary"

# A picture: what the run is given, on each system.
(export SHOT_SIZE=1280x860; shoot draw 0 "$tmp/shot.png" plain dark "$tmp/shot.png" 40) || exit 1
[ -f "$tmp/shot.png" ] || fail "no picture"
noted 'asked=plain dark 1280x860 40'
noted "driver=$tmp/lvp_icd.json"
noted 'settings={"look": "dark"}'
noted 'manager="manager": "systemd"'
noted 'yard='
nothing_left 'a picture'
(export MOCK_SYSTEM=Darwin VK_ICD_FILENAMES=''; shoot draw 0 "$tmp/shot.png" plain light "$tmp/shot.png") || exit 1
noted 'driver='
noted 'manager="manager": "launchd"'
nothing_left 'a picture on a Mac'
shoot moving 0 'never held still' plain dark "$tmp/shot.png"

# One that fails says why, and so does one that hangs, whose two minutes a
# sleep that returns at once makes short.
shoot fail 1 'the renderer said no' plain dark "$tmp/shot.png"
nothing_left 'a failed picture'
printf '#!/bin/sh\n' > "$tmp/bin/sleep"
chmod +x "$tmp/bin/sleep"
# Long enough for the stand-in to have noted what it was given.
shoot hang 1 'no picture after two minutes' plain dark "$tmp/shot.png"
nothing_left 'a hung picture'
rm "$tmp/bin/sleep"

# Interrupted.
echo hang > "$tmp/bin/footplate.mode"
rm -f "$tmp/bin/footplate.log"
"$script" plain dark "$tmp/shot.png" > /dev/null 2>&1 &
running=$!
n=0
while [ ! -e "$tmp/bin/footplate.log" ]; do
    n=$((n + 1))
    [ "$n" -lt 200 ] || fail "the run to interrupt never started"
    sleep 0.05
done
kill "$running"
code=0
wait "$running" || code=$?
running=
[ "$code" -ne 0 ] || fail "an interrupted shot passed"
nothing_left 'an interrupted shot'

echo "test-shot-png.sh: pass"
