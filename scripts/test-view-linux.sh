#!/bin/sh
# Run the proof on the gate's Mac. Keep the compiler and packer, stand in
# for the Linux devices, bubblewrap and Footplate. Never run the probe here.
set -eu
root=$(CDPATH='' cd "$(dirname "$0")" && pwd)
proof=$(mktemp -d)
trap 'rm -rf "${proof:?}"' EXIT
cd "$proof"
mkdir bin tmp home runtime config state
ln -s /dev/null renderD128
cp "$root/view-cage-linux.c" .
# Exercise just the process check. A fork refusal must not supply the
# shell's errno, nor may an exit status masquerade as one.
cat > processes.c <<'EOF'
#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <unistd.h>
static int refuse_fork, ran;
static int try_exec(void) {
    if (ran) _exit(128 + ENOENT);
    errno = ENOENT;
    return -1;
}
#define main probe_main
#define fork() (refuse_fork ? (errno = EPERM, -1) : fork())
#define execl(...) try_exec()
#include "view-cage-linux.c"
#undef main
int main(void) {
    int observed;
    assert(shell(&observed) == ENOENT && observed == 0);
    refuse_fork = 1;
    assert(shell(&observed) == ENOENT && observed == EPERM);
    refuse_fork = 0;
    ran = 1;
    assert(shell(&observed) == 0 && observed == 0);
}
EOF
cc processes.c -o processes
env -i PATH=/usr/bin:/bin ./processes
sed -e 's|^BWRAP = .*|BWRAP = "./bin/bwrap"|' -e 's|^DRI = .*|DRI = Path(".")|' \
    -e 's|^OUTSIDE = .*|OUTSIDE = Path("/dev/null")|' \
    "$root/proof-view-linux.sh" > proof.sh
cat > bin/bwrap <<'EOF'
#!/bin/sh
[ "$1" = --version ] && echo 'bubblewrap 1.0'
EOF
# Exercise the 2.x key choice even on a Mac with minisign 0.12.
cat > bin/minisign <<'EOF'
#!/bin/sh
set -eu
ed25519=no
while getopts hGSEWp:s:m:x: flag; do
    case "$flag" in
        h) echo '-E    use an Ed25519 key instead of an SLH-DSA key' >&2; exit 2 ;;
        G|S) action=$flag ;;
        E) ed25519=yes ;;
        W) ;;
        p) public=$OPTARG ;;
        s) secret=$OPTARG ;;
        m) message=$OPTARG ;;
        x) signature=$OPTARG ;;
        *) exit 1 ;;
    esac
done
case "$action" in
    G)
        test "$ed25519" = yes
        printf 'comment\nprobe-key\n' > "$public"
        touch "$secret" ;;
    S)
        test -f "$secret"
        test -f "$message"
        test "$signature" = "$message.minisig"
        echo signature > "$signature" ;;
esac
EOF
chmod +x bin/minisign
cat > bin/footplate <<'EOF'
#!/usr/bin/python3
import errno
import hashlib
import io
import json
import os
from pathlib import Path
import socket
import struct
import sys
import zipfile

assert sys.argv[1] == "--view-install"
args = dict(zip(sys.argv[2::2], sys.argv[3::2]))
assert args["--expand"] == "each" and args["--launches"] == "1" and "--quarantine" not in args
store = Path(args["--store"])
stage = store / ".stage-test"
store.mkdir()
case = os.environ["CASE"]
message = json.loads(Path(args["--request"]).read_text())
frame = dict(api="lines-v1", id=message["id"], stage=str(stage), ms=12.25)
if args["--key"] == "signalbox-key":
    assert Path(args["--from"]).read_bytes() == b"Signalbox"
    assert message["screen"] == [5, 4, 1.5]
    frame.update(view="signalbox", size=[7 if case == "size" else 8, 6])
    # BGRA as sent. Blue counts the pixels, unless the frame is blank, and
    # so does the alpha, which is no colour.
    w, h = frame["size"]
    Path(args["--frame"]).write_bytes(
        b"".join(bytes((7 if case == "blank" else i, 100, 200, i)) for i in range(w * h)))
else:
    data = Path(args["--from"]).read_bytes()
    magic, n, s, i = struct.unpack("<8sIII", data[:20])
    assert magic == b"FPLVIEW1" and s and not i
    entry, = json.loads(data[20:20+n])["entries"]
    assert entry["platform"] == "linux-x86_64"
    payload = data[20+n+s:]
    assert hashlib.sha256(payload).hexdigest() == entry["sha256"] and len(payload) == entry["size"]
    with zipfile.ZipFile(io.BytesIO(payload)) as archive:
        assert archive.read("render") and json.loads(archive.read("view.json")) == entry["view"]
        targets = archive.read("assets/targets").decode().splitlines()
        port, home, runtime, x, wayland, node, device, outside = targets
        dev = os.stat(node).st_rdev
        assert device == f"/sys/dev/char/{os.major(dev)}:{os.minor(dev)}/device/uevent"
        assert outside == "/dev/null"
        assert home == os.environ["HOME"] and runtime == os.environ["XDG_RUNTIME_DIR"]
        with socket.create_connection(("127.0.0.1", int(port)), timeout=2):
            pass
    if "FOOTPLATE_VIEW_BWRAP_MISSING" in os.environ:
        why = "wrong refusal" if case == "refusal" else "Install bubblewrap at /usr/bin/bwrap to run views"
        sys.exit("footplate: " + why)
    gpu = "gpu" in entry["view"]["permissions"]
    assert entry["view"]["id"] == ("cage-gpu" if gpu else "cage-cpu")
    probe = dict(tcp=errno.ECONNREFUSED, home=errno.ENOENT, runtime=errno.ENOENT,
                 x11_dir=errno.ENOENT, x11=errno.ENOENT, wayland=errno.ENOENT,
                 write=errno.EROFS, fork=errno.EPERM if gpu else 0,
                 shell=0 if case == ("gpu-shell" if gpu else "cpu-shell") else errno.ENOENT,
                 userns=0 if case == ("gpu-userns" if gpu else "cpu-userns") else errno.ENOSPC,
                 outside=0 if gpu and case == "outside" else errno.ENOENT,
                 device=0 if gpu and case != "device" else errno.ENOENT,
                 render=0 if gpu and case != "gpu" else errno.ENOENT,
                 vulkan="software llvmpipe")
    frame.update(view=entry["view"]["id"], size=[1, 1], probe=probe)
if case == "stage":
    stage.mkdir()
print("install 2 ms")
print("launch 1: " + json.dumps(frame))
EOF
chmod +x bin/bwrap bin/footplate
printf 'Signalbox' > box.fpview
printf 'comment\nsignalbox-key\n' > test.pub
printf '{"api":"lines-v1","id":9,"screen":[5,4,1.5]}\n' > request.json
check_proof() {
    status=0
    env -i HOME="$proof/home" XDG_CONFIG_HOME="$proof/config" XDG_STATE_HOME="$proof/state" \
        XDG_RUNTIME_DIR="$proof/runtime" TMPDIR="$proof/tmp" PATH="$proof/bin:/usr/bin:/bin" \
        CASE="$1" sh proof.sh bin/footplate box.fpview test.pub request.json "$1" > "$1.log" || status=$?
    [ "$status" = "$2" ] && [ "$(cat "$1/verdict.txt")" = "$3" ] && \
        [ "$(tail -1 "$1.log")" = "$3" ] && [ -z "$(ls -A tmp)" ] || {
            cat "$1.log" >&2
            exit 1
        }
}
if command -v minisign >/dev/null; then
    check_proof stand-in 0 PASS
    ln -sf "$(command -v minisign)" bin/minisign
fi
check_proof good 0 PASS
grep -Fq '8x6 (192 BGRA bytes)' good/report.md
grep -Fq 'bubblewrap 1.0' good/report.md
grep -Fq 'renderD128' good/report.md
grep -Fq 'cpu fork — allowed' good/report.md
grep -Fq 'gpu fork — EPERM' good/report.md
grep -Fq 'Vulkan devices in the cage — software llvmpipe' good/report.md
grep -Fq 'Signalbox picture — signalbox.png' good/report.md
# The picture is the frame: its size and its colours, turned from BGRA.
python3 -I - good/signalbox.png <<'EOF'
import struct
import sys
import zlib
data = open(sys.argv[1], "rb").read()
assert data[:8] == b"\x89PNG\r\n\x1a\n"
chunks, at = {}, 8
while at < len(data):
    size, kind = struct.unpack(">I4s", data[at:at + 8])
    body = data[at + 8:at + 8 + size]
    assert struct.unpack(">I", data[at + 8 + size:at + 12 + size])[0] == zlib.crc32(kind + body)
    chunks[kind] = body
    at += 12 + size
assert list(chunks) == [b"IHDR", b"IDAT", b"IEND"]
assert struct.unpack(">2I5B", chunks[b"IHDR"]) == (8, 6, 8, 2, 0, 0, 0)
assert zlib.decompress(chunks[b"IDAT"]) == b"".join(
    b"\0" + b"".join(bytes((200, 100, y * 8 + x)) for x in range(8)) for y in range(6))
EOF
check_proof blank 1 'FAIL Signalbox picture'
test -f blank/signalbox.png
check_proof cpu-shell 1 'FAIL cpu exec /bin/sh'
grep -Fq 'gpu exec /bin/sh — ENOENT' cpu-shell/report.md
grep -Fq 'Signalbox frame' cpu-shell/report.md
check_proof gpu-shell 1 'FAIL gpu exec /bin/sh'
check_proof cpu-userns 1 'FAIL cpu userns'
check_proof gpu-userns 1 'FAIL gpu userns'
check_proof outside 1 'FAIL gpu outside'
check_proof device 1 'FAIL gpu device'
check_proof gpu 1 'FAIL gpu render'
check_proof size 1 'FAIL Signalbox frame'
check_proof refusal 1 'FAIL missing bubblewrap'
check_proof stage 1 'FAIL cpu stage'
