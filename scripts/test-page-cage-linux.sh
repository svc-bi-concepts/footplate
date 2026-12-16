#!/bin/sh
# The page cage's proof on Linux (design footplate-fpfs, section 3.5): draws
# src/fixtures/page-cage.html in footplate's WPE page view under the kept
# page's cage, with no window, and counts everything that got out. footplate
# does the work itself (src/cage_proof/linux.rs, src/netns.rs): it enters a
# user, network and mount namespace of its own, makes a TUN device the
# default route of both families and counts every packet bound off the
# machine, answers every lookup on 127.0.0.1:53, and hears each counter's
# control first. This runs it, after the layout check: scripts/page-layout.c
# compiled against the installed WPE headers must print what `footplate
# --page-layout` prints of footplate's copies. No root; the gate does not run
# it; a new WPE WebKit, libsoup, GLib, bubblewrap or xdg-dbus-proxy build
# does (docs/building.md).
#
#   scripts/test-page-cage-linux.sh [shot.png]
#
# On Linux it needs WPE WebKit 2.54 with its headers, bubblewrap, a C
# compiler, pkg-config, /dev/net/tun and unprivileged user namespaces. On a
# Mac it runs itself in a debian:sid container (PAGE_CAGE_IMAGE names
# another Debian image) started with what bubblewrap needs and the TUN
# device, and copies the shot out. .github/workflows/linux.yml (page_cage)
# runs it in archlinux on x86_64.
#
# Prints what was read of WPE and the packages, the self-checks and every
# row and count, and exits 0 only where every row held and every count is
# zero but the link's residue (ask 41785), which it records at the link
# rows' listeners and at the dead proxy apart, with the line to add to
# PROVED_WPE in src/wpe.rs. FOOTPLATE_PAGE_CAGE_BREAK takes belts off to show
# the proof failing without them (proxy, route, download-policy, download).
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
    target_dir=/target/page-cage-$suffix
    platform=""
    cpus=${PAGE_CAGE_CPUS:-6}
    docker_opts="--security-opt seccomp=unconfined --security-opt systempaths=unconfined --security-opt apparmor=unconfined --device /dev/net/tun"
    extra_bins="bwrap xdg-dbus-proxy"
    extra_pkgs="libwpewebkit-2.0-1 libwpewebkit-2.0-dev bubblewrap xdg-dbus-proxy"
    trap 'docker rm -f "$name" >/dev/null 2>&1 || true' EXIT
    linux_provision "$name"
    docker exec "$name" sh -c "mkdir -p $target_dir && chown shot:shot $target_dir"
    status=0
    docker exec -u shot -e FOOTPLATE_PAGE_CAGE_BREAK="${FOOTPLATE_PAGE_CAGE_BREAK:-}" \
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
program=${CARGO_TARGET_DIR:-target}/debug/footplate
cargo build --locked --quiet

# The layout check: footplate's #[repr(C)] copies against the headers.
work=$(mktemp -d)
cc scripts/page-layout.c $(pkg-config --cflags --libs wpe-platform-2.0) -o "$work/page-layout"
"$work/page-layout" >"$work/headers.txt"
"$program" --page-layout >"$work/footplate.txt"
if ! diff "$work/headers.txt" "$work/footplate.txt"; then
    echo "test-page-cage-linux: FAIL: footplate's copies of WPE's structs differ from the installed headers (above: < headers, > footplate)" >&2
    exit 1
fi
echo "layout  $(wc -l <"$work/headers.txt" | tr -d ' ') sizes and offsets match the installed headers"

# A run that hangs is ended, and fails.
status=0
FOOTPLATE_PAGE_CAGE_LINUX="$shot" timeout 300 "$program" || status=$?
if [ -s "$shot" ]; then
    echo "shot: $shot"
fi
if [ "$status" -ne 0 ]; then
    echo "test-page-cage-linux: FAIL ($status)" >&2
    exit 1
fi
echo "test-page-cage-linux: PASS"
