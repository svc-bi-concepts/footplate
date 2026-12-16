#!/bin/sh
# The page cage's proof (design footplate-yk75, section 3.4): draws
# src/fixtures/page-cage.html in footplate's web view under the kept page's
# cage, and counts every lookup, connection and datagram that got out, on
# listeners of its own (src/cage_proof.rs says how). It needs a Mac with a
# screen, logged in and not locked, or a Windows desktop with the Microsoft
# Edge WebView2 Runtime (in Git Bash there), and it changes nothing of the
# system's: no sudo. The gate does not run it; a change to src/webview.rs, a
# move of gpui, a new WebKit build or a new WebView2 runtime does
# (docs/building.md). .github/workflows/windows.yml runs it on its runner
# where asked (page_cage), and keeps what it said with the run.
#
#   scripts/test-page-cage.sh [shot.png]
#
# Prints the macOS version and WebKit build, or the WebView2 runtime, the
# self-checks and every row and count, and exits 0 only where every row held
# and every count is zero but the two accepted residues (WebRTC's STUN
# datagrams and a link's activation's connections, asks 41265 and 41268),
# which it records, with the line to add to PROVED_WEBKIT or PROVED_WEBVIEW2
# in src/webview.rs. The shot of the window (on Windows, the web view's own
# picture) goes to the path given, else to a folder of its own whose path is
# printed.
set -e
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

case "$(uname -s)" in
Darwin) program=target/debug/footplate ;;
MINGW* | MSYS* | CYGWIN*) program=target/debug/footplate.exe ;;
*)
    echo "test-page-cage: the proof is a Mac's (WKWebView) or Windows's (WebView2)" >&2
    exit 2
    ;;
esac

shot=$1
if [ -z "$shot" ]; then
    shot=$(mktemp -d)/page-cage.png
fi

cargo build --locked --quiet
# A run that hangs (a page that never loads, a window never drawn) is
# ended, and fails.
FOOTPLATE_PAGE_CAGE="$shot" "$program" &
pid=$!
(sleep 90 && kill "$pid" 2>/dev/null) &
watchdog=$!
status=0
wait "$pid" || status=$?
kill "$watchdog" 2>/dev/null || true
wait "$watchdog" 2>/dev/null || true
if [ -s "$shot" ]; then
    if command -v file >/dev/null 2>&1; then
        echo "shot: $shot ($(file -b "$shot"))"
    else
        echo "shot: $shot"
    fi
else
    echo "test-page-cage: no shot was taken" >&2
fi
if [ "$status" -ne 0 ]; then
    echo "test-page-cage: FAIL ($status)" >&2
    exit 1
fi
echo "test-page-cage: PASS"
