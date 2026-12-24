# Sesi 06-dsp-dinamika

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- Trait prosesor (process, set_params, reset), bypass per tahap.
- HPF 40–300 Hz (default 80); gate threshold -80..0 dB, attack 0,1–100 ms, release 10–1000 ms; compressor threshold -60..0, ratio 1–20, attack, release, makeup 0–24 dB; limiter ceiling -12..0 dB (default -1).
- Halaman Effects terhubung ke command.
## Selesai jika
Unit test dengan sinyal sintetis: HPF meredam 30 Hz, gate menutup, output tidak melewati ceiling.
