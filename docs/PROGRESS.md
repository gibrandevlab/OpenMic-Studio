# Progres

| Sesi | Status |
|---|---|
| 01-konfigurasi | selesai (lokal) |
| 02-ui-shell | selesai (lokal) |
| 03-perangkat | selesai (lokal + hardware Windows) |
| 04-engine-meter | selesai (lokal + stream nyata) |
| 05–12 | belum |

## 01-konfigurasi
- Scaffold Tauri v2 + React 19 + TS strict + Vite + Tailwind v4 + lucide-react; jendela 1100x720 (min 900x600), identifier `com.gibrandevlab.openmicstudio`, capability `default` hanya `core:default`.
- macOS Info.plist/Entitlements audio-input; CI GitHub Actions; CSP `null`. Versi terkunci (Tauri 2.13.1, React 19.3.1, TS 7.1.2, Vite 8.4.5, Tailwind 4.3.5, lucide-react 1.96.0).

## 02-ui-shell
- Shell: top bar (logo, dropdown mic, refresh, badge status, settings), sidebar 6 tab, kartu, status bar.
- Komponen reusable: Card, Toggle, Slider, Select; keyboard sidebar; Ctrl+Shift+M mute (listener window). Tab memakai `hidden`.

## 03-perangkat
- cpal 0.18.2 (DeviceId stabil); command `list_devices()` -> `{ inputs, outputs }` berisi `id, name, isDefault, sampleRates, channels`.
- Hot-plug: thread polling 2 detik, emit `devices-changed` hanya jika snapshot berubah; UI memuat perangkat asli, pilihan terputus dipertahankan (status "Disconnected"), fallback mock hanya di browser.

## 04-engine-meter
- `audio/engine.rs`: command `start_meter(deviceId)` / `stop_meter`; stream input dibangun, dijalankan, dan di-drop di thread `audio-stream` (Stream tidak pernah pindah thread). Format f32/i16/u16 didukung, downmix mono merata-ratakan kanal. Error stream menghentikan stream; Xrun diabaikan.
- Callback audio hanya menghitung peak/RMS blok + clipping di stack lalu menulis atomik (tanpa alokasi/lock/I/O/emit). Thread `meter-emitter` mengirim event `meter` tiap 33 ms (±30 FPS) dengan payload `{ peakDb, rmsDb, peakHoldDb, clipping }`; dianggap hening bila tidak ada callback >500 ms, dan payload hening dikirim saat berhenti.
- `audio/meter.rs`: dBFS lantai -60, RMS blok, peak hold 1,5 detik, indikator clipping ditahan 1,5 detik (ambang 0,999).
- UI: VU meter Control memakai Peak/RMS + penanda peak hold + status clipping; status bar memakai RMS + badge Clip; level direset saat stream berhenti; command start/stop diantrikan di frontend agar tidak balapan. Mute tidak memengaruhi meter raw (raw = sebelum gain). Engine dihentikan saat `RunEvent::Exit`.

## Keputusan
- Hanya host audio default cpal yang dienumerasi; ID memakai `DeviceId.to_string()`; sample rate/kanal dari konfigurasi default perangkat; format selain f32/i16/u16 ditolak dengan pesan jelas.
- Error `PermissionDenied`/`HostUnavailable`/`DeviceBusy` dipetakan ke pesan jelas; banner `role=alert`.

## Masalah terbuka
- Belum ada pemrosesan DSP (gain/HPF/RNNoise/gate/EQ/compressor/limiter); UI hanya menampilkan Raw (peak/RMS), belum ada nilai "Processed".
- Perangkat dengan nama sama punya ID berbeda, tetapi label dropdown belum dibedakan selain ID.

## Belum diuji
- Respons meter terhadap suara nyata di atas lantai -60 dB: mikrofon uji (PD200X, AMD Array, Maono) menghasilkan sekitar -78 s.d. -99 dBFS selama pengujian, sehingga UI tampak di -60 dB. Stream terbuka dan callback menerima data (299 callback / 3 detik).
- Cabut/pasang fisik, Linux/macOS, izin ditolak nyata, `tauri build`/bundle.

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`: lulus (17 tes).
- `tauri dev` + WebView2 CDP: perangkat asli terpilih (48 kHz, 1 ch), tanpa banner error; UI diuji dengan event meter sintetis (command debug sementara, sudah dihapus) menampilkan peak/RMS/peak hold/clipping, lalu kembali ke lantai setelah event berhenti.
