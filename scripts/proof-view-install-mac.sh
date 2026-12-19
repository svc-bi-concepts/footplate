#!/bin/sh
# The Mac view install proof (footplate-g4cn, B4 of
# docs/design/2026-12-18-footplate-ge80-plugins-mac.md): times a signed
# .fpview from its download to its first frame under the cage, for each
# arm of open questions 2 and 3, then a GPU view's first frame uncaged
# with its Metal cache emptied and warm.
#
#   scripts/proof-view-install-mac.sh <footplate> <package.fpview> <test.pub> <request.json> <out>
#
# The package is served from a copy on a free loopback port. Each arm
# installs into a store of its own under the system's temporary
# directory, which is removed after. Nothing is signed. Run it from a
# terminal and again under launchd (see docs/building.md): a process a
# Developer Tool started skips the exec-time Gatekeeper check, so only
# the launchd run shows what a person's Footplate pays.
set -eu
root=$(pwd)
absolute() {
    case "$1" in
        /*) printf '%s\n' "$1" ;;
        *) printf '%s/%s\n' "$root" "$1" ;;
    esac
}
footplate=$(absolute "$1")
package=$(absolute "$2")
pub=$(absolute "$3")
request=$(absolute "$4")
mkdir "$5"
out=$(absolute "$5")
work=$(mktemp -d)
server=
cache=
cache_saved=0
cache_cleared=0
keep_work=0
cleanup() {
    result=$?
    trap - EXIT HUP INT TERM
    if [ -n "$server" ]; then
        kill "$server" 2>/dev/null || true
        wait "$server" 2>/dev/null || true
    fi
    if [ "$cache_saved" -eq 1 ]; then
        if [ -e "$cache" ] || [ -L "$cache" ]; then
            chmod -R u+w "$cache" 2>/dev/null || true
            rm -rf "$cache" || result=1
        fi
        if [ ! -e "$cache" ] && [ ! -L "$cache" ]; then
            if mv "$work/cache-aside" "$cache"; then
                cache_saved=0
            else
                echo "Could not restore the Metal cache; recover it from $work/cache-aside." >&2
                keep_work=1
                result=1
            fi
        else
            echo "Could not restore the Metal cache; recover it from $work/cache-aside." >&2
            keep_work=1
            result=1
        fi
    elif [ "$cache_cleared" -eq 1 ] && { [ -e "$cache" ] || [ -L "$cache" ]; }; then
        chmod -R u+w "$cache" 2>/dev/null || true
        rm -rf "$cache" || result=1
    fi
    if [ "$keep_work" -eq 0 ]; then
        chmod -R u+w "$work" 2>/dev/null || true
        rm -rf "$work" || result=1
    fi
    exit "$result"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
cp "$package" "$work/view.fpview"
key=$(sed -n 2p "$pub")
cd "$work"
# Keep the whole per-view cache aside: the cage clears its parent directory,
# not just Metal's com.apple.metal child.
cache="$(getconf DARWIN_USER_CACHE_DIR)dev.yardr.footplate.view.signalbox"
if [ -e "$cache" ] || [ -L "$cache" ]; then
    mv "$cache" "$work/cache-aside"
    cache_saved=1
else
    cache_cleared=1
fi

python3 -I -c '
import http.server, socketserver, sys
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
server = socketserver.TCPServer(("127.0.0.1", 0), Quiet)
print(server.server_address[1], flush=True)
server.serve_forever()' >"$work/port" 2>/dev/null &
server=$!
while [ ! -s "$work/port" ]; do sleep 0.1; done
from="http://127.0.0.1:$(cat "$work/port")/view.fpview"

failed=0
for expand in once each; do
    for quarantine in yes no; do
        store=$(mktemp -d "$work/store-$expand-$quarantine-XXXX")
        echo "== expand $expand, quarantine $quarantine" >>"$out/arms.txt"
        mkdir -m 700 "$cache"
        printf 'stale cache data\n' >"$cache/stale"
        echo "cache seeded with stale data before launch" >>"$out/arms.txt"
        if "$footplate" --view-install --key "$key" --from "$from" --store "$store" \
            --expand "$expand" --quarantine "$quarantine" --request "$request" \
            2>"$out/$expand-$quarantine.err" >>"$out/arms.txt"; then
            if [ -e "$cache" ] || [ -L "$cache" ]; then
                echo "cache remained after launch" >>"$out/arms.txt"
                failed=1
            else
                echo "cache absent after both launches" >>"$out/arms.txt"
            fi
        else
            echo "failed" >>"$out/arms.txt"
            failed=1
        fi
    done
done
[ "$failed" -eq 0 ] || exit 1

# Uncaged, from the last store expanded once. Both runs start cold because
# the caged launches and the cache preservation above leave no cache here.
installed=$(ls -d "$work"/store-once-no-*/signalbox-* | head -1)
for run in cold warm; do
    python3 -I - "$installed/Render.app/Contents/MacOS/render" "$request" "$run" \
        >>"$out/arms.txt" 2>"$out/uncaged-$run.err" <<'PY'
import json
import os
import selectors
import struct
import subprocess
import sys
import time

render, request, label = sys.argv[1:]
selector = selectors.DefaultSelector()
child = None
try:
    with open(request, "rb") as source:
        started = time.monotonic()
        child = subprocess.Popen([render], stdin=source, stdout=subprocess.PIPE)
    selector.register(child.stdout, selectors.EVENT_READ)

    def read_whole(size):
        data = bytearray()
        deadline = started + 120
        while len(data) < size:
            left = deadline - time.monotonic()
            if left <= 0 or not selector.select(left):
                raise TimeoutError("the view did not finish its first frame")
            part = os.read(child.stdout.fileno(), size - len(data))
            if not part:
                raise EOFError("the view stopped before its first frame was whole")
            data.extend(part)
        return bytes(data)

    header_size = struct.unpack("<I", read_whole(4))[0]
    if not 0 < header_size <= 1024 * 1024:
        raise ValueError("the view returned an invalid frame header")
    header = json.loads(read_whole(header_size))
    width, height = header["size"]
    pixels = width * height * 4
    if width <= 0 or height <= 0 or pixels > 128 * 1024 * 1024:
        raise ValueError("the view returned an invalid frame size")
    read_whole(pixels)
    elapsed = (time.monotonic() - started) * 1000
    status = child.wait(timeout=120)
    if status != 0:
        raise RuntimeError(f"the view exited with status {status} after its frame")
    print(f"uncaged {label}: request to first frame {width}x{height} {elapsed:.1f} ms")
finally:
    selector.close()
    if child is not None:
        if child.poll() is None:
            child.terminate()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
        child.stdout.close()
PY
done
