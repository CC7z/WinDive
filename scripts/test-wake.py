"""Check the relay with a fake packet sink. No broadcast traffic."""

from http.client import HTTPConnection
from threading import Thread
from wake_relay import relay

sent = []
key = "x" * 43
with relay(0, key, "02:01:02:03:04:05", sent.append) as server:
    worker = Thread(target=server.serve_forever, daemon=True)
    worker.start()
    try:
        for path, token, expected in [
            ("/wake", "", 403),
            ("/other", key, 400),
            ("/wake", key, 204),
            ("/wake", key, 429),
        ]:
            client = HTTPConnection(*server.server_address, timeout=2)
            client.request("POST", path, b"", {"Authorization": "Bearer " + token})
            assert client.getresponse().status == expected
            client.close()
        assert sent == [b"\xff" * 6 + bytes.fromhex("020102030405") * 16]
    finally:
        server.shutdown()
        worker.join()
print("PASS")
