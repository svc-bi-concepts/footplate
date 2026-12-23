#!/bin/sh
# The real footplate window on this Mac, isolated from the session it is run
# from: env -i with only what the run needs, its own home, config, data and
# temp in one short directory (the fake yard's socket lives there, and a unix
# socket path is capped at 104 bytes), the canned yardr of
# scripts/shot-linux.sh on PATH ahead of the system's, and a fake yard
# serving the state (src/shot.rs, a debug build's alone). Nothing of the
# caller's yard is in reach. What it started is stopped by pid, and its
# directory removed, when it ends. Run it on the Mac, from anywhere in the
# checkout.
#
#   scripts/shot-mac.sh <state> <light|dark> <out.png> [binary] [seconds]
#       takes a picture of the window with screencapture and quits it.
#   scripts/shot-mac.sh <state> <light|dark> hold [binary]
#       leaves the window up for trying by hand (drag it by its top,
#       double-click there); quit it with cmd+q.
#
#   state    a FOOTPLATE_SHOT state, as docs/building.md names them (yardmaster, crew, ...)
#   binary   default: target/debug/footplate under the checkout
#   seconds  how long the window stands before the picture (default 4)
#
# SHOT_SIZE=<width>x<height> in the environment opens the window at that size
# in pixels (the window's floor is 624x418; 1200x800 is the other usual one).
# The window sizes itself, since a shot here drives no pointer to drag it
# larger; empty is its usual 960x640. Every shot moves the real pointer beside
# the window (never a corner or the Dock) so gpui-pre does not hover under
# wherever the pointer happens to rest; anyone at this Mac will see it move.
#
# In the environment too, for any state: FOOTPLATE_SHOT_TEXT=<11 to 20> (the
# text at that size), FOOTPLATE_SHOT_OTHER=1 (the window as a system that is
# no Mac has it, so under a title bar of its own here) and
# FOOTPLATE_SHOT_HINTS=1 (the key hints drawn).
#
# The display is woken if it sleeps and held awake for as long as this runs
# (caffeinate -d -u). On a Mac that asks for no password a sleeping display is
# what reads as a locked screen: the session says it is locked, with
# loginwindow in front, while the display is off, and says so no longer once
# it wakes. Where the session is still locked with the display awake (one that
# asks for a password), every window is occluded and gpui stops painting one,
# and no process can be brought forward, so the script stops with that said:
# the picture would be the first frame the window drew (the away screen), with
# the traffic lights grey. The window is brought to the front before the
# picture, key, so that its traffic lights are coloured: shoot one at a time,
# since a second shot would take the key window from the first.
set -eu

caller=$PWD
# The states src/shot.rs serves, read from its own list: scripts/shot-states.sh
# sets `states` and is_state, so a state added there is served here at once.
shot_rs=$(dirname "$0")/../src/shot.rs
. "$(dirname "$0")/shot-states.sh"
if [ $# -lt 3 ]; then
    echo "shot-mac.sh: usage: shot-mac.sh <state> <light|dark> <out.png|hold> [binary] [seconds]" >&2
    exit 2
fi
state=$1
look=$2
out=$3
want_bin=${4:-}
wait_s=${5:-4}
if ! is_state "$state"; then
    echo "shot-mac.sh: no such state: $state ($states)" >&2
    exit 2
fi
case "$look" in light|dark) ;; *)
    echo "shot-mac.sh: the look must be light or dark" >&2
    exit 2
    ;;
esac
# SHOT_SIZE is two positive whole numbers joined by an x, as
# scripts/shot-linux.sh takes it. grep reads a value line by line and is
# content with one line right, so a value of several is refused before it:
# the window (size_from, src/shot.rs) takes the whole value, finds no size in
# it, and opens at its default without a word. A case does it, since ^ and $
# stand at each line of a value even when grep -z reads it whole.
size=${SHOT_SIZE:-}
nl='
'
case "$size" in
    *"$nl"*)
        echo "shot-mac.sh: SHOT_SIZE must be WIDTHxHEIGHT using positive integers" >&2
        exit 2
        ;;
esac
if [ -n "$size" ] && ! printf '%s\n' "$size" | grep -E -q '^[1-9][0-9]*x[1-9][0-9]*$'; then
    echo "shot-mac.sh: SHOT_SIZE must be WIDTHxHEIGHT using positive integers" >&2
    exit 2
fi
# No hold file: hold leaves the window up, it names no picture.
case "$out" in
    /*|hold) ;;
    *) out=$caller/$out ;;
esac
cd "$(dirname "$0")/.."
root=$PWD
bin=${want_bin:-$root/target/debug/footplate}

T=$(mktemp -d /tmp/fp-shot.XXXXXX)
pid=""
awake=""
cleanup() {
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    if [ -n "$awake" ]; then
        kill "$awake" 2>/dev/null || true
        wait "$awake" 2>/dev/null || true
    fi
    rm -rf "${T:?}"
}
trap cleanup EXIT INT TERM

# The display is woken if it sleeps and kept awake for as long as this runs:
# -u wakes it, -d keeps it from going to sleep again in the middle of a wait,
# and -w ends both with this script where the trap cannot run (kill -9).
caffeinate -d -u -w $$ &
awake=$!

mkdir -p "$T/home/.local/bin" "$T/config/footplate/bin" "$T/data" "$T/tmp" "$T/yard"
bin_dir="$T/home/.local/bin"
cp "$root/scripts/shot-yardr.sh" "$bin_dir/yardr"
chmod +x "$bin_dir/yardr"
printf '%s\n' '{"yard": false, "machine": []}' > "$bin_dir/doctor.json"
printf '%s\n' '[{"key": "operator_style", "value": "show", "from": "set"}, {"key": "operator_note", "value": "I review every merge myself", "from": "set"}]' > "$bin_dir/settings-get.json"
# The yard starts at login on the yard-start-at-login-on shot alone.
case "$state" in stopped|setup) up=false ;; *) up=true ;; esac
case "$state" in yard-start-at-login-on) login=true ;; *) login=false ;; esac
printf '%s\n' '{"home": "/tmp/shot-yard", "name": "shot", "operator": "Jo", "server": {"running": '"$up"', "cli_build": "shot"}, "daemon": {"running": '"$up"', "pid": 0, "service": {"supported": true, "manager": "launchd", "name": "dev.yardr.shot", "file": "/tmp/shot.plist", "installed": '"$login"', "loaded": false}}, "herdr_login_service": {"supported": true, "manager": "launchd", "name": "dev.herdr.shot", "file": "/tmp/shot-herdr.plist", "installed": '"$login"', "loaded": false}, "web": {"views": [], "service": {"supported": true, "manager": "launchd", "name": "dev.yardr.shot-web", "file": "/tmp/shot-web.plist", "installed": false, "loaded": false}}}' > "$bin_dir/status.json"
# The folders of the demo's depots (serve_depots in src/shot.rs), so that one
# can be edited: empty repositories, and two plain folders.
if [ "$state" = demo ]; then
    mkdir -p "$T/home/Projects/drafts" "$T/home/Projects/notes"
    for name in footplate signalbox yardr; do
        git init -q "$T/home/Projects/$name"
        git -C "$T/home/Projects/$name" symbolic-ref HEAD refs/heads/main
    done
fi
# The look is the window's own setting, so the system's stays as it is. An
# absolute XDG_CONFIG_HOME wins over ~/Library on macOS. A yard at an address
# opens from the settings: one far yard, open, with the look in the same file,
# as scripts/shot-linux.sh writes it. A state that writes its own settings
# (src/shot.rs) gets no file here, since it refuses one that stands; it reads
# the look from SHOT_LOOK instead.
case "$state" in
    far|settings-yards-rename)
        printf '{"yards": [{"name": "far", "address": "https://yard.example.net", "token_file": "far.token"}], "open": "far", "look": "%s"}\n' "$look" > "$T/config/footplate/settings.json"
        ;;
    away|demo|switcher|switcher-shut|switcher-many|switcher-member|member-pair|signedout|screen-hosted|pages-edge|page-unset|page-unset-many|mail-edge|yard-connection-edge|yard-depots-far|yard-shell-cards-far|yard-shell-cards-far-confirm|yard-shell-cards-far-on) ;;
    *)
        printf '{"look": "%s"}\n' "$look" > "$T/config/footplate/settings.json"
        ;;
esac

# The window's number: its process's windows, which CoreGraphics lists
# without any permission. Onscreen reads 1. With "park" after a pid it reads
# that window's kCGWindowBounds and warps the real pointer beside it (24 pt
# left of its left edge at its vertical middle, or 24 pt right of its right
# edge where that would be within 48 pt of the screen's left edge, avoiding
# screen corners and the Dock). With pid 0 and "park WxH" it parks beside
# where a centered WxH window will open on the primary display before footplate
# launches, since gpui-pre reads the pointer once at Window::new and never
# updates it on CGWarpMouseCursorPosition alone. With "front" after the process
# it brings that process forward instead, which needs no permission either, so
# that its window is the key one: a window started from a shell is not, and a
# window that is not draws its traffic lights grey. Since macOS 14 a request
# to bring another process forward is dropped, though the call answers true,
# unless an application makes it, so the tool becomes one first. It exits 1
# when the process is not frontmost two seconds after.
if [ "$out" != hold ]; then
    cat > "$T/winid.swift" <<'EOF'
import Cocoa
guard CommandLine.arguments.count > 1, let pid = Int32(CommandLine.arguments[1]) else { exit(2) }
let mode = CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : ""
func visibleBounds(on display: CGDirectDisplayID) -> CGRect? {
    let key = NSDeviceDescriptionKey("NSScreenNumber")
    guard let screen = NSScreen.screens.first(where: {
        ($0.deviceDescription[key] as? NSNumber)?.uint32Value == display
    }) else { return nil }
    let quartz = CGDisplayBounds(display)
    let frame = screen.frame
    let visible = screen.visibleFrame
    // NSScreen uses a bottom-left origin; CoreGraphics uses a top-left one.
    return CGRect(
        x: quartz.minX + visible.minX - frame.minX,
        y: quartz.minY + frame.maxY - visible.maxY,
        width: visible.width,
        height: visible.height
    )
}
func park(beside rect: CGRect, on display: CGDirectDisplayID) -> Int32 {
    let screen = CGDisplayBounds(display)
    let leftX = rect.minX - 24
    let y = rect.midY
    let left = CGPoint(x: leftX, y: y)
    let right = CGPoint(x: rect.maxX + 24, y: y)
    let preferred = leftX < screen.minX + 48 ? [right, left] : [left, right]
    // A side Dock can cover the preferred point, so try the other side if the
    // visible frame excludes it.
    guard let point = visibleBounds(on: display).flatMap({ bounds in
        preferred.first(where: { bounds.contains($0) })
    }) else { return 1 }
    return CGWarpMouseCursorPosition(point) == .success ? 0 : 1
}
if mode == "front" {
    _ = NSApplication.shared
    guard let app = NSRunningApplication(processIdentifier: pid) else { exit(1) }
    _ = app.activate(options: [])
    for _ in 0..<20 {
        if app.isActive { exit(0) }
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
    }
    exit(1)
}
if mode == "park" && pid == 0 {
    let dims = (CommandLine.arguments.count > 3 ? CommandLine.arguments[3] : "960x640").split(separator: "x")
    let w = dims.count == 2 ? (Double(dims[0]) ?? 960) : 960
    let h = dims.count == 2 ? (Double(dims[1]) ?? 640) : 640
    let display = CGMainDisplayID()
    let screen = CGDisplayBounds(display)
    // Match gpui-pre's Bounds::centered on the primary display's visible frame
    // (Cocoa y grows up; CG y grows down from screen.maxY).
    let visible: CGRect
    if let primary = NSScreen.screens.first {
        let vf = primary.visibleFrame
        visible = CGRect(x: vf.minX, y: screen.height - vf.maxY, width: vf.width, height: vf.height)
    } else {
        visible = screen
    }
    let rect = CGRect(x: visible.midX - w / 2, y: visible.midY - h / 2, width: w, height: h)
    exit(park(beside: rect, on: display))
}
let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
if mode == "park" {
    for w in list where (w[kCGWindowOwnerPID as String] as? Int32) == pid {
        let layer = w[kCGWindowLayer as String] as? Int ?? -1
        let onscreen = (w[kCGWindowIsOnscreen as String] as? Bool) == true
        guard layer == 0, onscreen,
              let dict = w[kCGWindowBounds as String] as? NSDictionary,
              let rect = CGRect(dictionaryRepresentation: dict) else { continue }
        var display = CGMainDisplayID()
        var found = CGMainDisplayID()
        var count: UInt32 = 0
        if CGGetDisplaysWithRect(rect, 1, &found, &count) == .success && count > 0 {
            display = found
        }
        exit(park(beside: rect, on: display))
    }
    exit(1)
}
for w in list where (w[kCGWindowOwnerPID as String] as? Int32) == pid {
    print("\(w[kCGWindowNumber as String] ?? "?")\t\(w[kCGWindowLayer as String] ?? "?")\t\(w[kCGWindowIsOnscreen as String] ?? false)")
}
EOF
    swiftc -O "$T/winid.swift" -o "$T/winid"
    if ! "$T/winid" 0 park "${size:-960x640}"; then
        echo "shot-mac.sh: could not move the pointer before opening footplate" >&2
        exit 1
    fi
fi

# The run sees nothing of the caller's: no YARDR_*, no agent socket, a PATH of
# its own directory and the system's. The fake yard knows the login "shot".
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
    FOOTPLATE_SHOT_TEXT="$shot_text" \
    FOOTPLATE_SHOT_OTHER="$shot_other" \
    FOOTPLATE_SHOT_HINTS="$shot_hints" \
    FOOTPLATE_SHOT="$state" \
    "$bin" > "$T/footplate.log" 2>&1 &
pid=$!

if [ "$out" = hold ]; then
    echo "shot-mac.sh: footplate (pid $pid) is up in $T; cmd+q quits it" >&2
    wait "$pid" || true
    pid=""
    exit 0
fi

# The window is waited for, not slept for.
num=""
i=0
while [ "$i" -lt 120 ]; do
    if ! kill -0 "$pid" 2>/dev/null; then
        echo "shot-mac.sh: footplate exited; its log:" >&2
        cat "$T/footplate.log" >&2
        exit 1
    fi
    num=$("$T/winid" "$pid" | awk -F'\t' '$2 == 0 && ($3 == "1" || $3 == "true") { print $1; exit }')
    if [ -n "$num" ]; then
        break
    fi
    i=$((i + 1))
    sleep 0.5
done
if [ -z "$num" ]; then
    echo "shot-mac.sh: no window in 60 seconds; its log:" >&2
    cat "$T/footplate.log" >&2
    exit 1
fi
# Park the real pointer beside the window before bringing it forward, so
# gpui-pre does not hover whatever sits under a resting pointer.
if ! "$T/winid" "$pid" park; then
    echo "shot-mac.sh: could not move the pointer beside footplate's window" >&2
    exit 1
fi
# Forward before the wait, so the window has drawn itself as the key one by
# the picture. Where it cannot be brought forward the picture would show its
# traffic lights grey, so there is none.
if ! "$T/winid" "$pid" front; then
    echo "shot-mac.sh: footplate did not come to the front, so its window is not the key one (is the screen locked?)" >&2
    exit 1
fi
sleep "$wait_s"
screencapture -l"$num" -o "$out"
echo "$out"
