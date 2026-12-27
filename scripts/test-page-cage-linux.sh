#!/bin/sh
# The page cage's proof on Linux (design footplate-fpfs, section 3.5): draws
# src/fixtures/page-cage.html in footplate's WPE page view under the kept
# page's cage, with no window, and counts everything that got out. footplate
# does the work itself (src/cage_proof/linux.rs, src/netns.rs): it enters a
# user, network and mount namespace of its own, makes the namespace's own
# loopback device the default route of both families and counts every packet
# bound off the machine, answers every lookup on 127.0.0.1:53, hears each
# counter's control first, and runs the layout check (`footplate
# --page-layout`), which asks the installed WPE itself whether footplate's
# copies of its structs fit. This starts it as `footplate --page-proof`, the
# flag footplate itself runs on a build not proved (it then keeps a pass; this
# keeps none). No root; the gate does not run it; a new WPE WebKit, libsoup,
# GLib, bubblewrap or xdg-dbus-proxy build does (docs/building.md).
#
#   scripts/test-page-cage-linux.sh [shot.png]
#
# PAGE_CAGE_PROFILE=release runs a release build: the proof is the same.
#
# On Linux the proof needs WPE WebKit 2.54, bubblewrap, unprivileged user
# namespaces and a kernel with packet sockets; this script also needs what
# footplate is built with. On a Mac it runs itself in a debian:sid container
# (PAGE_CAGE_IMAGE names another Debian image) started with what bubblewrap
# needs, and copies the shot out. .github/workflows/linux.yml (page_cage) runs
# it in archlinux on x86_64.
#
# Prints what was read of WPE and the packages, the self-checks and every
# row and count, and exits 0 only where every row held and every count is
# zero but the link's residue (ask 41785), which it records at the link
# rows' listeners and at the dead proxy apart, with the line to add to
# PROVED_WPE in src/wpe.rs. FOOTPLATE_PAGE_CAGE_BREAK takes belts off to show
# the proof failing without them (proxy, route, drop,
# layout, download-policy, download).
set -e
cd "$(dirname "$0")/.."

shot=$1

case "$(uname -s)" in
Linux) ;;
Darwin)
    . scripts/linux-container.sh
    root=$PWD
    image=${PAGE_CAGE_IMAGE:-debian:sid}
    tag=$(printf '%s' "$image" | tr -c 'a-zA-Z0-9_.-' '-' | tr 'A-Z' 'a-z')
    suffix=$(basename "$root" | tr -c 'a-zA-Z0-9_.-' '-' | tr 'A-Z' 'a-z')
    name=footplate-page-cage-$suffix
    cargo_vol=footplate-shot-cargo
    target_vol=footplate-shot-target-$tag
    cargo_home=/cargo
    # A tree of this checkout's own in the volume of a shot of this image,
    # which that shot's live list names, and a marker while it builds, for a
    # checkout that still runs an older shot script
    # (scripts/shot-linux-prune.sh).
    tree=page-cage-$(tree_name "$root")
    target_dir=/target/$tree
    marker=/target/.shot-active/$tree-$$
    platform=""
    cpus=${PAGE_CAGE_CPUS:-4}
    docker_opts="--security-opt seccomp=unconfined --security-opt systempaths=unconfined --security-opt apparmor=unconfined"
    extra_bins="bwrap xdg-dbus-proxy"
    extra_pkgs="libwpewebkit-2.0-1 libgles2 bubblewrap xdg-dbus-proxy"
    cleanup() {
        docker exec "$name" rm -f "$marker" >/dev/null 2>&1 || true
        docker rm -f "$name" >/dev/null 2>&1 || true
    }
    trap cleanup EXIT
    trap 'exit 1' HUP INT TERM
    linux_provision "$name"
    docker exec "$name" sh -c "mkdir -p /target/.shot-active && touch $marker"
    docker exec "$name" sh -c "mkdir -p $target_dir && chown shot:shot $target_dir"
    status=0
    docker exec -u shot -e FOOTPLATE_PAGE_CAGE_BREAK="${FOOTPLATE_PAGE_CAGE_BREAK:-}" \
        -e PAGE_CAGE_PROFILE="${PAGE_CAGE_PROFILE:-}" \
        "$name" sh /src/scripts/test-page-cage-linux.sh /tmp/page-cage.png || status=$?
    if [ -z "$shot" ]; then
        shot=$(mktemp -d)/page-cage.png
    fi
    if docker cp "$name:/tmp/page-cage.png" "$shot" >/dev/null 2>&1; then
        echo "shot: $shot ($(file -b "$shot"))"
    fi
    exit "$status"
    ;;
*)
    echo "test-page-cage-linux: the proof is Linux's (WPE WebKit); on a Mac it runs in a container" >&2
    exit 2
    ;;
esac

if [ -z "$shot" ]; then
    shot=$(mktemp -d)/page-cage.png
fi
export PATH="$HOME/.cargo/bin:$PATH"
case "${PAGE_CAGE_PROFILE:-debug}" in
release)
    program=${CARGO_TARGET_DIR:-target}/release/footplate
    cargo build --locked --quiet --release
    ;;
*)
    program=${CARGO_TARGET_DIR:-target}/debug/footplate
    cargo build --locked --quiet
    ;;
esac

# A run that hangs is ended, and fails.
status=0
timeout 300 "$program" --page-proof "$shot" || status=$?
if [ -s "$shot" ]; then
    echo "shot: $shot"
fi
if [ "$status" -ne 0 ]; then
    echo "test-page-cage-linux: FAIL ($status)" >&2
    exit 1
fi
echo "test-page-cage-linux: PASS"
