# Progres

| Sesi | Status |
|---|---|
| 01-konfigurasi | selesai (lokal) |
| 02-ui-shell | selesai (lokal) |
| 03-perangkat | selesai (lokal + hardware Windows) |
| 04–12 | belum |

## 01-konfigurasi
- Scaffold Tauri v2 + React 19 + TS strict + Vite + Tailwind v4 + lucide-react; struktur folder sesuai AGENTS.
- Jendela 1100x720 (min 900x600), identifier `com.gibrandevlab.openmicstudio`, capability `default` hanya `core:default`.
- macOS Info.plist/Entitlements audio-input; CI GitHub Actions; CSP `null` (ditinjau saat API ditambah).
- Versi terkunci (Tauri 2.13.1, React 19.3.1, TS 7.1.2, Vite 8.4.5, Tailwind 4.3.5, lucide-react 1.96.0).

## 02-ui-shell
- Shell: top bar (logo, dropdown mic, refresh, badge status, settings), sidebar 6 tab, kartu, status bar.
- Komponen reusable: Card, Toggle, Slider, Select; keyboard sidebar; Ctrl+Shift+M mute (listener window, belum global).
- Data mock terpusat di `src/data/mock.ts`; tab memakai `hidden`; belum ada command Tauri.

## 03-perangkat
- cpal 0.18.2 (DeviceId stabil, bukan indeks); command `list_devices()` -> `{ inputs, outputs }` berisi `id, name, isDefault, sampleRates, channels`.
- Hot-plug: thread `devices-watcher` polling 2 detik, emit `devices-changed` hanya jika snapshot berubah; error sementara diabaikan lalu dicoba lagi.
- UI memuat perangkat asli via invoke + listen; refresh memanggil `list_devices`; fallback mock hanya di browser non-Tauri.
- Pilihan yang terputus dipertahankan (ID sama) -> status "Disconnected"; muncul lagi -> "Terhubung"/"Tersedia".
- Belum ada stream audio di sesi ini, jadi penghentian stream saat perangkat dicabut belum diimplementasi (menyusul di engine).

## Keputusan
- Hanya host audio default cpal yang dienumerasi; ID memakai `DeviceId.to_string()`.
- `sampleRates` = sample rate umum dalam rentang + endpoint + default; `channels` = maksimum dari rentang.
- UI memilih default sistem sebagai pilihan awal; pilihan pengguna tidak dikembalikan ke default saat refresh.
- Error `PermissionDenied`/`HostUnavailable` dipetakan ke pesan jelas; UI menampilkan banner `role=alert`.

## Masalah terbuka
- "Hentikan stream saat dicabut" belum dapat diuji karena stream audio belum ada; status disconnected diturunkan dari daftar perangkat.
- Dua perangkat bernama sama punya ID cpal berbeda, tetapi label dropdown belum dibedakan selain ID.

## Belum diuji
- Cabut/pasang fisik belum diuji (enumerasi hardware nyata + simulasi event sudah dicek); Linux/macOS belum dijalankan.
- Permission denied nyata (macOS/Linux) belum diuji; hanya pemetaan error.
- `tauri build`/bundle belum dijalankan.

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`: lulus (4 tes).
- Enumerasi nyata: 2 input (Maono AI Microphone, AMD Audio Device default) dan 2 output terdeteksi.
- `tauri dev` + WebView2 CDP: dropdown berisi perangkat asli, status "Terhubung"; simulasi `devices-changed` perangkat terpilih hilang -> "Disconnected" dan pilihan dipertahankan, muncul kembali -> "Terhubung", tanpa crash.
