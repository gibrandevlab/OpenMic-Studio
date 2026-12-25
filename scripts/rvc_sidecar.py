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

import json
import os
import sys
from typing import Any, Optional


def send(payload: dict[str, Any]) -> None:
    sys.stdout.write(json.dumps(payload, ensure_ascii=False) + "\n")
    sys.stdout.flush()


class RvcSidecar:
    def __init__(self) -> None:
        self.model_path: Optional[str] = None
        self.pitch: int = 0
        self.index_rate: float = 0.0
        self.loaded: bool = False
        self.backend: Optional[Any] = None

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
            return {"ok": True, "loaded": False}

        if cmd == "set_params":
            if "pitch" in req:
                self.pitch = max(-12, min(12, int(req["pitch"])))
            if "indexRate" in req:
                self.index_rate = max(0.0, min(1.0, float(req["indexRate"])))
            return {"ok": True, "pitch": self.pitch, "indexRate": self.index_rate}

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
