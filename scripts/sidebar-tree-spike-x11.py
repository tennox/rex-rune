#!/usr/bin/env python3
"""Screenshot the sidebar tree spike on a private server: sessions with their windows
beneath them, grouped by the `+<tag> · ` project-tag convention, light theme.

Requires rex, Xvfb, openbox, xdotool and ImageMagick's import. Set REX_BIN for a build
other than target/debug/rex-rune. No daily sessions, display or settings are used: one
private Rex server, private HOME/XDG directories, captures land in the run's work dir.
"""
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
BINARY = os.environ.get("REX_BIN", str(ROOT / "target/debug/rex-rune"))
SERVER = shutil.which("rex")
for tool in ("rex", "Xvfb", "openbox", "xdotool", "import"):
    assert shutil.which(tool), f"{tool} required"
work = Path(tempfile.mkdtemp(prefix="rex-sidebar-tree-"))
for name in ("home", "config", "state", "runtime", "cache", "captures"):
    (work / name).mkdir(mode=0o700)
for name in list(os.environ):
    if name.startswith(("REX_", "HERDR_")) or name in ("DBUS_SESSION_BUS_ADDRESS", "DISPLAY", "WAYLAND_DISPLAY"):
        del os.environ[name]
os.environ.update(HOME=str(work / "home"), XDG_CONFIG_HOME=str(work / "config"),
                  XDG_STATE_HOME=str(work / "state"), XDG_RUNTIME_DIR=str(work / "runtime"),
                  XDG_CACHE_HOME=str(work / "cache"), REX_BIN=BINARY,
                  REX_CAPTURE_OUT=str(work / "captures"), REX_SERVER="unix://" + str(work / "rex.sock"))
spec = importlib.util.spec_from_file_location("accept", ROOT / "scripts/rune-acceptance-x11.py")
accept = importlib.util.module_from_spec(spec)
spec.loader.exec_module(accept)


def api(method, **payload):
    return json.loads(subprocess.check_output(
        [SERVER, "--autostart=false", "--server", os.environ["REX_SERVER"],
         "api", "call", method, json.dumps(payload)], text=True, timeout=12))


def wait(predicate, description, timeout=10):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(.08)
    raise AssertionError(description)


server = None
desk = None
try:
    server = subprocess.Popen(
        [SERVER, "server", "run", "--listen", os.environ["REX_SERVER"],
         "--restore=false", "--config", "/dev/null", "--state-dir", str(work / "server")],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    wait(lambda: (work / "rex.sock").exists(), "private server did not start")
    # One session per project, windows named by the convention; the "Shell" one keeps the
    # default label, so its row shows the focused pane's terminal title instead.
    sid = api("session.create", label="nix-config", initial_windows=[
        {"window_label": "+nix/config · Fix rex tab naming", "layout": accept.SHELL},
        {"window_label": "+nix/config · Sidebar tree spike", "layout": accept.SHELL},
        {"window_label": "+zj-tree · Sidebar tree specs", "layout": accept.SHELL},
        {"window_label": "Shell", "layout": accept.SHELL},
    ])["session_id"]
    api("session.create", label="wovin", initial_windows=[
        {"window_label": "+wovin · Applog weaving", "layout": accept.SHELL},
        {"window_label": "+wovin · Thread shares", "layout": accept.SHELL},
    ])
    config = work / "workspace.json"

    def workspace(tree):
        config.write_text(json.dumps({
            "hosts": [{"label": "spike-private", "endpoint": os.environ["REX_SERVER"]}],
            "sidebar_open": True, "sidebar_tree": tree, "vertical_tabs": False,
            "sidebar_width": 300, "chrome_theme": "merino-light", "match_system_appearance": False,
        }))

    desk = accept.Desktop(size="1440x900")
    log = (work / "client.log").open("w")
    # A/B: the default sidebar (sessions only), then the tree.
    workspace(False)
    app, window = desk.launch(sid, config, size="1280x800", log=log)
    time.sleep(3)
    desk.capture(window, "sessions-only")
    app.terminate()
    app.wait(timeout=10)
    workspace(True)
    app, window = desk.launch(sid, config, size="1280x800", log=log)
    time.sleep(3)
    desk.capture(window, "sidebar-tree")
    app.terminate()
    app.wait(timeout=10)
    print("Sidebar tree captures:", work / "captures", flush=True)
finally:
    if desk is not None:
        desk.close()
    if server is not None:
        server.terminate()
        try:
            server.wait(timeout=5)
        except subprocess.TimeoutExpired:
            server.kill()
