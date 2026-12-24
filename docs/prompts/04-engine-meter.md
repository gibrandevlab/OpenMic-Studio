# Sesi 04-engine-meter

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- audio/engine.rs: start/stop input stream di thread khusus (Stream tidak selalu Send); dukung f32, i16, u16; downmix ke mono.
- audio/meter.rs: peak dan RMS dalam dBFS (lantai -60), peak hold 1,5 detik, indikator clipping.
- Emit "meter" ±30 FPS; VU meter dan status bar memakai data asli.
## Selesai jika
Meter merespons suara; unit test konversi format dan dB lulus.
