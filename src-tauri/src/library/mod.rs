//! Library rekaman: daftar, rename, hapus, dan validasi berkas di folder rekaman.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use hound::WavReader;
use serde::{Deserialize, Serialize};

use crate::config;

/// Informasi satu rekaman untuk Library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingInfo {
    pub file_name: String,
    pub name: String,
    pub file_path: String,
    pub format: String,
    pub duration_ms: u64,
    pub size_bytes: u64,
    pub modified_ms: u64,
    pub sample_rate: u32,
    pub channels: u16,
    pub bit_depth: u16,
}

/// Folder rekaman aktif (dibuat bila belum ada).
pub(crate) fn recording_dir() -> Result<PathBuf, String> {
    let config = config::load_app_config().0;
    let dir = config.effective_recording_dir();
    fs::create_dir_all(&dir).map_err(|error| format!("Gagal membuat folder rekaman: {error}"))?;
    Ok(dir)
}

/// Nama berkas harus satu komponen tanpa pemisah path.
fn is_safe_file_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed != name {
        return false;
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return false;
    }
    let path = Path::new(name);
    let mut components = path.components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

fn has_wav_extension(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"))
}

/// Menyelesaikan nama berkas rekaman yang aman di dalam folder rekaman.
pub(crate) fn resolve_recording(dir: &Path, file_name: &str) -> Result<PathBuf, String> {
    if !is_safe_file_name(file_name) {
        return Err("Nama berkas rekaman tidak valid.".to_string());
    }
    if !has_wav_extension(file_name) {
        return Err("Hanya berkas WAV yang didukung untuk operasi ini.".to_string());
    }
    let path = dir.join(file_name);
    if !path.is_file() {
        return Err("Rekaman tidak ditemukan.".to_string());
    }
    Ok(path)
}

/// Mendaftar berkas WAV di folder rekaman, terbaru lebih dulu.
pub fn list_recordings_in(dir: &Path) -> Result<Vec<RecordingInfo>, String> {
    fs::create_dir_all(dir).map_err(|error| format!("Gagal membuat folder rekaman: {error}"))?;
    let entries =
        fs::read_dir(dir).map_err(|error| format!("Gagal membaca folder rekaman: {error}"))?;
    let mut recordings = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !has_wav_extension(file_name) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let Ok(reader) = WavReader::open(&path) else {
            continue;
        };
        let spec = reader.spec();
        if spec.sample_rate == 0 {
            continue;
        }
        let duration_ms = u64::from(reader.duration()) * 1_000 / u64::from(spec.sample_rate.max(1));
        let modified_ms = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        recordings.push(RecordingInfo {
            file_name: file_name.to_string(),
            name: path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(file_name)
                .to_string(),
            file_path: path.to_string_lossy().to_string(),
            format: "wav".to_string(),
            duration_ms,
            size_bytes: metadata.len(),
            modified_ms,
            sample_rate: spec.sample_rate,
            channels: spec.channels,
            bit_depth: spec.bits_per_sample,
        });
    }
    recordings.sort_by(|left, right| {
        right
            .modified_ms
            .cmp(&left.modified_ms)
            .then_with(|| left.file_name.cmp(&right.file_name))
    });
    Ok(recordings)
}

/// Command Tauri: daftar rekaman.
#[tauri::command]
pub fn list_recordings() -> Result<Vec<RecordingInfo>, String> {
    let dir = recording_dir()?;
    list_recordings_in(&dir)
}

/// Command Tauri: ganti nama rekaman (tanpa memindahkan folder).
#[tauri::command]
pub fn rename_recording(file_name: String, new_name: String) -> Result<Vec<RecordingInfo>, String> {
    let dir = recording_dir()?;
    let source = resolve_recording(&dir, &file_name)?;
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("Nama baru tidak boleh kosong.".to_string());
    }
    if trimmed.chars().count() > 100 {
        return Err("Nama baru terlalu panjang (maksimal 100 karakter).".to_string());
    }
    if !is_safe_file_name(trimmed)
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
    {
        return Err("Nama baru tidak boleh berisi pemisah folder.".to_string());
    }
    let extension = Path::new(&file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("wav");
    let stem = if trimmed.to_lowercase().ends_with(".wav") {
        &trimmed[..trimmed.len() - 4]
    } else {
        trimmed
    };
    if stem.trim().is_empty() {
        return Err("Nama baru tidak valid.".to_string());
    }
    let target_name = format!("{stem}.{extension}");
    let target = dir.join(&target_name);
    if target == source {
        return list_recordings_in(&dir);
    }
    if target.exists() {
        return Err("Nama tersebut sudah dipakai rekaman lain.".to_string());
    }
    fs::rename(&source, &target)
        .map_err(|error| format!("Gagal mengganti nama rekaman: {error}"))?;
    list_recordings_in(&dir)
}

/// Command Tauri: hapus rekaman (konfirmasi dilakukan di UI).
#[tauri::command]
pub fn delete_recording(file_name: String) -> Result<Vec<RecordingInfo>, String> {
    let dir = recording_dir()?;
    let path = resolve_recording(&dir, &file_name)?;
    fs::remove_file(&path).map_err(|error| format!("Gagal menghapus rekaman: {error}"))?;
    list_recordings_in(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hound::{WavSpec, WavWriter};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "openmic-library-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("buat dir test");
        dir
    }

    fn write_wav(path: &Path, rate: u32, frames: usize) {
        let spec = WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = WavWriter::create(path, spec).expect("buat wav");
        for index in 0..frames {
            writer
                .write_sample((index % 1000) as i16)
                .expect("tulis sampel");
        }
        writer.finalize().expect("finalisasi wav");
    }

    #[test]
    fn rejects_unsafe_names_and_non_wav() {
        let dir = temp_dir("safe");
        write_wav(&dir.join("rekaman.wav"), 48_000, 480);
        assert!(resolve_recording(&dir, "../keluar.wav").is_err());
        assert!(resolve_recording(&dir, "sub/rekaman.wav").is_err());
        assert!(resolve_recording(&dir, "rekaman.mp3").is_err());
        assert!(resolve_recording(&dir, "tidak-ada.wav").is_err());
        assert!(resolve_recording(&dir, "rekaman.wav").is_ok());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn lists_only_valid_wav_files_with_metadata() {
        let dir = temp_dir("list");
        write_wav(&dir.join("satu.wav"), 48_000, 48_000);
        write_wav(&dir.join("dua.wav"), 44_100, 22_050);
        fs::write(dir.join("catatan.txt"), b"bukan wav").expect("tulis txt");
        fs::write(dir.join("rusak.wav"), b"bukan wav").expect("tulis rusak");

        let recordings = list_recordings_in(&dir).expect("daftar rekaman");
        assert_eq!(recordings.len(), 2);
        let satu = recordings
            .iter()
            .find(|item| item.file_name == "satu.wav")
            .expect("satu ada");
        assert_eq!(satu.name, "satu");
        assert_eq!(satu.duration_ms, 1_000);
        assert_eq!(satu.sample_rate, 48_000);
        assert_eq!(satu.channels, 1);
        assert_eq!(satu.bit_depth, 16);
        assert_eq!(satu.format, "wav");
        assert!(satu.size_bytes > 0);
        let dua = recordings
            .iter()
            .find(|item| item.file_name == "dua.wav")
            .expect("dua ada");
        assert_eq!(dua.duration_ms, 500);
        let _ = fs::remove_dir_all(dir);
    }
}
