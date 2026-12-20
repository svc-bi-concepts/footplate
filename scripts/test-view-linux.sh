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
    "$root/proof-view-linux.sh" > proof.sh
cat > bin/bwrap <<'EOF'
#!/bin/sh
[ "$1" = --version ] && echo 'bubblewrap 1.0'
EOF
# The gate does not require a signing tool. Where present, use it.
if command -v minisign >/dev/null; then
    ln -s "$(command -v minisign)" bin/minisign
else
    cat > bin/minisign <<'EOF'
#!/bin/sh
case "$1" in
    -G) printf 'comment\nprobe-key\n' > "$4"; touch "$6" ;;
    -S) test -e "$4" && echo signature > "$6.minisig" ;;
    *) exit 1 ;;
esac
EOF
    chmod +x bin/minisign
fi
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
        port, home, runtime, x, wayland, node = archive.read("assets/targets").decode().splitlines()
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
                 render=0 if gpu and case != "gpu" else errno.ENOENT)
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
check_proof good 0 PASS
grep -Fq '8x6 (192 BGRA bytes)' good/report.md
grep -Fq 'bubblewrap 1.0' good/report.md
grep -Fq 'renderD128' good/report.md
grep -Fq 'cpu fork — allowed' good/report.md
grep -Fq 'gpu fork — EPERM' good/report.md
check_proof cpu-shell 1 'FAIL cpu exec /bin/sh'
grep -Fq 'gpu exec /bin/sh — ENOENT' cpu-shell/report.md
grep -Fq 'Signalbox frame' cpu-shell/report.md
check_proof gpu-shell 1 'FAIL gpu exec /bin/sh'
check_proof gpu 1 'FAIL gpu render'
check_proof size 1 'FAIL Signalbox frame'
check_proof refusal 1 'FAIL missing bubblewrap'
check_proof stage 1 'FAIL cpu stage'
