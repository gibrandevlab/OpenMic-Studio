# Sesi 12-integrasi-rilis

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- Hotkey mute global (tauri-plugin-global-shortcut), default Ctrl+Shift+M, bisa diubah, tangani bentrok. Catat batasan Wayland.
- System tray: mute, tampilkan, keluar; status mute sinkron dengan UI.
- Bundle installer tiap OS lewat CI; checksum SHA-256 untuk tiap artefak rilis.
- Tabel uji manual per OS di docs/, tandai yang belum diuji.
## Selesai jika
CI menghasilkan artefak tiga OS.
