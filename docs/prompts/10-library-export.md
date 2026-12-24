# Sesi 10-library-export

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- Library: daftar rekaman (durasi, ukuran, tanggal), putar, rename, hapus dengan konfirmasi.
- Export WAV dengan pilihan sample rate; normalisasi -18/-16/-14 LUFS (crate ebur128) dengan batas true peak -1 dBTP.
- MP3/FLAC hanya jika FFmpeg terdeteksi; panggil dengan argumen terpisah, bukan string shell.
- Preset platform: Podcast -16, YouTube -14, Broadcast-lembut -18.
## Selesai jika
Hasil ukur ulang LUFS dalam ±1 LU, atau alasan batas peak ditampilkan.
