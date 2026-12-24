# Sesi 03-perangkat

Baca AGENTS.md dan docs/PROGRESS.md dulu. Kerjakan hanya lingkup di bawah.

## Tugas
- cpal: command list_devices() -> {id,name,isDefault,sampleRates,channels} untuk input dan output.
- Deteksi hot-plug dengan polling 2 detik di thread non-audio; emit "devices-changed" hanya jika berubah.
- Perangkat terpilih dicabut: hentikan stream, tampilkan status "disconnected", sambung lagi jika muncul. Izin ditolak: pesan jelas.
- ID tidak boleh berdasar indeks; catat keterbatasan jika dua mic bernama sama.
## Selesai jika
Dropdown berisi perangkat asli; cabut/pasang tidak membuat crash.
