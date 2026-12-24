# Progres

| Sesi | Status |
|---|---|
| 01-konfigurasi | selesai (implementasi + verifikasi lokal) |
| 02-ui-shell | selesai (implementasi + verifikasi lokal) |
| 03–12 | belum |

## 01-konfigurasi
- Scaffold Tauri v2 + React + TypeScript strict + Vite + Tailwind v4 + lucide-react; struktur folder frontend/Rust sesuai AGENTS.
- Jendela utama 1100x720 (minimum 900x600), identifier `com.gibrandevlab.openmicstudio`, capability `default` hanya `core:default`.
- macOS Info.plist + Entitlements audio-input; CI GitHub Actions (build, fmt, clippy, test, `tauri build --no-bundle`).
- Versi terkunci: Tauri 2.13.1, React 19.3.1, TypeScript 7.1.2, Vite 8.4.5, Tailwind 4.3.5, lucide-react 1.96.0.
- CSP masih `null`; ditinjau saat command/API ditambahkan. Repo memakai object format SHA-256.

## 02-ui-shell
- Shell: top bar (logo, dropdown mic, refresh, badge status, tombol settings), sidebar 6 tab, area kartu, status bar (dB, sample rate/channel, hotkey mute).
- Komponen reusable: Card, Toggle (role switch), Slider (range + input angka), Select; label aksesibel dan fokus terlihat.
- Data mock terpusat di `src/data/mock.ts`; navigasi tab memakai state lokal tanpa router. Panel memakai `hidden` agar state tetap saat berpindah tab.
- Keyboard: panah atas/bawah/Home/End di sidebar, tombol native Enter/Space, hotkey Ctrl+Shift+M untuk mute (status bar dan Control sinkron).
- Level, daftar mic, rekaman, dan pengaturan masih mock; belum ada command Tauri baru.

## Keputusan
- Tidak ada perubahan Rust/command Tauri pada sesi ini.
- Pilihan mic di top bar mengubah sample rate/channel di status bar dan kartu mikrofon.

## Masalah terbuka
- Tidak ada.

## Belum diuji
- macOS/Linux: build dan perilaku UI belum dijalankan di sana.
- `tauri dev`/bundle ulang di Windows belum dijalankan sesi ini (verifikasi UI via Vite preview + Edge headless).
- Hotkey mute hanya aktif saat jendela fokus (listener `window`, belum global).

## Verifikasi lokal (Windows)
- `npm run build`: lulus.
- `cargo fmt --check`: lulus.
- `cargo clippy --all-targets -- -D warnings`: lulus.
- `cargo test`: lulus (0 tes).
- Edge headless 900x600: keenam tab terbuka, `scrollWidth` dokumen = 900, `mainScrollWidth` = `mainClientWidth`, tidak ada elemen melewati viewport; 1100x720 juga tanpa overflow.
- Keyboard (Enter, Space, panah sidebar) dan Ctrl+Shift+M dicek via CDP.
