#!/bin/sh
# Moves a bead and edits a line from footplate's own window against a real
# yardr, in throwaway yards made for the run (src/window/tests/live_yard.rs).
#
#     scripts/live-yard.sh
#
# FOOTPLATE_REAL_YARDR names the yardr to run (else the one on the PATH),
# LIVE_YARD_BIN a test binary that is built already (else cargo builds it),
# and LIVE_YARD_TMP the folder the yards are made under (else /tmp: the path
# of a socket has to be short, which a Mac's own TMPDIR is not).
#
# Each yard has a home of its own in one fresh folder: a folder as its depot,
# one flow, a group of people and three beads. No daemon is started and the
# crew is empty but for the yardmaster of the two whose beads are asked about,
# who is mailed and never started, so no agent runs, and there is no peer, no
# edge and no listener. Everything of theirs runs under env -i, with a stand-in for each
# program that could ask a provider and a proxy that is not there, and every
# call of yardr is given --home. What the run made is taken away as it ends.
#
# The yard of the person who runs it is read before and after, where its
# server runs, and never written. Other people's work may change it meanwhile:
# then its events are looked through for the name every write here goes under.
set -eu

operator=live-yard
stem=live-yard.sh

fail() {
    echo "$stem: $1" >&2
    exit 1
}

cd "$(dirname "$0")/.."

yardr=${FOOTPLATE_REAL_YARDR:-$(command -v yardr || true)}
case "$yardr" in
    /*) [ -x "$yardr" ] || fail "$yardr is no program" ;;
    *) fail "name a yardr by its whole path in FOOTPLATE_REAL_YARDR" ;;
esac

# The real homes, by their own paths: the one yardr takes with no word said,
# and the one this shell's environment leads to.
resolved() {
    (cd "$1" 2>/dev/null && pwd -P) || printf '%s\n' "$1"
}
default_home=$(resolved "$HOME/.yardr")
named_home=$(resolved "${YARDR_HOME:-$HOME/.yardr}")
refuse_real() {
    for real_home in "$default_home" "$named_home"; do
        case "$1/" in
            "$real_home"/*) fail "$1 is in a real yard's home ($real_home)" ;;
        esac
    done
}

under=${LIVE_YARD_TMP:-/tmp}
[ -d "$under" ] || fail "$under is no folder"
under=$(resolved "$under")
# Before anything is made there.
refuse_real "$under"

bin=${LIVE_YARD_BIN:-}
if [ -z "$bin" ]; then
    echo "$stem: building the tests"
    bin=$(cargo test --locked --no-run --bin footplate --message-format=json-render-diagnostics |
        sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' | tail -1)
fi
[ -n "$bin" ] && [ -x "$bin" ] || fail "no test binary"
case "$bin" in /*) ;; *) bin=$PWD/$bin ;; esac

root=$(mktemp -d "$under/fp-live.XXXXXX")
homes="moved edited raced first second near there"

# Everything that touches the throwaway yards goes through this: nothing of
# the caller's environment, and a home that is the run's own.
apart() {
    env -i HOME="$root" TMPDIR="$root/tmp" PATH="$root/bin:/usr/bin:/bin" \
        HTTP_PROXY=http://127.0.0.1:9 HTTPS_PROXY=http://127.0.0.1:9 \
        ALL_PROXY=http://127.0.0.1:9 "$@"
}
in_yard() {
    home=$root/$1
    shift
    apart "$yardr" --home "$home" --actor "$operator" "$@"
}

# Stops each server, waits until it has gone, and takes the folder away.
left=
clean() {
    trap - EXIT HUP INT TERM
    for name in $homes; do
        pid=$(cat "$root/$name/server.pid" 2>/dev/null || true)
        [ -n "$pid" ] || continue
        in_yard "$name" server stop >/dev/null 2>&1 || true
        tries=0
        while kill -0 "$pid" 2>/dev/null; do
            tries=$((tries + 1))
            if [ "$tries" -gt 100 ]; then
                left="$left the server of $name ($pid)"
                break
            fi
            sleep 0.1
        done
    done
    # A folder a server still writes to stays, to stop it by.
    if [ -n "$left" ]; then
        echo "$stem: left behind:$left, $root" >&2
    else
        rm -rf "${root:?}"
    fi
}
trap 'clean' EXIT
trap 'exit 1' HUP INT TERM

real_running() {
    [ -S "$named_home/yard.sock" ] && "$yardr" --home "$named_home" --json server status >/dev/null 2>&1
}
# The real yard's open beads and flows, read.
real_read() {
    "$yardr" --home "$named_home" --json bead list > "$1.beads"
    "$yardr" --home "$named_home" --json flow list > "$1.flows"
    for flow in $("$yardr" --home "$named_home" --json flow list |
        python3 -I -c 'import json, sys
for flow in json.load(sys.stdin):
    if flow["source"] == "store": print(flow["name"])'); do
        "$yardr" --home "$named_home" --json flow show "$flow" >> "$1.flows"
    done
}

mkdir "$root/bin" "$root/tmp" "$root/real"
for program in claude codex herdr security; do
    printf '#!/bin/sh\necho "%s $*" >> "%s/asked"\nexit 1\n' "$program" "$root" > "$root/bin/$program"
    chmod +x "$root/bin/$program"
done

since=$(date -u +%Y-%m-%dT%H:%M:%SZ)
real=
if real_running; then
    real=1
    real_read "$root/real/before"
else
    echo "$stem: no yard runs at $named_home, so there is none to compare"
fi

cat > "$root/works.flow" <<'FLOW'
new -> sort | review
sort -> review | new
review -> merged | sort
merged terminal
FLOW
echo 'Review it.' > "$root/review.md"
# One yard, its depot named otherwise than its flow: yardr shows a depot
# before a flow of the same name. Chained, since set -e does not hold in an if.
make_yard() {
    in_yard "$1" init --operator "$operator" --harness claude &&
    case "$1" in near | there) ;; *) in_yard "$1" crew rm yardmaster ;; esac &&
    in_yard "$1" depot add rows "$root/depot-$1" --kind dir &&
    in_yard "$1" flow set works -f "$root/works.flow" &&
    in_yard "$1" flow set-stage works review -f "$root/review.md" &&
    in_yard "$1" depot flow rows works &&
    in_yard "$1" group add hands --runner manual --members "$operator" &&
    in_yard "$1" route add --stage sort --group hands --depot rows &&
    in_yard "$1" route add --stage review --group hands --depot rows &&
    in_yard "$1" bead create "Stands at new" -d rows -s new --id works-new &&
    in_yard "$1" bead create "Stands at sort" -d rows -s sort --id works-sort &&
    in_yard "$1" bead create "Stands at sort too" -d rows -s sort --id works-late
}
for name in $homes; do
    refuse_real "$root/$name"
    [ ! -e "$root/$name" ] || fail "$root/$name is there already"
    mkdir "$root/depot-$name"
    if ! make_yard "$name" > "$root/made.log" 2>&1; then
        cat "$root/made.log" >&2
        fail "the yard $name could not be made"
    fi
done

echo "$stem: running against $(in_yard moved version)"
status=0
apart FOOTPLATE_REAL_YARDR="$yardr" FOOTPLATE_LIVE_YARDS="$root" \
    "$bin" --ignored --nocapture live_yard::live_ > "$root/run.log" 2>&1 || status=$?
cat "$root/run.log"
[ "$status" = 0 ] || fail "the window's tests failed"
# A filter that matches nothing passes.
grep -q '^test result: ok\. 5 passed' "$root/run.log" || fail "not all five tests ran"
# `yardr status` and `yardr doctor` ask which version there is and which agents
# run, and a yard with a yardmaster which options its harness knows. Anything
# else would be a call to a harness.
if [ -e "$root/asked" ] &&
    grep -v -x -e 'claude --version' -e 'claude --help' -e 'codex --version' \
        -e 'herdr --version' -e 'herdr agent list' "$root/asked" >&2; then
    fail "a yard called an agent's program"
fi

if [ -n "$real" ]; then
    real_read "$root/real/after"
    if cmp -s "$root/real/before.beads" "$root/real/after.beads" &&
        cmp -s "$root/real/before.flows" "$root/real/after.flows"; then
        echo "$stem: the beads and flows of $named_home are as they were"
    else
        "$yardr" --home "$named_home" --json events --since "$since" -n 100000 > "$root/real/events"
        if grep -q "\"$operator\"" "$root/real/events"; then
            fail "$named_home has an event of $operator's"
        fi
        echo "$stem: $named_home changed by its own work meanwhile, and by nothing of $operator's"
    fi
fi

clean
[ -z "$left" ] || exit 1
[ ! -e "$root" ] || fail "$root is still there"
if pgrep -f "$root/" >/dev/null 2>&1; then
    fail "a process of $root still runs"
fi
echo "$stem: passed, and nothing is left"
