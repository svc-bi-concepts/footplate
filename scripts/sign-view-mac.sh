#!/bin/sh
# Run by view-stage or by hand, before making the view's .fpview. The
# renderer gets no entitlements. In particular it has no use for Footplate's
# microphone. --dry-run never consults the keychain or contacts Apple.
set -eu

dry=
if [ "${1:-}" = --dry-run ]; then
    dry=1
    shift
fi
if [ "$#" -ne 1 ] || [ "${1##*/}" != Render.app ]; then
    echo "usage: scripts/sign-view-mac.sh [--dry-run] <Render.app>" >&2
    exit 2
fi
case "$1" in
    /*) app=$1 ;;
    *) app=$PWD/$1 ;;
esac
cd "$(dirname "$0")/.."
. ./scripts/codesign-retry.sh
. ./scripts/notarize.sh

if [ ! -f "$app/Contents/Info.plist" ] || [ ! -f "$app/Contents/MacOS/render" ] || [ ! -x "$app/Contents/MacOS/render" ]; then
    echo "sign-view-mac.sh: expected a view with Info.plist and Contents/MacOS/render in $app" >&2
    exit 1
fi
# A view cannot ship links, even within its resources.
other=$(find "$app" ! -type d ! -type f -print)
if [ -n "$other" ]; then
    echo "sign-view-mac.sh: expected only files and directories in $app" >&2
    exit 1
fi
if [ -n "$dry" ]; then
    echo "Would sign $app with Developer ID Application (--options runtime --timestamp) and verify it."
    echo "Would zip it as Render.zip and submit that zip with xcrun notarytool submit --wait."
    echo "On acceptance, would staple and validate the ticket and run spctl -a -t exec -vv on $app."
    exit 0
fi

identity=${FOOTPLATE_RELEASE_SIGN_IDENTITY:-}
profile=${FOOTPLATE_RELEASE_NOTARY_PROFILE:-}
if [ -z "$identity" ] || [ -z "$profile" ]; then
    echo "sign-view-mac.sh: set both FOOTPLATE_RELEASE_SIGN_IDENTITY and FOOTPLATE_RELEASE_NOTARY_PROFILE, or use --dry-run" >&2
    exit 2
fi
if [ "$(uname -s)" != Darwin ]; then
    echo "sign-view-mac.sh: sign a view on macOS" >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
trap 'exit 1' HUP INT TERM
codesign_retry --force --options runtime --timestamp --sign "$identity" "$app"
codesign --verify --strict "$app"
(cd "${app%/*}" && ditto -c -k --keepParent --norsrc --noextattr Render.app "$work/Render.zip")
notarize Render.app "$work/Render.zip" "$app" "$profile"
xcrun stapler validate "$app"
spctl -a -t exec -vv "$app"
