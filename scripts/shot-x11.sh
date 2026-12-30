#!/bin/sh
# A picture of footplate's window under X11, for its icon: the Debian
# container of scripts/shot-linux.sh holds Xvfb with icewm, whose taskbar
# draws each window's `_NET_WM_ICON`, and footplate's first screen (no yard)
# runs in it against a throwaway home. The picture is the whole screen, the
# taskbar along its foot; beside it, footplate's log and what xprop reads of
# the window's icon are printed on stderr. gpui draws through Mesa's
# software Vulkan (lavapipe), as in shot-linux.sh.
# Run it on the Mac: `scripts/shot-x11.sh [output.png]`.
set -e

caller=$PWD
out=${1:-$(mktemp -d)/footplate-x11.png}
case "$out" in
    /*) ;;
    *) out=$caller/$out ;;
esac
cd "$(dirname "$0")/.."
root=$PWD
. ./scripts/linux-container.sh
if ! command -v docker >/dev/null 2>&1; then
    echo "shot-x11.sh: docker is not on PATH" >&2
    exit 1
fi

suffix=$(basename "$root" | tr -c 'a-zA-Z0-9_.-' '-' | tr 'A-Z' 'a-z')
name=footplate-x11-$suffix
cargo_vol=footplate-shot-cargo
target_vol=footplate-shot-target
# A tree of this checkout's own, which a shot's live list names, and a marker
# while it is in use, for a checkout that still runs an older shot script
# (scripts/shot-linux-prune.sh).
tree=x11-$(tree_name "$root")
target_dir=/target/$tree
marker=/target/.shot-active/$tree-$$
cleanup() {
    docker exec "$name" rm -f "$marker" >/dev/null 2>&1 || true
    docker rm -f "$name" >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

platform=""
cpus=${SHOT_CPUS:-4}
cargo_home=/cargo
extra_bins="Xvfb icewm import xprop dbus-run-session"
extra_pkgs="xvfb icewm imagemagick x11-utils mesa-vulkan-drivers libvulkan1 dbus fonts-dejavu-core"
image=debian:13
docker_opts=""
linux_provision "$name"
docker exec "$name" sh -c "mkdir -p /target/.shot-active && touch $marker"

docker exec "$name" sh -c 'cd /src && /cargo/bin/cargo build --locked' >&2

docker exec "$name" sh -c 'mkdir -p /tmp/x11 && chown shot:shot /tmp/x11
    su shot -c "Xvfb :1 -screen 0 1280x800x24 >/tmp/x11/xvfb.log 2>&1 &"
    sleep 2
    su shot -c "DISPLAY=:1 HOME=/tmp/x11 icewm >/tmp/x11/icewm.log 2>&1 &"
    sleep 2' >&2

# No WAYLAND_DISPLAY: gpui opens its X11 window on DISPLAY.
docker exec "$name" sh -c 'mkdir -p /tmp/x11/home /tmp/x11/config /tmp/x11/data && chown -R shot:shot /tmp/x11
    su shot -c "DISPLAY=:1 HOME=/tmp/x11/home XDG_CONFIG_HOME=/tmp/x11/config XDG_DATA_HOME=/tmp/x11/data YARDR_HOME=/tmp/x11/yard PATH=/usr/bin:/bin VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json dbus-run-session -- '"$target_dir"'/debug/footplate >/tmp/x11/footplate.log 2>&1 &"' >&2

# The window is waited for on the window manager's client list, then the
# icon on the window, then a few seconds for the first paint.
i=0
while [ "$i" -lt 45 ]; do
    if docker exec "$name" sh -c 'DISPLAY=:1 xprop -root _NET_CLIENT_LIST' 2>/dev/null | grep -q 'window id'; then
        break
    fi
    i=$((i + 1))
    sleep 2
done
if [ "$i" -ge 45 ]; then
    echo "shot-x11.sh: no window in 90 seconds; footplate's log:" >&2
    docker exec "$name" cat /tmp/x11/footplate.log >&2
    exit 1
fi
sleep 5
docker exec "$name" sh -c 'export DISPLAY=:1
    for id in $(xprop -root _NET_CLIENT_LIST | sed "s/.*# //; s/,//g"); do
        echo "window $id:"
        xprop -id "$id" WM_CLASS _NET_WM_PID
        xprop -id "$id" _NET_WM_ICON | head -c 120; echo
    done
    echo "footplate log:"; cat /tmp/x11/footplate.log' >&2
docker exec "$name" sh -c 'DISPLAY=:1 import -window root /tmp/x11/shot.png' >&2
docker cp "$name:/tmp/x11/shot.png" "$out"
echo "$out"
