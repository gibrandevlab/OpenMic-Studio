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
| 08–11 | belum |
| 12-integrasi-rilis | selesai (lokal; commit 7c85ee7; artefak CI/rilis belum terverifikasi) |

## 01–06 (ringkas)
- 01: scaffold Tauri v2 + React 19 + TS strict + Vite + Tailwind v4; versi terkunci.
- 02: shell, kartu, komponen UI; 03: enumerasi perangkat + hot-plug; 04: stream input, downmix, meter raw.
- 05: monitoring tersmoothing, mute instan, ring buffer SPSC + resampler; monitoring default OFF.
- 06: trait `Processor`; HPF/gate/compressor/limiter lewat atomik `SharedEffects`; `get_effects`/`set_effects`; rantai dipasang di callback input saat monitoring.

## 07-eq
- `DEFAULT_EQ_BANDS`: 8 band (low shelf 100 Hz, 6 peaking 250 Hz–8 kHz, high shelf 12 kHz), RBJ; freq 20–20000, gain ±12 dB, Q 0,1–10 dengan clamp + fallback non-finite.
- `EqProcessor` (`dsp/eq.rs`): koefisien di-crossfade 10 ms saat berubah; gain 0/bypass memakai identitas sehingga sinyal tidak berubah.
- `SharedEq` atomik + `get_eq`/`set_eq`; urutan callback: gain → HPF → gate → EQ → compressor → limiter (RNNoise belum ada).
- Frontend: preset Simple dengan nilai di satu file `src/data/eqPresets.ts` (Original, Vocal, Podcast, Warm, Deep, Bright, Gaming); mode Pro berisi jenis filter, slider freq/gain/Q per band, dan kurva SVG skala log 20 Hz–20 kHz yang bisa di-drag (plus tombol panah).
- Tes: respons peaking & shelf vs RBJ, Original identitas persis, clamp/serialisasi camelCase, crossfade tanpa klik.

## 12-integrasi-rilis
- `tauri-plugin-global-shortcut` + fitur `tray-icon`: pintasan mute global default Ctrl+Shift+M, bisa diubah dari Settings, disimpan di `settings.json` (direktori config `directories`); bentrok ditolak dan pintasan lama tetap aktif.
- Tray: Mute (centang), Tampilkan, Keluar; status mute sinkron lewat event `mute-changed` dan centang menu.
- CI membangun bundle installer tiga OS + checksum SHA-256 (`scripts/generate-checksums.mjs`) dan mengunggah artefak; `release.yml` untuk tag `v*` menerbitkan aset rilis.
- Tabel uji manual per OS: `docs/UJI-MANUAL.md`, termasuk catatan batasan Wayland.

## Keputusan
- EQ diletakkan setelah gate dan sebelum compressor; smoothing memakai crossfade dua biquad per band.
- Preset hanya berisi gain terhadap band default; mengubah freq/Q/jenis di mode Pro menandai preset menjadi Kustom.
- `EffectsParams` tetap untuk efek dinamis; EQ memiliki parameter dan command sendiri.

## Masalah terbuka
- RNNoise (08), recorder, library/export, preset/config (09–11) belum ada; EQ dan efek belum diterapkan ke rekaman.
- Artefak CI/rilis tiga OS dan checksum belum diverifikasi; di Wayland pintasan global dapat dibatasi compositor.
- Tray, pintasan global, dan EQ nyata belum diuji di hardware.
## Belum diuji
- Windows/macOS/Linux: instalasi bundle, tray, hotkey global/ubah/bentrok, EQ dengan mikrofon nyata, checksum artefak CI (lihat `docs/UJI-MANUAL.md`).

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`: lulus (58 tes).
- `node --check scripts/generate-checksums.mjs`: lulus.
- `npm run tauri build`: lulus (bundle MSI + NSIS); checksum SHA-256 kedua artefak dibuat dan cocok dengan `Get-FileHash`.
