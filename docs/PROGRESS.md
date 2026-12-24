# Progres

| Sesi | Status |
|---|---|
| 01-konfigurasi | selesai (lokal) |
| 02-ui-shell | selesai (lokal) |
| 03-perangkat | selesai (lokal + hardware Windows) |
| 04-engine-meter | selesai (lokal + stream nyata) |
| 05-gain-monitor | selesai (lokal + monitor nyata 10 menit Windows) |
| 06-dsp-dinamika | selesai (lokal) |
| 07–12 | belum |

## 01–05 (ringkas)
- 01: scaffold Tauri v2 + React 19 + TS strict + Vite + Tailwind v4; CSP `null`; versi terkunci.
- 02: shell, kartu, komponen UI; 03: enumerasi perangkat + hot-plug; 04: stream input, downmix, meter raw atomik.
- 05: gain/volume monitor tersmoothing, mute instan, ring buffer SPSC + resampler drift ±1%; status monitor 500 ms.
- Monitoring default OFF; pilihan output/peringatan feedback heuristik nama; gain/volume/output belum dipersist.

## 06-dsp-dinamika
- Trait `Processor` (`process`, `set_params`, `reset`) dengan bypass per tahap.
- HPF RBJ orde 2 (40–300 Hz, default 80), gate (threshold −80..0 dB, attack 0,1–100 ms, release 10–1000 ms), compressor (threshold −60..0 dB, ratio 1–20, attack 0,1–100 ms, release 10–1000 ms, makeup 0–24 dB), limiter (ceiling −12..0 dB, default −1).
- Parameter lewat atomik `SharedEffects`; command `get_effects`/`set_effects` dengan clamp di backend. Rantai HPF → gate → compressor → limiter dipasang di callback input setelah gain, hanya saat monitoring; state di-reset saat monitoring mulai. Tanpa alokasi/lock di callback.
- Halaman Effects memuat `get_effects` dan mengirim `set_effects` (debounce 60 ms); slider lengkap sesuai rentang.
- Unit test sintetis: HPF meredam 30 Hz dan melewatkan 1 kHz, gate menutup/membuka, compressor sesuai kurva, limiter dan rantai tidak melewati ceiling, bypass, clamp, serialisasi camelCase.

## Keputusan
- Filter ditulis sendiri (RBJ) tanpa dependensi baru; meter tetap raw sebelum gain; efek baru diterapkan pada jalur monitor.

## Masalah terbuka
- DSP belum diterapkan ke rekaman (perekam belum ada); RNNoise/EQ dan meter "Processed" belum ada.
- Perubahan cutoff/ceiling belum di-smoothing penuh sehingga bisa menimbulkan klik kecil.

## Belum diuji
- Hardware nyata dengan gate/compressor/limiter aktif, pengaruh efek ke latensi monitor, UI Effects lewat `tauri dev` (baru diverifikasi build), Linux/macOS, bundle.

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`: lulus (47 tes).
