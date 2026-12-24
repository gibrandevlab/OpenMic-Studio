# Progres

| Sesi | Status |
|---|---|
| 01-konfigurasi | selesai (implementasi + verifikasi lokal) |
| 02–12 | belum |

## 01-konfigurasi
- Scaffold Tauri v2 + React + TypeScript strict + Vite + Tailwind v4 (plugin Vite) + lucide-react.
- `productName` "OpenMic Studio", identifier `com.gibrandevlab.openmicstudio`, jendela utama 1100x720 dengan minimum 900x600.
- Folder/modul kosong sesuai struktur: frontend `components`, `pages`, `hooks`, `types`, `lib/tauri.ts`; Rust `audio`, `dsp`, `recorder`, `config`.
- Capability `default` hanya memberi `core:default` pada jendela `main`; plugin opener tidak dipasang.
- macOS: `src-tauri/Info.plist` berisi `NSMicrophoneUsageDescription`; `Entitlements.plist` berisi `com.apple.security.device.audio-input` dan terhubung lewat `bundle.macOS.entitlements`.
- README memuat prasyarat Windows, macOS, dan Linux (WebKitGTK 4.1 + `libasound2-dev`).
- CI GitHub Actions: build frontend, fmt, clippy, test, dan `tauri build --no-bundle` di Windows/macOS/Ubuntu.
- `package-lock.json` dan `src-tauri/Cargo.lock` dibuat.

## Keputusan
- Versi terkunci: Tauri 2.13.1, tauri-build 2.8.1, React 19.3.1, TypeScript 7.1.2, Vite 8.4.5, Tailwind 4.3.5, lucide-react 1.96.0, Rust edition 2021.
- CSP masih `null` seperti template; ditinjau ulang saat command/API ditambahkan.
- `run()` mencatat error tanpa `unwrap`/`panic`.
- Repo GitHub memakai object format SHA-256; repo lokal diinisialisasi dengan format yang sama agar bisa di-push.

## Masalah terbuka
- Tidak ada.

## Belum diuji
- macOS: Info.plist, entitlement audio-input, dan build di Mac belum dijalankan.
- Linux: build/CI dengan WebKitGTK 4.1 dan `libasound2-dev` belum dijalankan.
- CI GitHub Actions masih dalam antrean; workflow sudah memakai `actions/checkout@v7` agar mendukung repo SHA-256.

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`: lulus.
- `cargo clippy --all-targets -- -D warnings`: lulus.
- `cargo test`: lulus (0 tes).
- `npm run tauri dev`: jendela "OpenMic Studio" terbuka.
- `npm run tauri build -- --no-bundle`: lulus, menghasilkan `openmic-studio.exe`.
