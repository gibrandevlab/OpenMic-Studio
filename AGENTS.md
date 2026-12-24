# OpenMic Studio — konteks tetap (baca di awal setiap sesi)

Aplikasi desktop mikrofon (terinspirasi Maono Link) untuk Windows, macOS, Linux. Bekerja dengan mic apa pun yang terdeteksi.

## Stack
Tauri v2, React + TypeScript (strict) + Tailwind + lucide-react, Rust 2021, cpal, ringbuf, biquad/RBJ, nnnoiseless, hound, serde/serde_json, directories.
Pakai versi stabil terbaru saat sesi 01, cek dokumentasi resmi (jangan menebak API), commit Cargo.lock dan package-lock.json. Setelah itu jangan upgrade tanpa diminta.

## Struktur
- src/{components,pages,hooks,lib/tauri.ts,types}
- src-tauri/src/{lib.rs,main.rs,audio,dsp,recorder,config}

## Aturan keras
1. Callback cpal: dilarang alokasi heap, blocking lock, file I/O, println/log, dan emit event. Siapkan buffer sebelum stream mulai.
2. Parameter lewat atomic (f32 sebagai bit di AtomicU32) atau ring buffer lock-free.
3. Meter dikirim ke UI 30–60 FPS dari thread non-audio.
4. Kode khusus OS dijaga #[cfg(target_os = "...")].
5. Tipe TypeScript dan struct serde harus cocok (serde rename_all = "camelCase").
6. Command Tauri mengembalikan Result; tidak ada unwrap/panic pada jalur runtime.

## Tema
Latar #0f1115, kartu #171a21, border halus, satu warna aksen (#4f8cff).

## Rantai audio
input → downmix mono → gain → HPF → RNNoise → gate → EQ → compressor → limiter → meter / monitor / recorder
"Raw" = sebelum gain. Mute membungkam monitor dan rekaman.

## Cara kerja tiap sesi
1. Baca file ini, docs/PROGRESS.md, lalu satu file prompt. Kerjakan hanya lingkup prompt itu.
2. Verifikasi: npm run build; cargo fmt --check; cargo clippy -- -D warnings; cargo test.
3. Perbarui docs/PROGRESS.md: selesai apa, keputusan, masalah terbuka, yang belum diuji (terutama OS/hardware).
4. Commit (Conventional Commits) dan push. Jangan klaim lulus untuk hal yang tidak dijalankan.

## Batas konteks
- Buka HANYA satu file di docs/prompts/ yang disebut pengguna.
- Jangan membaca, mencari (grep), atau merangkum file prompt lain, termasuk "untuk memahami rencana".
- Info dari sesi sebelumnya ambil dari docs/PROGRESS.md (maksimal 50 baris, ringkas yang lama).