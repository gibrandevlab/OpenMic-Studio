# Progres

| Sesi | Status |
|---|---|
| 01-konfigurasi | selesai (lokal) |
| 02-ui-shell | selesai (lokal) |
| 03-perangkat | selesai (lokal + hardware Windows) |
| 04-engine-meter | selesai (lokal + stream nyata) |
| 05-gain-monitor | selesai (lokal + monitor nyata 10 menit Windows) |
| 06-dsp-dinamika | selesai (lokal) |
| 07-eq | selesai (lokal; commit 7c85ee7) |
| 08-rnnoise | selesai (lokal) |
| 09-recorder | selesai (lokal) |
| 10-library-export | selesai (lokal) |
| 11-preset-config | selesai (lokal) |
| 12-integrasi-rilis | selesai (lokal; commit 7c85ee7; artefak CI/rilis belum terverifikasi) |
## 01–07 (ringkas)
- 01: scaffold Tauri v2 + React 19 + TS strict + Vite + Tailwind v4; 02: shell & komponen UI; 03: enumerasi perangkat + hot-plug; 04: stream input, downmix, meter raw; 05: monitoring, mute, ring SPSC + resampler; 06: HPF/gate/compressor/limiter lewat atomik; 07: EQ 8 band RBJ + crossfade 10 ms, preset Simple/Pro, kurva SVG.
## 08-rnnoise
- `RnNoiseProcessor` (nnnoiseless) di antara HPF dan gate; aktif default OFF, mix 0–100%; resample streaming ke 48 kHz frame 480 lalu kembali ke laju perangkat; latensi ~479 sampel (≈10 ms) terdokumentasi; dry delay sama agar campuran sejajar; tanpa alokasi di callback.

## 09-recorder
- `Recorder` menulis WAV mono 44,1/48 kHz 16/24-bit lewat thread penulis (ring SPSC), sumber Processed/Raw, mute membungkam, batas durasi, nama unik tanpa menimpa; finalisasi saat stop/keluar/putus. Pause/Resume, state + droppedSamples ke UI; opsi dan folder dari Settings.

## 10-library-export
- `library`: daftar WAV + metadata, rename/hapus aman (validasi satu komponen, tolak non-WAV), playback lewat asset protocol.
- `export`: WAV/MP3/FLAC (FFmpeg opsional, dideteksi dari PATH), resample, normalisasi LUFS (ebur128 mode I + true peak), limiter −1,5 dBFS, warning bila target gagal ±1 LU/peak; hasil pengukuran ditampilkan.

## 11-preset-config
- `config`: settings.json + presets.json berversi, tulis atomik (temp + rename), fallback default + warning bila rusak; hotkey ikut settings. Preset menyimpan EQ + efek; load/rename/hapus/simpan saat ini; perubahan sample rate/buffer input dipakai saat stream berikutnya dibuka.

## 12-integrasi-rilis
- Tray, hotkey global, CI tiga OS + checksum, release tag; tabel uji manual di `docs/UJI-MANUAL.md` (catatan Wayland).

## Keputusan
- RNNoise default OFF agar latensi nol saat tidak dipakai; sample rate rekaman dipilih terpisah dari sample rate input.
- Setting sample rate/buffer belum diterapkan langsung ke stream yang sedang aktif (butuh buka ulang stream).
- FFmpeg bersifat opsional; WAV selalu tersedia.

## Masalah terbuka
- Fitur 08–11 belum diuji dengan mikrofon/berkas nyata di hardware; FFmpeg belum diverifikasi.
- Artefak CI/rilis tiga OS dan checksum belum diverifikasi; di Wayland pintasan global dapat dibatasi compositor.

## Belum diuji
- Windows/macOS/Linux: RNNoise, rekaman+pause/finalisasi, library/rename/hapus/playback, export LUFS/MP3/FLAC, settings/preset, tray/hotkey, checksum CI (lihat `docs/UJI-MANUAL.md`).

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`: lulus (83 tes).
- `npm run tauri build`: lulus (bundle MSI + NSIS).
- Virtual Mic Output (ring buffer SPSC kedua, deteksi VB-CABLE/BlackHole/PipeWire, helper Linux `pactl`, UI Control & Settings): selesai secara lokal; belum diuji dengan VB-CABLE/Discord nyata.
- Voice Changer RVC v2 (sidecar Python `scripts/rvc_sidecar.py`, katalog 5 model `aa444rt/RVC_V2_models_5_japanese_womens`, download/hapus on-demand, toggle ON/OFF, pitch shift -12..+12 st, tab `Voice`): selesai secara lokal (85 tes lulus); inference audio real-time lewat sidecar Python belum diuji dengan model `.pth` + GPU/mic nyata.
