# Sesi 05-gain-monitor

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- Gain -24..+24 dB dengan smoothing (tanpa klik), mute instan.
- Monitoring: default MATI, pilih output, volume 0–100%, peringatan feedback jika tanpa headphone.
- ringbuf input→output; tangani beda sample rate/channel (resample) dan clock drift; underrun diisi senyap.
## Selesai jika
Monitoring 10 menit tanpa latensi yang terus membesar; catat latensi terukur.
