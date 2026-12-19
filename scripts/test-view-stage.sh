#!/bin/sh
# Run the exec group's two stages against a local repo and a private home.
# The real packer, signer and notary driver run. No keychain or network.
set -eu
root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "${tmp:?}"' EXIT
trap 'exit 1' HUP INT TERM
bin=$tmp/bin
repo="$tmp/source repo"
view=$repo/crates/yard_view
mkdir -p "$bin" "$view/assets" "$tmp/home"
export HOME="$tmp/home" PATH="$bin:$PATH" GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
# A yard session points git at the yard's own hooks: the fixture must
# neither run them nor write to them.
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0 GIT_CONFIG_PARAMETERS
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
export YARDR_BEAD=footplate-test YARDR_BIN="$bin/yardr" YARDR_DEPOT_PATH="$root"
export FOOTPLATE_RELEASE_SIGN_IDENTITY=fake-identity FOOTPLATE_RELEASE_NOTARY_PROFILE=fake-profile
export FAKE="$tmp" REPO="$repo"
export KEY=RWSzUPGBbv7MDqH+nnbNmYdOm20UTkuk7eC5e6XuVtYRwZtaEZRlV/WB
git -C "$repo" init -q
echo '{"manifest":1,"api":"lines-v1","id":"signalbox","version":"0.1.0","label":"Signalbox","description":"A view","icon":"cabin","permissions":["rail.view","selection.read","lines.read","beads.read"]}' >"$view/view.json"
echo original >"$view/assets/kit"
git -C "$repo" add .
git -C "$repo" commit -qm original
COMMIT=$(git -C "$repo" rev-parse HEAD)
export COMMIT
echo '{"id":"signalbox","version":"0.1.0"}' >"$view/view.json"
git -C "$repo" commit -qam invalid-manifest
BAD_COMMIT=$(git -C "$repo" rev-parse HEAD)
export BAD_COMMIT
echo '{"manifest":1,"api":"lines-v1","id":"signalbox","version":"0.1.0","label":"Signalbox","description":"A view","icon":"cabin","permissions":["rail.view","selection.read","lines.read","beads.read"]}' >"$view/view.json"
echo newer >"$view/assets/kit"
git -C "$repo" commit -qam newer
echo dirty >"$view/assets/kit"
title='signalbox v0.1.0'
source_line="source: $repo $COMMIT"
out=$HOME/.yardr/artifacts/views/signalbox-0.1.0
zip=$out/signalbox-0.1.0-macos-aarch64.zip
package=${zip%.zip}.fpview

cat >"$bin/yardr" <<'EOF'
#!/bin/sh
set -eu
case "$1 $2" in
  "bead show") cat "$FAKE/show" ;;
  "prime --bead")
    printf '%s\n' '{"next":{"outcomes":[{"name":"done"},{"name":"failed"},{"name":"question"}]}}' | jq .
    ;;
  "bead done")
    [ "$3" = "$YARDR_BEAD" ]
    [ "$(git -C "$REPO" worktree list --porcelain | grep -c '^worktree ')" = 1 ]
    if [ "$4" = --outcome ]; then echo "$5"; else echo done; fi >"$FAKE/outcome"
    cat >"$FAKE/note"
    ;;
  "compute --") shift 2; TICKET=yes exec "$@" ;;
  *) exit 1 ;;
esac
EOF
cat >"$bin/cargo" <<'EOF'
#!/bin/sh
set -eu
[ "$TICKET" = yes ] && [ "$CARGO_PROFILE_RELEASE_OPT_LEVEL" = s ] || exit 1
[ "$CARGO_PROFILE_RELEASE_STRIP" = symbols ]
[ -z "${FOOTPLATE_RELEASE_SIGN_IDENTITY:-}${FOOTPLATE_RELEASE_NOTARY_PROFILE:-}" ]
[ "$(git rev-parse HEAD)" = "$COMMIT" ]
if git symbolic-ref -q HEAD; then exit 1; fi
[ "$*" = "build --locked --release -p yard_view --bin signalbox-view --target-dir $9 --target aarch64-apple-darwin" ]
dest=$9/aarch64-apple-darwin/release
mkdir -p "$dest"
echo renderer >"$dest/signalbox-view"
chmod +x "$dest/signalbox-view"
EOF
cat >"$bin/uname" <<'EOF'
#!/bin/sh
echo Darwin
EOF
cat >"$bin/lipo" <<'EOF'
#!/bin/sh
echo arm64
EOF
cat >"$bin/codesign" <<'EOF'
#!/bin/sh
set -eu
case "$*" in
  "--force --options runtime --timestamp --sign fake-identity "*)
    echo signed >>"$7/Contents/MacOS/render" ;;
  "--verify --strict "*) grep -qx signed "$3/Contents/MacOS/render" ;;
  *) exit 1 ;;
esac
EOF
cat >"$bin/ditto" <<'EOF'
#!/bin/sh
cp Render.app/Contents/MacOS/render "$7"
EOF
cat >"$bin/xcrun" <<'EOF'
#!/bin/sh
set -eu
case "$1 $2" in
  "notarytool submit")
    grep -qx signed "$3"
    [ "$5" = fake-profile ] && [ "$6" = --wait ] || exit 1
    echo "{\"id\":\"receipt\",\"status\":\"${APPLE:-Accepted}\"}"
    ;;
  "notarytool log") echo "$3: Apple refused the binary ($5)" ;;
  "stapler staple") echo ticket >"$3/Contents/CodeResources" ;;
  "stapler validate")
    grep -qx ticket "$3/Contents/CodeResources"
    [ -x "$3/Contents/MacOS/render" ]
    grep -qx original "$3/Contents/Resources/assets/kit"
    [ -z "${NO_TICKET:-}" ]
    ;;
  *) exit 1 ;;
esac
EOF
cat >"$bin/spctl" <<'EOF'
#!/bin/sh
[ "$*" = "-a -t exec -vv $5" ] && [ -f "$5/Contents/CodeResources" ] || exit 1
echo "source=${GATEKEEPER:-Notarized Developer ID}" >&2
EOF
cat >"$bin/minisign" <<'EOF'
#!/bin/sh
set -eu
echo "$*" >>"$FAKE/minisign"
[ "$*" = "-V -P $KEY -m $5" ] || exit 1
grep -qx approved "$5.minisig" || { echo 'wrong signature' >&2; exit 1; }
EOF
chmod +x "$bin/"*

# Read the destination from the actual flow, with the outcome yardr got.
flow=$root/.yardr/flows/type/view.flow
run() {
    : >"$tmp/outcome"
    : >"$tmp/note"
    jq -n --arg title "$title" --arg body "$source_line" \
        '{title:$title,body:($body+"\nmore notes")}' >"$tmp/show"
    "$root/scripts/view-stage" "$1" >"$tmp/log" 2>&1
    outcome=$(cat "$tmp/outcome")
    dest=$(awk -v stage="$1" -v outcome="$outcome" '
      $1==stage {for (i=4;i<NF;i++) if ($i=="on" && $(i+1)==outcome) print $(i-1)}
    ' "$flow")
    if [ "$dest" != "$2" ] || ! grep -Fq "$3" "$tmp/note" || grep -Eq 'fake-(identity|profile)' "$tmp/note"; then
        echo "$1: expected $2 with $3, got $dest" >&2
        cat "$tmp/log" >&2
        exit 1
    fi
    echo "ok - $1 to $dest ($3)"
}
grep -qx 'backlog -> build' "$flow"
grep -qx 'sign -> verify on done' "$flow"
grep -qx 'packed terminal' "$flow"
(title='../signalbox v0.1.0' run build decide 'Title the bead')
(source_line="source: $repo HEAD" run build decide 'Start the body')
(title='signalbox v0.1.1' run build decide 'view.json')
(COMMIT=$BAD_COMMIT source_line="source: $repo $BAD_COMMIT" run build decide 'Expected a valid Lines view manifest')
[ ! -e "$out" ]
(APPLE=Invalid run build decide 'receipt: Apple refused')
[ ! -e "$out" ]
# The source repository's own hooks are not the reviewed commit.
hook=$repo/.git/hooks/post-checkout
mkdir -p "${hook%/*}"
printf '#!/bin/sh\ntouch "%s"\n' "$tmp/hook-ran" >"$hook"
chmod +x "$hook"
run build sign "$COMMIT"
[ ! -e "$tmp/hook-ran" ] || { echo "build ran the source repository's hook" >&2; exit 1; }
grep -Fq 'minisign -S -s ~/.minisign/yardr-release.key' "$tmp/note"
grep -Fq "minisign -V -P $KEY" "$tmp/note"
grep -qx dirty "$view/assets/kit"
[ -f "$zip" ] && [ -f "$out/catalog.json" ] || exit 1
[ ! -e "$tmp/minisign" ] && [ ! -e "$package" ] || exit 1
run build decide 'aside before rebuilding'
run verify sign 'Missing catalog signature'
echo wrong >"$out/catalog.json.minisig"
run verify sign 'wrong signature'
echo approved >"$out/catalog.json.minisig"
cp "$out/catalog.json" "$tmp/catalog.valid"
python3 - "$out/catalog.json" <<'PY'
import json, sys
from pathlib import Path

path = Path(sys.argv[1])
catalog = json.loads(path.read_text())
del catalog["entries"][0]["view"]["permissions"]
path.write_text(json.dumps(catalog))
PY
run verify decide 'Invalid signed view entry'
mv "$tmp/catalog.valid" "$out/catalog.json"
(source_line="source: $repo abcdef0" run verify decide 'No matching build')
cp "$zip" "$tmp/original"
echo extra >>"$zip"
run verify decide 'signed catalog does not match'
python3 -c 'import sys; open(sys.argv[1], "ab").truncate(25 * 2**20)' "$zip"
run verify decide 'exceeds 25 MiB'
mv "$tmp/original" "$zip"
(NO_TICKET=1 run verify decide 'failed stapler validate')
(GATEKEEPER='Developer ID' run verify decide 'did not name Notarized Developer ID')
[ ! -e "$package" ]
run verify packed "$package"
grep -Fq 'source=Notarized Developer ID' "$tmp/note"
python3 - "$package" "$tmp/note" <<'PY'
import hashlib, struct, sys
from pathlib import Path

path = Path(sys.argv[1])
doc = path.with_name("catalog.json").read_bytes()
signature = b"approved\n"
package = path.read_bytes()
header = struct.pack("<8sIII", b"FPLVIEW1", len(doc), len(signature), 0)
assert package == header + doc + signature + path.with_suffix(".zip").read_bytes()
note = Path(sys.argv[2]).read_text()
for data in (package, b"renderer\nsigned\n"):
    assert f"{len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}" in note
PY
echo 'test-view-stage.sh: pass'
