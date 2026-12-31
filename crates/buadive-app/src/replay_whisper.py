"""Optional offline test backend. Input is mono 16 kHz float32 PCM on stdin."""
from pathlib import Path
import sys

import numpy as np
import sherpa_onnx

root = Path(sys.argv[1])
recognizer = sherpa_onnx.OfflineRecognizer.from_whisper(
    encoder=str(root / "small-encoder.int8.onnx"),
    decoder=str(root / "small-decoder.int8.onnx"),
    tokens=str(root / "small-tokens.txt"),
    language="tr",
    task="transcribe",
    num_threads=3,
)
stream = recognizer.create_stream()
stream.accept_waveform(16000, np.frombuffer(sys.stdin.buffer.read(), dtype="<f4"))
recognizer.decode_stream(stream)
sys.stdout.buffer.write(stream.result.text.encode("utf-8"))
