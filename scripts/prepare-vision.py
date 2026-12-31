"""Install the pinned, offline MediaPipe Hands runtime next to buadive."""

import argparse
import hashlib
import io
from pathlib import Path
import tarfile
from urllib.request import urlopen

URL = "https://registry.npmjs.org/@mediapipe/hands/-/hands-0.4.1675469240.tgz"
SHA = "bdd5be939c60cbd72a49f4b6141407683cf2a67263598e1a44757d70b3dfcb8a"

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("bin_dir", type=Path)
parser.add_argument("--archive", type=Path, help="Use an already downloaded .tgz")
opts = parser.parse_args()
if opts.archive:
    data = opts.archive.read_bytes()
else:
    with urlopen(URL, timeout=60) as response:
        data = response.read(32 * 1024 * 1024)
if hashlib.sha256(data).hexdigest() != SHA:
    raise SystemExit("MediaPipe SHA-256 mismatch")

dest = opts.bin_dir / "vision"
dest.mkdir(parents=True, exist_ok=True)
with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
    for member in archive:
        name = Path(member.name)
        if (
            member.isfile()
            and name.parent == Path("package")
            and name.suffix
            in {".tflite", ".binarypb", ".wasm", ".data", ".js", ".json"}
        ):
            (dest / name.name).write_bytes(archive.extractfile(member).read())
print("MediaPipe Hands 0.4.1675469240", dest)
