#!/usr/bin/env python3
"""Pass footplate, signalbox-view and its assets directory. For the kernel
record run /usr/bin/log stream --predicate 'sender=="Sandbox"' alongside
and match render(pid) to the host's pre-request checks.
"""
import fcntl
import json
import os
from pathlib import Path
import plistlib
import pwd
import shutil
import socket
import subprocess
import sys
import tempfile

footplate, signalbox, assets = map(Path, sys.argv[1:])
home = pwd.getpwuid(os.getuid()).pw_dir


def run(profile, request, package, pass_fds=()):
    result = subprocess.run(
        [footplate, "--view-proof", profile, "--package", package],
        input=request, capture_output=True, timeout=120, pass_fds=pass_fds,
        env=dict(os.environ, CAGE_MARKER="host only"),
    )
    sys.stderr.buffer.write(result.stderr)
    result.check_returncode()
    assert b"did not load, drawing a box" not in result.stderr
    return result.stdout


def probe(profile, package):
    # Hold the port. Even if connect were allowed it could not reach a
    # service belonging to anyone else.
    with socket.socket() as endpoint:
        endpoint.bind(("127.0.0.1", 0))
        # Leave a high descriptor open in the host, out of the way of
        # the low numbers the runtime itself may reuse after exec.
        with os.fdopen(fcntl.fcntl(endpoint, fcntl.F_DUPFD, 80), "rb") as marker:
            fd = marker.fileno()
            request = f"{endpoint.getsockname()[1]} {fd} {home}\n".encode()
            answer = run(profile, request, package, (fd,)).decode()
    print(profile, answer, flush=True)
    scratch, denials, gpu = answer.splitlines()
    assert scratch.startswith("scratch ") and not Path(scratch[8:]).exists()
    assert denials == "network=1 home=1 library=1 pasteboard=1 windowserver=1"
    assert gpu == ("gpu=open" if profile == "gpu" else "gpu=denied")


def refusals(package, render):
    # Supply a scratch link resolving into pw_dir to the real trampoline.
    with tempfile.TemporaryDirectory(dir=home) as inside:
        link = package.parent / "scratch-link"
        link.symlink_to(inside)
        reader, writer = os.pipe()
        with os.fdopen(reader, "rb") as status:
            with os.fdopen(writer, "wb"):
                result = subprocess.run(
                    [footplate, "--view-cage", "cpu", "--package", package, "--", render],
                    env={"HOME": str(link), "FOOTPLATE_CAGE_STATUS": str(writer)},
                    pass_fds=(writer,), input=b"", capture_output=True, timeout=20,
                )
            assert result.returncode and b"overlaps your home" in result.stderr
            assert b"overlaps your home" in status.read()
        print("scratch inside pw_dir refused with the reason on the status pipe")

    # A failed exec after sandbox_init must never reach the request.
    render.chmod(0o600)
    result = subprocess.run(
        [footplate, "--view-proof", "cpu", "--package", package],
        input=b"probe\n", capture_output=True, timeout=20,
    )
    assert result.returncode and b"View launcher:" in result.stderr
    assert not result.stdout and b"before request" not in result.stderr
    print("failed exec refused before request")
    render.chmod(0o755)


def frame(package):
    request = {
        "api": "lines-v1", "id": 1, "screen": [640, 480, 1],
        "dark": False, "camera": [1, 0, 0],
        "data": {"depots": [{"name": "works", "flows": [{
            "name": "0", "label": "default", "stages": [
                {"stage": "build", "group": "builders", "terminal": False, "human": False},
                {"stage": "land", "group": "", "terminal": True}
            ]
        }]}]},
    }
    reply = run("gpu", (json.dumps(request) + "\n").encode(), package)
    end = 4 + int.from_bytes(reply[:4], "little")
    meta = json.loads(reply[4:end])
    pixels = reply[end:]
    assert meta["api"] == "lines-v1" and meta["id"] == 1 and meta["size"] == [640, 480]
    assert len(pixels) == 640 * 480 * 4
    colours = len(set(zip(*[iter(pixels)] * 4)))
    assert colours > 1
    print(f"Signalbox {meta['size']}, {len(pixels)} BGRA bytes, {colours} colours")


with tempfile.TemporaryDirectory() as directory:
    base = Path(directory)
    package = base / "view"
    render = package / "Render.app/Contents/MacOS/render"
    render.parent.mkdir(parents=True)
    subprocess.run(["/usr/bin/cc", Path(__file__).with_name("view-cage-mac.c"),
                    "-framework", "IOKit", "-o", render], check=True)
    refusals(package, render)
    for profile in ("cpu", "gpu"):
        probe(profile, package)

    entitlements = base / "both.plist"
    entitlements.write_bytes(plistlib.dumps({"com.apple.security.app-sandbox": True,
                                            "com.apple.security.inherit": True}))
    subprocess.run(["/usr/bin/codesign", "-f", "-s", "-", "--entitlements", entitlements,
                    render], check=True)
    try:
        probe("cpu", package)
        print("app-sandbox + inherit started and passed")
    except subprocess.CalledProcessError:
        print("app-sandbox + inherit failed to run")

    shutil.copy2(signalbox, render)
    shutil.copytree(assets, render.parent.parent / "Resources/assets")
    frame(package)
