#!/usr/bin/env python3
"""
OpenMic Studio — RVC v2 Python Sidecar (Opsi A)

Protokol IPC berbasis JSON Lines lewat stdin/stdout.
Dipakai untuk memuat dan menjalankan model `.pth` dari:
  https://huggingface.co/aa444rt/RVC_V2_models_5_japanese_womens

Dependensi (opsional, diinstal oleh pengguna):
  pip install torch torchaudio numpy soundfile rvc-python

Catatan:
  - Repo sumber menyarankan index_rate = 0 (lihat folder Index-file-Please-Set-Index-Rate0).
  - Sidecar berjalan di proses terpisah sehingga audio callback Rust `cpal` tetap real-time.
"""

from __future__ import annotations

import base64
import json
import os
import sys
import tempfile
from typing import Any, Optional


# Simpan handle stdout asli khusus untuk IPC JSON Lines agar log dari
# fairseq/rvc_python/tqdm tidak merusak parsing JSON di Rust.
_IPC_OUT = sys.stdout
sys.stdout = sys.stderr


def send(payload: dict[str, Any]) -> None:
    _IPC_OUT.write(json.dumps(payload, ensure_ascii=False) + "\n")
    _IPC_OUT.flush()


class RvcSidecar:
    def __init__(self) -> None:
        self.model_path: Optional[str] = None
        self.pitch: int = 0
        self.index_rate: float = 0.0
        self.loaded: bool = False
        self.backend: Optional[Any] = None
        self._prev_tail: Optional[Any] = None
        self._in_path: Optional[str] = None
        self._out_path: Optional[str] = None

    def _check_deps(self) -> dict[str, Any]:
        deps: dict[str, bool] = {}
        for pkg in ("torch", "numpy", "soundfile", "rvc_python"):
            try:
                __import__(pkg)
                deps[pkg] = True
            except Exception:
                deps[pkg] = False
        cuda = False
        if deps.get("torch"):
            try:
                import torch

                cuda = bool(torch.cuda.is_available())
            except Exception:
                cuda = False
        return {"deps": deps, "cuda": cuda}

    def handle(self, req: dict[str, Any]) -> dict[str, Any]:
        cmd = req.get("cmd")

        if cmd == "ping":
            return {"ok": True, "status": "ready", **self._check_deps()}

        if cmd == "load":
            path = str(req.get("modelPath", ""))
            if not path or not os.path.isfile(path):
                return {"ok": False, "error": f"File model tidak ditemukan: {path}"}
            self.model_path = path
            self.pitch = int(req.get("pitch", self.pitch))
            self.index_rate = float(req.get("indexRate", 0.0))

            try:
                from rvc_python.infer import RVCInference

                if self.backend is None:
                    import torch

                    device = "cuda:0" if torch.cuda.is_available() else "cpu"
                    self.backend = RVCInference(device=device)
                self.backend.load_model(path)
                self.loaded = True
                return {
                    "ok": True,
                    "loaded": True,
                    "modelPath": path,
                    "pitch": self.pitch,
                    "indexRate": self.index_rate,
                }
            except ImportError as exc:
                return {
                    "ok": False,
                    "error": (
                        "Paket Python RVC belum terpasang. Jalankan: "
                        "pip install torch torchaudio numpy soundfile rvc-python "
                        f"({exc})"
                    ),
                }
            except Exception as exc:
                self.loaded = False
                return {"ok": False, "error": f"Gagal memuat model RVC: {exc}"}

        if cmd == "unload":
            self.model_path = None
            self.loaded = False
            self.backend = None
            self._prev_tail = None
            for p in (self._in_path, self._out_path):
                if p and os.path.exists(p):
                    os.remove(p)
            self._in_path = None
            self._out_path = None
            return {"ok": True, "loaded": False}

        if cmd == "set_params":
            if "pitch" in req:
                self.pitch = max(-12, min(12, int(req["pitch"])))
            if "indexRate" in req:
                self.index_rate = max(0.0, min(1.0, float(req["indexRate"])))
            return {"ok": True, "pitch": self.pitch, "indexRate": self.index_rate}

        if cmd == "process_audio":
            if not self.loaded or self.backend is None:
                return {"ok": False, "error": "Model RVC belum dimuat."}
            audio_b64 = req.get("audioB64", "")
            sample_rate = int(req.get("sampleRate", 48000))
            if not audio_b64:
                return {"ok": False, "error": "Buffer audio kosong."}
            try:
                import numpy as np
                import soundfile as sf

                raw = base64.b64decode(audio_b64)
                samples = np.frombuffer(raw, dtype=np.float32)
                if samples.size == 0:
                    return {"ok": True, "audioB64": "", "sampleRate": sample_rate}

                if self._in_path is None:
                    with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as in_f:
                        self._in_path = in_f.name
                    self._out_path = self._in_path + ".out.wav"

                sf.write(self._in_path, samples, sample_rate)
                self.backend.set_params(
                    f0up_key=self.pitch,
                    index_rate=self.index_rate,
                )
                self.backend.infer_file(self._in_path, self._out_path)
                out_audio, out_sr = sf.read(self._out_path, dtype="float32")

                # Crossfade ~30 ms antar sambungan chunk agar transisi lebih halus
                fade_len = min(int(out_sr * 0.03), out_audio.size // 2)
                if fade_len > 0 and self._prev_tail is not None and self._prev_tail.size == fade_len:
                    fade_in = np.linspace(0.0, 1.0, fade_len, dtype=np.float32)
                    fade_out = 1.0 - fade_in
                    out_audio[:fade_len] = out_audio[:fade_len] * fade_in + self._prev_tail * fade_out
                if fade_len > 0 and out_audio.size >= fade_len:
                    self._prev_tail = out_audio[-fade_len:].copy()

                out_b64 = base64.b64encode(out_audio.tobytes()).decode("ascii")
                return {"ok": True, "audioB64": out_b64, "sampleRate": int(out_sr)}
            except Exception as exc:
                return {"ok": False, "error": f"Gagal memproses audio RVC: {exc}"}

        if cmd == "status":
            return {
                "ok": True,
                "loaded": self.loaded,
                "modelPath": self.model_path,
                "pitch": self.pitch,
                "indexRate": self.index_rate,
            }

        if cmd == "shutdown":
            return {"ok": True, "status": "bye"}

        return {"ok": False, "error": f"Perintah tidak dikenal: {cmd}"}


def main() -> int:
    sidecar = RvcSidecar()
    send({"ok": True, "event": "started", **sidecar._check_deps()})

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except json.JSONDecodeError as exc:
            send({"ok": False, "error": f"JSON tidak valid: {exc}"})
            continue

        resp = sidecar.handle(req)
        send(resp)
        if req.get("cmd") == "shutdown":
            break
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
