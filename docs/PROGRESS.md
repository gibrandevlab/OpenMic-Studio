# Progres

| Sesi | Status |
|---|---|
| 01-konfigurasi | selesai (lokal) |
| 02-ui-shell | selesai (lokal) |
| 03-perangkat | selesai (lokal + hardware Windows) |
| 04-engine-meter | selesai (lokal + stream nyata) |
| 05-gain-monitor | selesai (lokal + monitor nyata 10 menit Windows) |
| 06–12 | belum |

## 01–04 (ringkas)
- 01: scaffold Tauri v2 + React 19 + TS strict + Vite + Tailwind v4; jendela 1100x720; capability minimal; macOS plist/entitlements; CI; CSP `null`; versi terkunci.
- 02: shell top bar, sidebar 6 tab, kartu, status bar; komponen Card/Toggle/Slider/Select; Ctrl+Shift+M.
- 03: cpal 0.18.2; `list_devices` input/output; hot-plug polling 2 detik → `devices-changed`; pilihan terputus dipertahankan; fallback mock browser.
- 04: `start_meter`/`stop_meter`; stream input dibangun, dijalankan, di-drop di thread pemilik; f32/i16/u16; downmix mono; meter atomik tiap 33 ms; payload hening saat berhenti; mute tidak memengaruhi meter raw.

## 05-gain-monitor
- Gain −24..+24 dB dan volume monitor 0–100% lewat atomic + smoothing 10 ms; mute instan memaksa output senyap dan mengosongkan antrean.
- Monitoring default OFF, output bisa dipilih; peringatan feedback tampil bila nama output tidak cocok pola headphone (heuristik).
- Ring buffer SPSC `ringbuf` 16.384 sampel input→output; resampler interpolasi linier + kendali drift ±1% dengan target isi 20 ms; high-water trim 4× target mencegah latensi menumpuk; underrun diisi senyap; output f32/i16/u16; mono di-upmix ke semua kanal.
- Callback output tidak memakai blocking lock; hanya `Mutex::try_lock` non-blocking untuk mengambil consumer, dan kontrol mengambil consumer setelah stream dihentikan.
- Event `monitor-status` tiap 500 ms: `{active, latencyMs, underrunFrames, droppedSamples, inputSampleRate, outputSampleRate, error}`.
- UI Control: slider gain, toggle Monitoring, pilih output, volume monitor, peringatan feedback, status latensi/underrun/drop/konversi rate. Monitor dipulihkan saat input diganti; error output mematikan monitoring dan tampil di banner.

## Keputusan
- Latensi terukur = sampel input di ring + sampel ditahan resampler (queue/buffer, target 20 ms), bukan total latensi OS/perangkat.
- Deteksi headphone hanya berdasarkan nama perangkat karena tidak ada flag portabel; gain, volume, dan pilihan perangkat belum dipersist.

## Masalah terbuka
- Startup monitor dapat mencatat underrun/drop satu kali saat antrean awal menumpuk; setelah itu stabil (soak: underrun 40, drop 0).
- Meter masih raw (sebelum gain) dan DSP lain belum ada.
- Belum ada nilai "Processed"; belum ada rekaman.

## Belum diuji
- Input/output dengan sample rate berbeda pada hardware nyata (konversi diuji lewat unit test), cabut output saat monitoring, Linux/macOS, izin ditolak nyata, `tauri build`/bundle.

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`: lulus (34 tes).
- Soak monitor 10 menit 13 detik (19:11:17–19:21:30, mic PD200X 48 kHz 1 ch → output Realtek 48 kHz, volume 0%): latensi antrean 19.3–19.4 ms stabil, underrun 40 (awal), drop 0.
- `tauri dev` + CDP: default monitoring OFF, volume 0 lewat slider, toggle monitoring, pilihan output, state `get_audio_state` cocok, peringatan feedback tampil.
