# Sesi 08-rnnoise

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- nnnoiseless: proses 48 kHz, frame 480 sampel, f32 berskala rentang i16. Resample jika perangkat bukan 48 kHz.
- Posisi setelah HPF; on/off dan mix 0–100% (sinyal dry diberi delay yang sama).
- Tanpa alokasi di callback; frame ditampung buffer tetap.
## Selesai jika
Ukuran buffer callback apa pun tetap benar (dites); latensi tambahan didokumentasikan.
