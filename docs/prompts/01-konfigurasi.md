# Sesi 01-konfigurasi

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- Scaffold Tauri v2 + React + TS + Vite + Tailwind di root repo tanpa menimpa AGENTS.md dan docs/.
- productName "OpenMic Studio", identifier "com.gibrandevlab.openmicstudio", jendela 1100x720, minimum 900x600.
- tsconfig strict; rustfmt; clippy; .gitignore (node_modules, dist, src-tauri/target).
- Dependensi Rust: tauri, serde, serde_json. Crate audio ditambahkan di sesi yang memakainya.
- Buat folder/modul kosong sesuai struktur; capabilities Tauri seminimal mungkin.
- macOS: NSMicrophoneUsageDescription di Info.plist dan entitlement audio-input.
- README: prasyarat tiap OS (Linux: paket WebKitGTK 4.1 dan libasound2-dev, sesuai dokumen Tauri).
- CI GitHub Actions: build dan cek di windows, macos, ubuntu.
## Selesai jika
npm run tauri dev membuka jendela; semua verifikasi lulus.
