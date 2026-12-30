#!/bin/sh
# The states src/shot.rs serves, read from its STATES list, and those of them
# that write their own settings, from its OWN_SETTINGS: sourced by
# scripts/shot-linux.sh and scripts/shot-mac.sh, not run. The caller sets
# shot_rs to that file before it sources this one (a sourced file has no $0
# of its own), and gets back `states`, the names with a space between them,
# is_state() and writes_own_settings(). A state added to those lists is then
# served by both scripts, with no list of theirs to edit.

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
