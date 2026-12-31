"""Build the portable Turkish speech subdirectory using x86_64 MinGW and Python 3.12+."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import urllib.request
import zipfile


def download(cache, url, expected):
    dest = cache / url.split("/")[-1]
    if not dest.exists():
        urllib.request.urlretrieve(url, dest)
    with dest.open("rb") as file:
        if hashlib.file_digest(file, "sha256").hexdigest() != expected:
            raise SystemExit(f"SHA256 mismatch for {dest}")
    return dest


def build(out, cache, cc):
    cache.mkdir(parents=True, exist_ok=True)
    out.mkdir(parents=True, exist_ok=True)
    base = "https://github.com/k2-fsa/sherpa-onnx/releases/download/"
    model = download(cache, base + "asr-models/sherpa-onnx-whisper-small.tar.bz2",
                     "486a46afbb7ba798507190ffe02fea2dd726049af212e774537efac6afb210a6")
    speech = download(cache, base + "tts-models/vits-piper-tr_TR-fahrettin-medium.tar.bz2",
                      "2ee3c18b5dc0a5faf913f995b027163befa6e7a6ad2f5c6b8a2e99fe1aad8b6d")
    ort = download(cache, "https://files.pythonhosted.org/packages/f6/c4/fd9c4cb8bf6b4d5edc468df6d097758c762f010226789f88bfc8c0bf2a19/sherpa_onnx_core-1.12.26-py3-none-win_amd64.whl",
                   "509ec6f8e50193a487f20ad488c49291a04b6a544934fbf84786a61b57ed17be")
    vad = download(cache, "https://raw.githubusercontent.com/snakers4/silero-vad/v6.3/src/silero_vad/data/silero_vad.onnx",
                   "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31")
    shutil.copy(vad, out / vad.name)
    for archive in (model, speech):
        with tarfile.open(archive, mode="r|bz2") as bundle:
            for item in bundle:
                path = Path(*Path(item.name).parts[1:])
                if path.name in {"small-encoder.int8.onnx", "small-decoder.int8.onnx",
                                 "small-tokens.txt", "tokens.txt", "MODEL_CARD",
                                 "tr_TR-fahrettin-medium.onnx"} or path.parts[:1] == ("espeak-ng-data",):
                    item.name = path.as_posix()
                    bundle.extract(item, out, filter="data")
    with tempfile.TemporaryDirectory() as folder:
        with zipfile.ZipFile(ort) as wheel:
            wheel.extractall(folder)
        root = Path(folder) / "sherpa_onnx"
        for name in ("onnxruntime.dll", "sherpa-onnx-c-api.dll"):
            shutil.copy(root / "lib" / name, out / name)
        source = Path(__file__).resolve().parents[1] / "crates/buadive-voice/native/panel_asr.c"
        subprocess.run([cc, "-O3", "-s", "-I", root / "include", source, out / "sherpa-onnx-c-api.dll",
                        "-o", out / "boru-ses.exe"], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path, help="Path to buadive.exe")
    parser.add_argument("--cache", type=Path, default=Path("artifacts/voice-cache"))
    parser.add_argument("--cc", default="x86_64-w64-mingw32-gcc")
    args = parser.parse_args()
    build(args.exe.resolve().with_name("ses"), args.cache, args.cc)
