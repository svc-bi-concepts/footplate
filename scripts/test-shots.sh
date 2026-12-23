#!/bin/sh
# Runs every test of the shot scripts (scripts/test-shot-*.sh) side by side:
# one after the other they take about half a minute. The glob takes in the
# next such test, so there is no list to edit. A test that exits 77 cannot
# run on this system and is skipped; any other failure is printed with its
# whole output once all have ended.
set -eu

script_dir=$(CDPATH='' cd "$(dirname "$0")" && pwd)
out=$(mktemp -d)
pids=
cleanup() {
    rm -rf "${out:?}"
}
trap cleanup EXIT
# The tests still running end too, and each cleans up after itself.
trap 'kill $pids 2>/dev/null || true; exit 1' HUP INT TERM

set -- "$script_dir"/test-shot-*.sh
if [ ! -e "$1" ]; then
    echo "test-shots.sh: no scripts/test-shot-*.sh to run" >&2
    exit 1
fi
for test in "$@"; do
    sh "$test" < /dev/null > "$out/${test##*/}.log" 2>&1 &
    pids="$pids $!"
done
passed=0
failed=0
for pid in $pids; do
    name=${1##*/}
    shift
    code=0
    wait "$pid" || code=$?
    case $code in
        0) passed=$((passed + 1)) ;;
        77) echo "test-shots.sh: skipped $name: $(tail -n 1 "$out/$name.log")" ;;
        *)
            failed=$((failed + 1))
            : > "$out/$name.failed"
            ;;
    esac
done
for mark in "$out"/*.failed; do
    [ -e "$mark" ] || continue
    name=${mark##*/}
    name=${name%.failed}
    echo "test-shots.sh: $name failed:" >&2
    cat "$out/$name.log" >&2
done
if [ "$failed" -gt 0 ]; then
    exit 1
fi
echo "test-shots.sh: pass, $passed ok"
