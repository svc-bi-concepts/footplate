#!/bin/sh
# The states src/shot.rs serves, read from its STATES list, those of them
# that write their own settings, from its OWN_SETTINGS, and the switches that
# draw any of them another way: sourced by scripts/shot-linux.sh,
# scripts/shot-mac.sh and scripts/shot-png.sh, not run. The caller sets
# shot_rs to that file before it sources this one (a sourced file has no $0
# of its own), and gets back `states`, the names with a space between them,
# is_state() and writes_own_settings(). A state added to those lists is then
# served by each script, with no list of theirs to edit.

# names_in <list>: the names of that list, one to a line there, with a space
# between them.
names_in() {
    sed -n '/^pub const '"$1"':/,/^];/s/^ *"\([^"]*\)",$/\1/p' "$shot_rs" | tr '\n' ' '
}
states=$(names_in STATES)
states=${states% }
if [ -z "$states" ]; then
    echo "shot-states.sh: no STATES in $shot_rs" >&2
    exit 2
fi
own_settings=$(names_in OWN_SETTINGS)
own_settings=${own_settings% }
if [ -z "$own_settings" ]; then
    echo "shot-states.sh: no OWN_SETTINGS in $shot_rs" >&2
    exit 2
fi
is_state() {
    case " $states " in
        *" $1 "*) return 0 ;;
        *) return 1 ;;
    esac
}
# Whether src/shot.rs writes the state's settings file itself, and refuses
# one that stands: a script writes none for it.
writes_own_settings() {
    case " $own_settings " in
        *" $1 "*) return 0 ;;
        *) return 1 ;;
    esac
}
# The switches (Switches in src/shot.rs; docs/building.md says what each
# does), as the environment has them and empty where nobody asked, for the
# caller to pass on into the clean environment it makes. A wrong one is
# refused here, before anything is started: a window left up (shot-mac.sh
# hold) would quit without a word, and shot-linux.sh would build for minutes
# first, and writes the value into a line of shell. So is a pointer asked of
# the two that move none: the picture would be one without it.
shot_script=$(basename "$0")
shot_text=${FOOTPLATE_SHOT_TEXT:-}
shot_other=${FOOTPLATE_SHOT_OTHER:-}
shot_hints=${FOOTPLATE_SHOT_HINTS:-}
case "$shot_text" in ""|1[1-9]|20) ;; *)
    echo "$shot_script: FOOTPLATE_SHOT_TEXT must be 11 to 20" >&2
    exit 2
    ;;
esac
case "$shot_other" in ""|1) ;; *)
    echo "$shot_script: FOOTPLATE_SHOT_OTHER must be 1, or left out" >&2
    exit 2
    ;;
esac
case "$shot_hints" in ""|1) ;; *)
    echo "$shot_script: FOOTPLATE_SHOT_HINTS must be 1, or left out" >&2
    exit 2
    ;;
esac
if [ "$shot_script" != shot-png.sh ] && [ -n "${FOOTPLATE_SHOT_HOVER:-}${FOOTPLATE_SHOT_PRESS:-}" ]; then
    echo "$shot_script: FOOTPLATE_SHOT_HOVER and FOOTPLATE_SHOT_PRESS are read by scripts/shot-png.sh alone" >&2
    exit 2
fi
