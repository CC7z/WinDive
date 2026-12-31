"""Single-target Wake-on-LAN relay. Expose only through private Tailscale Serve."""

import argparse
import os
import re
import secrets
import socket
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path


def magic(mac):
    if not re.fullmatch(r"(?:[\da-fA-F]{2}[:-]){5}[\da-fA-F]{2}", mac):
        raise ValueError("Invalid Ethernet address")
    address = bytes.fromhex(mac.replace(":", "").replace("-", ""))
    if address[0] & 1 or not any(address):
        raise ValueError("Unicast address required")
    return b"\xff" * 6 + address * 16


def broadcast(packet):
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as udp:
        udp.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        udp.sendto(packet, ("255.255.255.255", 9))


def relay(port, key, mac, deliver=broadcast):
    if not re.fullmatch(r"[A-Za-z0-9_-]{43}", key):
        raise ValueError("Invalid relay key")
    packet = magic(mac)
    last_wake = float("-inf")

    class Wake(BaseHTTPRequestHandler):
        def setup(self):
            self.request.settimeout(4)
            super().setup()

        def do_POST(self):
            nonlocal last_wake
            auth = self.headers.get("Authorization", "")
            if self.path != "/wake" or self.headers.get("Content-Length") != "0":
                self.send_error(400)
            elif not secrets.compare_digest(auth.encode(), ("Bearer " + key).encode()):
                self.send_error(403)
            elif time.monotonic() - last_wake < 15:
                self.send_error(429)
            else:
                try:
                    deliver(packet)
                except OSError:
                    self.send_error(503)
                    return
                last_wake = time.monotonic()
                self.send_response(204)
                self.end_headers()

        def log_message(self, *args):
            pass

    return HTTPServer(("127.0.0.1", port), Wake)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mac")
    parser.add_argument("--port", type=int, default=8790)
    parser.add_argument("--key-file", type=Path, default=Path.home() / ".boru-wake")
    args = parser.parse_args()
    magic(args.mac)
    if not args.key_file.exists():
        with os.fdopen(
            os.open(args.key_file, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "w"
        ) as f:
            f.write(secrets.token_urlsafe(32))
    print("Anahtar dosyası", args.key_file)
    with relay(args.port, args.key_file.read_text().strip(), args.mac) as server:
        server.serve_forever()
