#!/bin/sh
# Shared by release.sh and sign-view-mac.sh. Source before calling notarize.

# The string field $1 of notarytool's JSON answer $2.
notary_field() {
    printf '%s\n' "$2" | sed -n 's/.*"'"$1"'" *: *"\([^"]*\)".*/\1/p' | head -n 1
}

# Has Apple notarize the signed file $2 and staples the ticket to $3, so that
# it opens without asking Apple. For an app, $2 is its zip and $3 the app, and
# the zip that ships is made again from it, to hold the ticket; for a disk
# image both are the image, which is the file that ships. $1 names what is
# notarized in the messages, and $4 is the notarytool keychain profile.
notarize() {
    echo "${0##*/}: $1: signed; waiting for Apple's notary service (minutes, as a rule)" >&2
    # json, as the normal format is for reading: the id and the status are
    # taken from it. A refusal is a status, which notarytool need not exit
    # non-zero for, and some versions exit non-zero along with a finished
    # submission: the answer is read either way, so that a refusal still
    # gets its log.
    submit_exit=0
    answer=$(xcrun notarytool submit "$2" --keychain-profile "$4" --wait --output-format json) || submit_exit=$?
    status=$(notary_field status "$answer")
    id=$(notary_field id "$answer")
    if [ "$submit_exit" -ne 0 ] || [ "$status" != Accepted ]; then
        echo "${0##*/}: $1: Apple did not notarize it (status \"$status\", submission $id); its log:" >&2
        if [ -n "$id" ]; then
            xcrun notarytool log "$id" --keychain-profile "$4" >&2 || true
        else
            echo "${0##*/}: $1: notarytool submit failed (exit $submit_exit)" >&2
            printf '%s\n' "$answer" >&2
        fi
        exit 1
    fi
    echo "${0##*/}: $1: notarized (submission $id)" >&2
    xcrun stapler staple "$3" >&2
}
