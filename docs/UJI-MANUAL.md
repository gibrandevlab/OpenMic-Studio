# Tabel Uji Manual per OS

Diperbarui pada sesi 08–11. Tanda `Lulus` hanya diisi bila sudah dijalankan langsung
di OS tersebut; selain itu `Belum diuji`. Tes otomatis (build, fmt, clippy, unit
test Rust) dijalankan di CI untuk ketiga OS dan secara lokal di Windows.

## Status

| Fitur / skenario | Windows | macOS | Linux |
|---|---|---|---|
| `npm run build` + `cargo fmt --check` + `cargo clippy -- -D warnings` + `cargo test` (lokal) | Lulus (lokal) | Belum diuji | Belum diuji |
| `npm run tauri build` lokal (bundle MSI/NSIS) + checksum SHA-256 | Lulus (checksum cocok) | Belum diuji | Belum diuji |
| CI: build + tes + bundle installer menghasilkan artefak | Belum diuji | Belum diuji | Belum diuji |
| Checksum SHA-256 cocok dengan artefak rilis | Belum diuji | Belum diuji | Belum diuji |
| Instalasi installer + aplikasi terbuka | Belum diuji | Belum diuji | Belum diuji |
| Enumerasi mikrofon dan hot-plug | Lulus (sesi 03–04) | Belum diuji | Belum diuji |
| Stream input + meter real-time | Lulus (sesi 04) | Belum diuji | Belum diuji |
| Monitoring output + volume + mute (10 menit) | Lulus (sesi 05) | Belum diuji | Belum diuji |
| HPF, gate, compressor, limiter aktif ke suara nyata | Belum diuji | Belum diuji | Belum diuji |
| RNNoise: toggle + mix 0–100% (default OFF), tanpa klik/artefak saat diubah | Belum diuji | Belum diuji | Belum diuji |
| EQ 8 band: preset Simple (Original, Vocal, Podcast, Warm, Deep, Bright, Gaming) | Belum diuji | Belum diuji | Belum diuji |
| EQ mode Pro: slider frekuensi/gain/Q, drag kurva SVG, tanpa klik saat perubahan | Belum diuji | Belum diuji | Belum diuji |
| Pintasan mute global default Ctrl+Shift+M (saat jendela tidak fokus) | Belum diuji | Belum diuji | Belum diuji |
| Ubah pintasan mute + penanganan bentrok (pesan error, pintasan lama tetap aktif) | Belum diuji | Belum diuji | Belum diuji |
| Tray: mute (centang sinkron dengan UI), Tampilkan, Keluar | Belum diuji | Belum diuji | Belum diuji |
| Tray setelah jendela ditutup/di-minimize lalu dipulihkan lewat Tampilkan | Belum diuji | Belum diuji | Belum diuji |
| Recorder: mulai/jeda/lanjut/stop, timer, berkas WAV final dan bisa diputar | Belum diuji | Belum diuji | Belum diuji |
| Recorder: WAV 44,1/48 kHz 16/24-bit, sumber Processed vs Raw, mute membungkam rekaman | Belum diuji | Belum diuji | Belum diuji |
| Recorder: batas durasi, nama unik (tidak menimpa), pilih folder, droppedSamples | Belum diuji | Belum diuji | Belum diuji |
| Library: daftar rekaman, playback, rename, hapus | Belum diuji | Belum diuji | Belum diuji |
| Export WAV: resample + normalisasi LUFS + limiter −1,5 dBFS + warning | Belum diuji | Belum diuji | Belum diuji |
| Export MP3/FLAC dengan FFmpeg terpasang (dan pesan jelas bila tidak ada) | Belum diuji | Belum diuji | Belum diuji |
| Settings: sample rate/buffer tersimpan dan berlaku saat stream dibuka ulang | Belum diuji | Belum diuji | Belum diuji |
| Preset EQ+DSP: simpan/muat/ganti nama/hapus; settings/preset rusak jatuh ke default + warning | Belum diuji | Belum diuji | Belum diuji |

## Catatan Wayland (Linux)

- Pintasan global memakai `tauri-plugin-global-shortcut` (global-hotkey/X11).
- Di sesi Wayland, pendaftaran pintasan global dapat ditolak atau tidak
  menerima tombol saat jendela tidak fokus, tergantung compositor dan protokol
  yang didukung. Aplikasi tetap berjalan dan pintasan fallback lokal bekerja
  saat jendela fokus.
- Tray di Linux memerlukan `libayatana-appindicator3` (sudah dipasang di CI).

## Langkah singkat uji rilis

1. Unduh artefak dari halaman CI/rilis untuk OS masing-masing.
2. Verifikasi checksum: `sha256sum -c SHA256SUMS-<os>.txt` (Linux/macOS) atau
   `Get-FileHash -Algorithm SHA256 <file>` (Windows) lalu bandingkan.
3. Pasang, jalankan, uji mikrofon, monitor, EQ, pintasan global (pindah fokus ke
   aplikasi lain lalu tekan Ctrl+Shift+M), ubah pintasan, dan menu tray.
4. Tandai kolom OS yang bersangkutan di tabel atas bila lulus.
