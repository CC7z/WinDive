"""End-to-end, no external website or provider. Run against an isolated Linux X display."""
import ctypes as ct
import json
import os
from pathlib import Path
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import tempfile
import threading
import time
import tkinter as tk


class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"""<!doctype html><title>Boru</title>
        <input id="draft"><button onclick="document.querySelector('output').textContent =
        document.querySelector('input').value">Save</button><output></output>"""
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def observe_desktop():
    x = ct.CDLL("libX11.so.6")
    x.XOpenDisplay.restype = ct.c_void_p
    display = ct.c_void_p(x.XOpenDisplay(None))
    assert display, "Use xvfb-run -a"
    x.XDefaultRootWindow.restype = ct.c_ulong
    root = ct.c_ulong(x.XDefaultRootWindow(display))
    focus, child, window, revert = ct.c_ulong(), ct.c_ulong(), ct.c_ulong(), ct.c_int()
    coords = [ct.c_int() for _ in range(5)]

    def read():
        x.XGetInputFocus(display, ct.byref(focus), ct.byref(revert))
        assert x.XQueryPointer(display, root, ct.byref(window), ct.byref(child),
                               *(ct.byref(c) for c in coords))
        return focus.value, coords[0].value, coords[1].value
    return read


def main(exe):
    window = tk.Tk()
    window.title("Foreground input fixture")
    entry = tk.Entry(window)
    entry.pack()
    window.update()
    entry.focus_force()
    window.update()
    entry.insert(0, "foreground")
    window.clipboard_clear()
    window.clipboard_append("keep this clipboard")
    desktop = observe_desktop()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Fixture)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    plan = {"steps": [
        {"op": "web", "url": f"http://127.0.0.1:{server.server_port}/", "steps": [
            {"op": "fill", "selector": "#draft", "value": "Merhaba BörüAI"},
            {"op": "click", "selector": "button"},
            {"op": "read", "selector": "output"}
        ]},
        {"op": "note", "text": "{sonuç}"},
        {"op": "calculate", "expression": "12 x 3"},
        {"op": "csv", "cells": ["test", "{sonuç}"]}
    ]}
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        env = dict(os.environ, XDG_DATA_HOME=tmp, XDG_CONFIG_HOME=tmp)
        data = root / "Boru" / "background"
        src = root / "task.json"
        src.write_text(json.dumps(plan), encoding="utf8")
        original = desktop()
        assert original[0] > 1
        chars = 0
        cases = [
            ["background", "--plan", str(src), "--learn", "deneme"],
            ["background", "görev deneme"],
            ["focus", "--ask", "görev deneme"],
        ]
        for args in cases:
            before = chars
            process = subprocess.Popen([exe, *args], env=env, stdout=subprocess.PIPE, text=True)
            try:
                deadline = time.monotonic() + 100
                while process.poll() is None:
                    window.update()
                    assert window.focus_get() is entry
                    if chars - before < 64:
                        entry.event_generate("<KeyPress-a>")
                        entry.event_generate("<KeyRelease-a>")
                        chars += 1
                    assert desktop() == original, "Foreground or pointer moved"
                    assert time.monotonic() < deadline
                    time.sleep(0.02)
                assert chars > before, "No simultaneous text input"
                result = process.stdout.read()
                print(result)
                assert process.returncode == 0 and "Merhaba BörüAI" in result
            finally:
                if process.poll() is None:
                    process.kill()
                process.wait()
            src.unlink(missing_ok=True)
        assert (data / "notlar.txt").read_text().splitlines() == ["Merhaba BörüAI"] * len(cases)
        assert (data / "tablo.csv").read_text().splitlines() == ['"test","36"'] * len(cases)
        assert desktop() == original
        assert chars > 0 and entry.get() == "foreground" + "a" * chars
        assert window.clipboard_get() == "keep this clipboard"
        print("PASS", original, "typed:", chars)
    window.destroy()
    server.shutdown()


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "target/debug/BörüAI")
