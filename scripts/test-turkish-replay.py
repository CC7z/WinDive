"""Run real PCM recordings through the compiled app. Uses a temporary notes directory."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument("--exe", default="target/debug/buadive")
parser.add_argument("--onnx-dir", type=Path)
options = parser.parse_args()
samples = Path(__file__).resolve().parents[1] / "tests" / "voice-tr"
files = ["math", "math2", "note2", "read", "negative", "stop"]
args = [str(Path(options.exe).resolve()), "replay-voice", "--execute", "--background"]
if options.onnx_dir:
    args.extend(["--onnx-dir", str(options.onnx_dir.resolve())])
args.extend(name + ".wav" for name in files)
with tempfile.TemporaryDirectory() as tmp:
    env = dict(os.environ, XDG_DATA_HOME=tmp, LOCALAPPDATA=tmp, RUST_LOG="error")
    proc = subprocess.run(args, cwd=samples, env=env, capture_output=True,
                          encoding="utf-8", timeout=300)
    if proc.returncode:
        raise SystemExit(proc.stderr)
    events = [json.loads(line) for line in proc.stdout.splitlines() if line.startswith("{")]
    for event in events:
        print(json.dumps(event, ensure_ascii=False))
    assert [e["action"] for e in events] == ["background"] * 4 + ["rejected", "stop"]
    assert [e["output"] for e in events[:2]] == ["12", "36"]
    assert events[3]["output"].strip().lower().rstrip(".") == "bugün hava çok güzel"
    assert all(not e["launched"] for e in events)
    assert events[5]["signal"] == "Stop"
