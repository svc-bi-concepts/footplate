"""Close the normal debug app, first without a page and then with one.

FOOTPLATE_SHOT opens Pages against the loopback fixture. Only a real
WebView2 navigation counts. The cage proof has a different exit path.
"""

import ctypes as c
from ctypes import wintypes as w
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time

html = b"<!doctype html><title>Close check</title><p>Kept page</p>"
digest = hashlib.sha256(html).hexdigest()
user = dict(name="jo", cursor=5, notification_cursor=0)
at = "2026-12-10T16:05:00Z"
row = dict(id="pg-weekly", title="Weekly summary", originator="jo", version=1,
           published_at=at, author="yardmaster", shared=True)
file = dict(hash=digest, type="text/html; charset=utf-8", bytes=len(html), name="index.html")
note = dict(seq=6, kind="note", author="yardmaster", text="Summary", at=at, files=[file])
answers = dict(
    Head=20, Crew=[dict(name="yardmaster", enabled=True, state="running", status="idle")],
    Users=[user], GetUser=user, Peers=[], Settings=dict(operator="jo"),
    UserInbox=dict(mail=[], unread=0, last=0, **{"from": []}),
    UserNotifications=dict(notifications=[], unread=0, last=0),
    UserOpenAsks=dict(open=[], decided=[]), UserAsks=dict(open=[], decided=[]),
    Flows=dict(travelling=0, depots=[], unassigned=[]), Pages=[row],
    Bead=dict(id=row["id"], title=row["title"], stage="published", status="open",
              page_from="footplate-1wmf", notes=[note]),
)
stop = threading.Event()
loaded = threading.Event()


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path.startswith("/user/events"):
            self.send_response(200)
            self.send_header("Content-Type", "application/x-ndjson")
            self.send_header("Transfer-Encoding", "chunked")
            self.end_headers()
            stop.wait()
        elif self.path == "/user/me":
            self.reply(b'{"user":"jo","said_by":"laptop","yard":"south"}')
        elif self.path == "/user/blobs/" + digest:
            self.reply(html, "text/html")
        else:
            self.send_error(404)

    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        key = self.path.split("/")[-1]
        self.reply(json.dumps(dict(result=answers.get(key, []))).encode())
        if key == "Routes":
            loaded.set()

    def reply(self, data, mime="application/json"):
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("X-Yardr-Revision", "fake")
        self.send_header("X-Yardr-Pid", "1")
        self.end_headers()
        self.wfile.write(data)


def footplate_window(pid):
    """Find this launch's visible footplate window."""
    ui = c.windll.user32
    found = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def visit(hwnd, _):
        owner = w.DWORD()
        ui.GetWindowThreadProcessId(w.HWND(hwnd), c.byref(owner))
        if owner.value == pid and ui.IsWindowVisible(w.HWND(hwnd)):
            title = c.create_unicode_buffer(512)
            ui.GetWindowTextW(w.HWND(hwnd), title, len(title))
            if title.value.lower() == "footplate":
                found.append(w.HWND(hwnd))
        return True

    ui.EnumWindows(visit, 0)
    if len(found) != 1:
        raise RuntimeError(f"Expected one footplate window for {pid}, found {found}")
    return found[0]


def close_window(pid):
    """Post WM_CLOSE only to this launch's visible footplate window."""
    ui = c.windll.user32
    hwnd = footplate_window(pid)
    if not ui.PostMessageW(hwnd, 0x0010, 0, 0):
        raise c.WinError()


def quit_app(pid):
    """Send the app's Windows Ctrl+Q action to this launch."""
    ui = c.windll.user32
    hwnd = footplate_window(pid)
    ui.ShowWindow(hwnd, 9)  # SW_RESTORE
    if not ui.SetForegroundWindow(hwnd) and ui.GetForegroundWindow() != hwnd:
        raise RuntimeError(f"Could not focus footplate window {hwnd}")
    ui.keybd_event(0x11, 0, 0, 0)  # VK_CONTROL down
    ui.keybd_event(ord("Q"), 0, 0, 0)
    ui.keybd_event(ord("Q"), 0, 2, 0)  # KEYEVENTF_KEYUP
    ui.keybd_event(0x11, 0, 2, 0)


def run(home, port, dwell, quit_action=False):
    pages = dwell is not None
    close_by = "Ctrl+Q" if quit_action else "WM_CLOSE"
    print("No page" if not pages else f"Pages open for {dwell}s after navigation, then {close_by}")
    address = f"http://127.0.0.1:{port}"
    config = home / "footplate"
    config.mkdir()
    token = config / "yard.token"
    token.write_text("yardr-dev-fake\n" + address + "\n")
    yard = dict(name="south", address=address, token_file=token.name, web_view=address)
    (config / "settings.json").write_text(json.dumps(dict(open="south", yards=[yard])))
    env = {key: os.environ[key] for key in ("SystemRoot", "WINDIR", "PATH")}
    env.update(HOME=str(home), USERPROFILE=str(home), APPDATA=str(home),
               LOCALAPPDATA=str(home), TEMP=str(home), TMP=str(home))
    if pages:
        env["FOOTPLATE_SHOT"] = "pages"
    log = home / "output.txt"
    with log.open("wb") as out:
        app = subprocess.Popen(["target/debug/footplate.exe"], env=env,
                               stdout=out, stderr=subprocess.STDOUT)
        profile = config / "WebView2" / f"process-{app.pid}"
        try:
            until = time.monotonic() + 90
            while True:
                if app.poll() is not None or time.monotonic() > until:
                    raise RuntimeError("Window did not load")
                if pages:
                    output = log.read_bytes()
                    if b"WebView2 unavailable for kept pages" in output:
                        print("::notice::Skipping page launches on an unproved runtime")
                        pages = False
                    elif b"WebView2 navigation completed: success true" in output:
                        if not profile.is_dir():
                            raise RuntimeError(f"Missing profile at navigation: {profile}")
                        break
                if not pages and loaded.is_set():
                    break
                time.sleep(0.05)

            if pages and dwell:
                time.sleep(dwell)
            (quit_app if quit_action else close_window)(app.pid)
            start = time.monotonic()
            status = app.wait(timeout=2)
            print(f"{close_by} to exit {status} in {time.monotonic() - start:.3f}s")
            if status != 0:
                raise RuntimeError(f"Exit status {status}")
            if profile.exists():
                waited_line = (
                    "WebView2's browser process had not exited 1.75 s after "
                    f"the window closed; its folder {profile} is left for the next run"
                )
                output = log.read_text(errors="replace")
                if waited_line not in output:
                    raise RuntimeError(
                        f"WebView2 left {profile} without the quit-wait log line"
                    )
                removed_at_close = False
                print("left by the quit wait")
            else:
                removed_at_close = True
                print("clean close")
            if not removed_at_close:
                until = time.monotonic() + 10
                while True:
                    try:
                        shutil.rmtree(profile)
                        break
                    except FileNotFoundError:
                        break
                    except OSError as why:
                        if time.monotonic() >= until:
                            raise RuntimeError(
                                f"Browser process is still holding WebView2 folder "
                                f"{profile}: {why}"
                            )
                        time.sleep(0.2)
            return pages, removed_at_close
        finally:
            if app.poll() is None:
                app.kill()
                app.wait()
            print(log.read_text(errors="replace"))


with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    page_launches = 0
    removed_at_close = False
    try:
        for dwell, quit_action in ((None, False), (0, False), (0, False), (10, False), (0, True)):
            loaded.clear()
            with tempfile.TemporaryDirectory() as folder:
                drew, removed = run(Path(folder), server.server_port, dwell, quit_action)
                if dwell is not None and drew:
                    page_launches += 1
                    removed_at_close = removed_at_close or removed
                if dwell is not None and not drew:
                    break
        if page_launches and not removed_at_close:
            raise RuntimeError(
                "no page launch removed its WebView2 folder at close"
            )
    finally:
        stop.set()
        server.shutdown()
