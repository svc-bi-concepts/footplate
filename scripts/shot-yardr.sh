#!/bin/sh
# yardr for a shot alone: doctor, status, edge, settings, harness and bead answer canned JSON,
# and --version the version of a release, which the About card shows. (Its
# version file says 99 so that the fetch keeps it; what it says to --version
# is a real release's.)
D=$(dirname "$0")
case "$1" in
group|route)
    case "$1-$2" in
        group-add) method=ShotGroupAdd ;;
        group-set) method=ShotGroupSet ;;
        route-add) method=ShotRouteAdd ;;
        route-rm) method=ShotRouteRm ;;
        route-set) method=ShotRouteSet ;;
        *) exit 1 ;;
    esac
    shift 2
    # Keep each argument whole, even a prompt path with spaces.
    printf '%s\000' "$@" | (
        set -- "${TMPDIR:-/tmp}"/footplate-shot-"$PPID"-*/yard.sock
        [ "$#" -eq 1 ] && [ -S "$1" ] || exit 1
        exec curl -q -fsS --noproxy "*" --max-time 5 --unix-socket "$1" \
            --data-binary @- "http://localhost/call/$method"
    )
    ;;
depot)
    shift
    # The shot's fake yard keeps its depots and answers each command. A clone
    # fetches nothing: it is an empty repository in the shot's own home.
    clone="" name=""
    for word in "$@"; do
        case "$word" in --clone=?*) clone=1 ;; esac
        name=$word
    done
    if [ -n "$clone" ]; then
        case "$name" in ""|.*|*[!a-zA-Z0-9_.-]*) exit 1 ;; esac
        set -- "${TMPDIR:-/tmp}"/footplate-shot-"$PPID"-*/yard.sock "$@"
        [ -S "$1" ] || exit 1
        shift
        at="$HOME/.yardr/depots/$name"
        mkdir -p "$at" && git init -q "$at" || exit 1
        set -- "$@" "$at"
    fi
    out=$(printf '%s\000' "$@" | (
        set -- "${TMPDIR:-/tmp}"/footplate-shot-"$PPID"-*/yard.sock
        [ "$#" -eq 1 ] && [ -S "$1" ] || exit 1
        exec curl -q -fsS --noproxy "*" --max-time 5 --unix-socket "$1" \
            --data-binary @- "http://localhost/call/ShotDepot"
    )) || exit 1
    printf '%s\n' "$out"
    case "$out" in '{"error"'*) exit 1 ;; esac
    ;;
flow)
    # Footplate puts flags before -- and the flow name. Also take the
    # usual "flow set name -f file" spelling. Only this window's fake
    # socket can answer, never the person's yard.
    if [ "$2" = set-stage ]; then
        # flow set-stage -f <file> [flags] -- <flow> <stage>, as a rename
        # in Build copies a stage file.
        [ "$3" = -f ] || exit 1
        file=$4
        shift 4
        while [ "$#" -gt 0 ] && [ "$1" != -- ]; do shift; done
        [ "$#" -eq 3 ] || exit 1
        flow=$2
        stage=$3
        for name in "$flow" "$stage"; do
            case "$name" in ""|*[!a-zA-Z0-9_.-]*) exit 1 ;; esac
        done
        set -- "${TMPDIR:-/tmp}"/footplate-shot-"$PPID"-*/yard.sock
        [ "$#" -eq 1 ] && [ -S "$1" ] || exit 1
        exec curl -q -fsS --path-as-is --noproxy "*" --max-time 5 --unix-socket "$1" \
            --data-binary "@$file" "http://localhost/call/ShotStageSet/$flow/$stage"
    fi
    if [ "$2" = show ]; then
        shift 2
        exec /bin/sh "$0" depot flow-show "$@"
    fi
    # The flows a new line in Build can copy, and the names it can't have.
    if [ "$2" = list ]; then
        exec /bin/sh "$0" depot flow-list
    fi
    if [ "$2" = rm ]; then
        shift 2
        exec /bin/sh "$0" depot flow-rm "$@"
    fi
    [ "$2" = set ] || exit 1
    if [ "$3" = -f ]; then
        file=$4
        shift 4
        while [ "$#" -gt 0 ] && [ "$1" != -- ]; do shift; done
        [ "$#" -eq 2 ] || exit 1
        flow=$2
    elif [ "$4" = -f ]; then
        flow=$3
        file=$5
    else
        exit 1
    fi
    case "$flow" in ""|*[!a-zA-Z0-9_./-]*) exit 1 ;; esac
    set -- "${TMPDIR:-/tmp}"/footplate-shot-"$PPID"-*/yard.sock
    [ "$#" -eq 1 ] && [ -S "$1" ] || exit 1
    exec curl -q -fsS --path-as-is --noproxy "*" --max-time 5 --unix-socket "$1" \
        --data-binary "@$file" "http://localhost/call/ShotFlowSet/$flow"
    ;;
bead)
    # The one bead of the lines-away shot that another yard has.
    [ "$2" = show ] || exit 1
    ago() { date -u "-v-$1M" +%FT%TZ 2>/dev/null || date -u -d "$1 minutes ago" +%FT%TZ; }
    printf '{"id":"yd-r3","peer":{"peer":"plantime","direction":"out","bead":"pl-88","at":"%s","delivered_at":"%s","heard_at":"%s","there_stage":"review","said_at":"%s"}}\n' \
        "$(ago 190)" "$(ago 188)" "$(ago 2)" "$(ago 41)"
    ;;
harness)
    # What a new group's agents may do unasked (New Group…).
    [ "$2" = show ] || exit 1
    case "$*" in
    *codex*) echo '{"flags":{"unattended":["--dangerously-bypass-approvals-and-sandbox"],"permissions":[{"label":"approve for me","args":["--approve-for-me"],"description":"automatic review inside a workspace-write sandbox"},{"label":"bypass","args":["--dangerously-bypass-approvals-and-sandbox"],"description":"never asks, no sandbox"}]}}' ;;
    *) echo '{"flags":{"unattended":["--permission-mode","auto"],"permissions":[{"label":"auto","args":["--permission-mode","auto"],"description":"Claude judges each action; asks only about risky ones"},{"label":"accept edits","args":["--permission-mode","acceptEdits"],"description":"file edits allowed; shell commands still ask"}]}}' ;;
    esac
    ;;
doctor) cat "$D/doctor.json" ;;
status) cat "$D/status.json" ;;
edge) echo '{"connected": false}' ;;
--version) echo "v0.14.0 (cbceebd22919)" ;;
settings) case "$2" in get) cat "$D/settings-get.json" ;; set) echo {} ;; *) echo "{\"error\":\"a shot takes no settings $2\"}"; exit 1 ;; esac ;;
*) echo "{\"error\":\"a shot takes no $1\"}"; exit 1 ;;
esac
