# OpenMic Studio

Aplikasi desktop mikrofon untuk Windows, macOS, dan Linux. Dibangun dengan
Tauri v2, React, TypeScript, Vite, Tailwind CSS, dan Rust.

## Prasyarat

### Semua sistem

- Node.js 20.19+ atau 22.12+ (disarankan versi LTS terbaru) dan npm
- Rust 1.92+ dengan komponen `rustfmt` dan `clippy`
- WebView2 (Windows), WebKitGTK 4.1 (Linux), atau WebKit bawaan macOS

### Windows

- Visual Studio Build Tools dengan workload **Desktop development with C++**
- WebView2 Runtime (sudah tersedia di Windows 11 dan sebagian besar Windows 10)

### macOS

- Xcode Command Line Tools:

  ```sh
  xcode-select --install
  ```

### Linux (Debian/Ubuntu)

Paket sistem sesuai dokumentasi Tauri, ditambah dependensi ALSA untuk audio:

```sh
sudo apt update
sudo apt install libwebkit2gtk-4.1-dev \
  libasound2-dev \
  build-essential \
  curl \
  wget \
  file \
  libxdo-dev \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev
```

Untuk distribusi lain, gunakan padanan paket `webkit2gtk-4.1` dan `alsa-lib`
sesuai dokumentasi prasyarat Tauri.

## Menjalankan

```sh
npm install
npm run tauri dev
```

Build aplikasi:

```sh
npm run tauri build
```

## Verifikasi

```sh
npm run build
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Struktur

- `src/` — frontend React/TypeScript (`components`, `pages`, `hooks`, `lib/tauri.ts`, `types`)
- `src-tauri/src/` — backend Rust (`audio`, `dsp`, `recorder`, `config`)
- `src-tauri/capabilities/` — izin Tauri
- `src-tauri/Info.plist`, `src-tauri/Entitlements.plist` — izin mikrofon macOS

## CI

GitHub Actions menjalankan build frontend, pemeriksaan format dan lint Rust,
tes Rust, serta build aplikasi tanpa bundel di Windows, macOS, dan Ubuntu.

## Alur pengembangan sesi

Di tiap sesi chat/agent baru, kirim
"Baca AGENTS.md, docs/PROGRESS.md, lalu kerjakan docs/prompts/NN-....md".
Jalankan berurutan 01–12, satu sesi satu file.
