//! Konfigurasi aplikasi dan preset EQ+DSP.
//!
//! Berkas JSON disimpan di direktori konfigurasi OS (`directories`) dengan
//! field `version`. Penulisan bersifat atomik: tulis berkas sementara di
//! direktori yang sama lalu `rename`. Berkas yang rusak tidak menimpa berkas
//! asli; aplikasi memakai default dan mengembalikan peringatan ke UI.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use directories::{ProjectDirs, UserDirs};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::dsp::dynamics::EffectsParams;
use crate::dsp::eq::EqParams;

/// Versi skema konfigurasi aplikasi.
pub const CONFIG_VERSION: u32 = 1;
/// Versi skema preset.
pub const PRESETS_VERSION: u32 = 1;

/// Default pintasan mute global (sama dengan `hotkey::DEFAULT_MUTE_HOTKEY`).
const DEFAULT_MUTE_HOTKEY: &str = "Ctrl+Shift+M";

const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_BUFFER_SIZE: u32 = 0; // 0 = ukuran buffer default perangkat
const DEFAULT_RECORDING_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_RECORDING_BIT_DEPTH: u16 = 24;
const DEFAULT_RECORDING_MAX_SECONDS: u32 = 3_600;

/// Serialisasi load/save agar perubahan dari UI dan hotkey tidak saling timpa.
static CONFIG_LOCK: Mutex<()> = Mutex::new(());

fn config_dir() -> Option<PathBuf> {
    ProjectDirs::from("com", "Gibrandevlab", "OpenMicStudio")
        .map(|dirs| dirs.config_dir().to_path_buf())
}

fn settings_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("settings.json"))
}

fn presets_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("presets.json"))
}

/// Folder rekaman default: folder audio pengguna + "OpenMic Studio".
pub fn default_recording_dir() -> PathBuf {
    let base = UserDirs::new()
        .and_then(|dirs| dirs.audio_dir().map(Path::to_path_buf))
        .or_else(|| UserDirs::new().map(|dirs| dirs.home_dir().to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("OpenMic Studio")
}

fn default_mute_hotkey() -> String {
    DEFAULT_MUTE_HOTKEY.to_string()
}

fn default_config_version() -> u32 {
    CONFIG_VERSION
}

fn default_presets_version() -> u32 {
    PRESETS_VERSION
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE
}

fn default_recording_sample_rate() -> u32 {
    DEFAULT_RECORDING_SAMPLE_RATE
}

fn default_recording_bit_depth() -> u16 {
    DEFAULT_RECORDING_BIT_DEPTH
}

fn default_recording_max_seconds() -> u32 {
    DEFAULT_RECORDING_MAX_SECONDS
}

/// Sumber audio rekaman.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordingSource {
    /// Setelah rantai pemrosesan lengkap (gain, HPF, RNNoise, gate, EQ, dinamis).
    #[default]
    Processed,
    /// Sebelum gain ("raw").
    Raw,
}

impl RecordingSource {
    pub fn is_processed(self) -> bool {
        matches!(self, Self::Processed)
    }
}

/// Konfigurasi aplikasi yang tersimpan di `settings.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_config_version")]
    pub version: u32,
    #[serde(default = "default_mute_hotkey")]
    pub mute_hotkey: String,
    /// Sample rate input yang diinginkan (fallback ke default perangkat bila
    /// tidak didukung).
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    /// Ukuran buffer input; 0 berarti default perangkat.
    #[serde(default)]
    pub buffer_size: u32,
    /// Folder penyimpanan rekaman (absolut). Kosong berarti folder default OS.
    #[serde(default)]
    pub recording_dir: String,
    #[serde(default = "default_recording_sample_rate")]
    pub recording_sample_rate: u32,
    #[serde(default = "default_recording_bit_depth")]
    pub recording_bit_depth: u16,
    #[serde(default)]
    pub recording_source: RecordingSource,
    #[serde(default = "default_recording_max_seconds")]
    pub recording_max_seconds: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            mute_hotkey: default_mute_hotkey(),
            sample_rate: DEFAULT_SAMPLE_RATE,
            buffer_size: DEFAULT_BUFFER_SIZE,
            recording_dir: default_recording_dir().to_string_lossy().to_string(),
            recording_sample_rate: DEFAULT_RECORDING_SAMPLE_RATE,
            recording_bit_depth: DEFAULT_RECORDING_BIT_DEPTH,
            recording_source: RecordingSource::Processed,
            recording_max_seconds: DEFAULT_RECORDING_MAX_SECONDS,
        }
    }
}

impl AppConfig {
    /// Menormalkan nilai agar selalu valid saat disimpan/dipakai.
    pub fn normalized(mut self) -> Self {
        self.version = CONFIG_VERSION;
        let hotkey = self.mute_hotkey.trim();
        self.mute_hotkey = if hotkey.is_empty() {
            default_mute_hotkey()
        } else {
            hotkey.to_string()
        };
        if self.sample_rate == 0 {
            self.sample_rate = DEFAULT_SAMPLE_RATE;
        }
        self.sample_rate = self.sample_rate.clamp(8_000, 192_000);
        if self.buffer_size != 0 {
            self.buffer_size = self.buffer_size.clamp(16, 8_192);
        }
        let dir = self.recording_dir.trim();
        self.recording_dir = if dir.is_empty() {
            default_recording_dir().to_string_lossy().to_string()
        } else {
            dir.to_string()
        };
        self.recording_sample_rate = if matches!(self.recording_sample_rate, 44_100 | 48_000) {
            self.recording_sample_rate
        } else {
            DEFAULT_RECORDING_SAMPLE_RATE
        };
        self.recording_bit_depth = if matches!(self.recording_bit_depth, 16 | 24) {
            self.recording_bit_depth
        } else {
            DEFAULT_RECORDING_BIT_DEPTH
        };
        if self.recording_max_seconds == 0 {
            self.recording_max_seconds = DEFAULT_RECORDING_MAX_SECONDS;
        }
        self.recording_max_seconds = self.recording_max_seconds.clamp(1, 6 * 3_600);
        self
    }

    /// Folder rekaman efektif (membuat folder default bila kosong).
    pub fn effective_recording_dir(&self) -> PathBuf {
        let dir = self.recording_dir.trim();
        if dir.is_empty() {
            default_recording_dir()
        } else {
            PathBuf::from(dir)
        }
    }
}

/// Preset gabungan EQ dan DSP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub eq: EqParams,
    #[serde(default)]
    pub effects: EffectsParams,
}

/// Isi berkas `presets.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetsFile {
    #[serde(default = "default_presets_version")]
    pub version: u32,
    #[serde(default)]
    pub presets: Vec<Preset>,
}

impl Default for PresetsFile {
    fn default() -> Self {
        Self {
            version: PRESETS_VERSION,
            presets: vec![Preset {
                id: "default".to_string(),
                name: "Default".to_string(),
                eq: EqParams::default(),
                effects: EffectsParams::default(),
            }],
        }
    }
}

/// Input command simpan preset (id kosong/NULL membuat preset baru).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub eq: EqParams,
    pub effects: EffectsParams,
}

/// Respons command yang menyertakan peringatan bila berkas rusak.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub settings: AppConfig,
    pub warning: Option<String>,
}

/// Respons daftar preset.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetsPayload {
    pub presets: Vec<Preset>,
    pub warning: Option<String>,
}

fn temp_path(path: &Path) -> PathBuf {
    path.with_file_name(format!(
        "{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("settings.json")
    ))
}

/// Menulis JSON secara atomik: berkas sementara lalu rename.
fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Gagal membuat direktori konfigurasi: {error}"))?;
    }
    let data = serde_json::to_string_pretty(value)
        .map_err(|error| format!("Gagal menyusun JSON: {error}"))?;
    let temp = temp_path(path);
    fs::write(&temp, data).map_err(|error| format!("Gagal menulis berkas sementara: {error}"))?;
    // Pastikan data sementara sampai ke disk sebelum rename.
    if let Ok(file) = fs::File::open(&temp) {
        let _ = file.sync_all();
    }
    fs::rename(&temp, path).map_err(|error| {
        let _ = fs::remove_file(&temp);
        format!("Gagal mengganti berkas konfigurasi: {error}")
    })
}

/// Membaca JSON; bila tidak ada mengembalikan default tanpa peringatan.
fn read_json_or_default<T: DeserializeOwned + Default>(
    path: &Path,
    label: &str,
) -> (T, Option<String>) {
    match fs::read_to_string(path) {
        Ok(data) => match serde_json::from_str::<T>(&data) {
            Ok(value) => (value, None),
            Err(error) => (
                T::default(),
                Some(format!(
                    "Berkas {label} rusak ({error}); memakai nilai default."
                )),
            ),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (T::default(), None),
        Err(error) => (
            T::default(),
            Some(format!(
                "Berkas {label} tidak dapat dibaca ({error}); memakai nilai default."
            )),
        ),
    }
}

fn load_app_config_unlocked() -> (AppConfig, Option<String>) {
    let Some(path) = settings_path() else {
        return (
            AppConfig::default(),
            Some("Direktori konfigurasi aplikasi tidak tersedia; memakai default.".to_string()),
        );
    };
    let (config, mut warning) = read_json_or_default::<AppConfig>(&path, "konfigurasi");
    if warning.is_some() {
        return (AppConfig::default(), warning);
    }
    if config.version > CONFIG_VERSION {
        warning = Some(format!(
            "Versi konfigurasi {} lebih baru dari yang didukung ({}); memakai default.",
            config.version, CONFIG_VERSION
        ));
        return (AppConfig::default(), warning);
    }
    (config.normalized(), warning)
}

/// Memuat konfigurasi aplikasi beserta peringatan bila berkas rusak.
pub fn load_app_config() -> (AppConfig, Option<String>) {
    let _guard = CONFIG_LOCK.lock();
    load_app_config_unlocked()
}

fn save_app_config_unlocked(config: &AppConfig) -> Result<AppConfig, String> {
    let path = settings_path()
        .ok_or_else(|| "Direktori konfigurasi aplikasi tidak tersedia.".to_string())?;
    let normalized = config.clone().normalized();
    write_json_atomic(&path, &normalized)?;
    Ok(normalized)
}

/// Menyimpan konfigurasi aplikasi (atomik + normalisasi).
pub fn save_app_config(config: &AppConfig) -> Result<AppConfig, String> {
    let _guard = CONFIG_LOCK.lock();
    save_app_config_unlocked(config)
}

/// Memuat, mengubah, lalu menyimpan konfigurasi dalam satu operasi berurutan.
pub fn update_app_config<F: FnOnce(&mut AppConfig)>(update: F) -> Result<AppConfig, String> {
    let _guard = CONFIG_LOCK.lock();
    let (mut config, _) = load_app_config_unlocked();
    update(&mut config);
    save_app_config_unlocked(&config)
}

fn load_presets_unlocked() -> (PresetsFile, Option<String>) {
    let Some(path) = presets_path() else {
        return (
            PresetsFile::default(),
            Some("Direktori konfigurasi aplikasi tidak tersedia; memakai default.".to_string()),
        );
    };
    let (file, warning) = read_json_or_default::<PresetsFile>(&path, "preset");
    if warning.is_some() {
        return (PresetsFile::default(), warning);
    }
    if file.version > PRESETS_VERSION {
        return (
            PresetsFile::default(),
            Some(format!(
                "Versi preset {} lebih baru dari yang didukung ({}); memakai default.",
                file.version, PRESETS_VERSION
            )),
        );
    }
    (file, None)
}

fn save_presets_unlocked(file: &PresetsFile) -> Result<(), String> {
    let path = presets_path()
        .ok_or_else(|| "Direktori konfigurasi aplikasi tidak tersedia.".to_string())?;
    let mut next = file.clone();
    next.version = PRESETS_VERSION;
    write_json_atomic(&path, &next)
}

/// Menghasilkan ID unik dari nama preset.
fn make_preset_id(name: &str, existing: &[Preset]) -> String {
    let mut slug: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|character| {
            if character.is_alphanumeric() {
                character
            } else {
                '-'
            }
        })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    let base = if slug.is_empty() {
        "preset".to_string()
    } else {
        slug.to_string()
    };
    if !existing.iter().any(|preset| preset.id == base) {
        return base;
    }
    let mut counter = 2usize;
    loop {
        let candidate = format!("{base}-{counter}");
        if !existing.iter().any(|preset| preset.id == candidate) {
            return candidate;
        }
        counter += 1;
    }
}

/// Command Tauri: baca konfigurasi aplikasi.
#[tauri::command]
pub fn get_settings() -> Result<SettingsPayload, String> {
    let (settings, warning) = load_app_config();
    Ok(SettingsPayload { settings, warning })
}

/// Command Tauri: simpan konfigurasi aplikasi.
#[tauri::command]
pub fn save_settings(settings: AppConfig) -> Result<SettingsPayload, String> {
    let saved = save_app_config(&settings)?;
    Ok(SettingsPayload {
        settings: saved,
        warning: None,
    })
}

/// Command Tauri: baca daftar preset.
#[tauri::command]
pub fn get_presets() -> Result<PresetsPayload, String> {
    let _guard = CONFIG_LOCK.lock();
    let (file, warning) = load_presets_unlocked();
    Ok(PresetsPayload {
        presets: file.presets,
        warning,
    })
}

/// Command Tauri: simpan (tambah/ubah) preset EQ+DSP.
#[tauri::command]
pub fn save_preset(input: PresetInput) -> Result<PresetsPayload, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("Nama preset tidak boleh kosong.".to_string());
    }
    if name.chars().count() > 80 {
        return Err("Nama preset terlalu panjang (maksimal 80 karakter).".to_string());
    }
    let _guard = CONFIG_LOCK.lock();
    let (mut file, _) = load_presets_unlocked();
    match input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        Some(id) => {
            if let Some(existing) = file.presets.iter_mut().find(|preset| preset.id == id) {
                existing.name = name;
                existing.eq = input.eq;
                existing.effects = input.effects;
            } else {
                file.presets.push(Preset {
                    id: id.to_string(),
                    name,
                    eq: input.eq,
                    effects: input.effects,
                });
            }
        }
        None => {
            let id = make_preset_id(&name, &file.presets);
            file.presets.push(Preset {
                id: id.clone(),
                name,
                eq: input.eq,
                effects: input.effects,
            });
        }
    }
    save_presets_unlocked(&file)?;
    Ok(PresetsPayload {
        presets: file.presets,
        warning: None,
    })
}

/// Command Tauri: hapus preset berdasarkan ID.
#[tauri::command]
pub fn delete_preset(id: String) -> Result<PresetsPayload, String> {
    let _guard = CONFIG_LOCK.lock();
    let (mut file, _) = load_presets_unlocked();
    let before = file.presets.len();
    file.presets.retain(|preset| preset.id != id);
    if file.presets.len() == before {
        return Err("Preset tidak ditemukan.".to_string());
    }
    save_presets_unlocked(&file)?;
    Ok(PresetsPayload {
        presets: file.presets,
        warning: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "openmic-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("buat direktori test");
        dir
    }

    #[test]
    fn app_config_normalizes_values() {
        let config = AppConfig {
            version: 0,
            mute_hotkey: "  ".to_string(),
            sample_rate: 1,
            buffer_size: 2,
            recording_dir: "  ".to_string(),
            recording_sample_rate: 22_050,
            recording_bit_depth: 8,
            recording_source: RecordingSource::Raw,
            recording_max_seconds: 0,
        }
        .normalized();
        assert_eq!(config.version, CONFIG_VERSION);
        assert_eq!(config.mute_hotkey, DEFAULT_MUTE_HOTKEY);
        assert_eq!(config.sample_rate, 8_000);
        assert_eq!(config.buffer_size, 16);
        assert!(!config.recording_dir.trim().is_empty());
        assert_eq!(config.recording_sample_rate, 48_000);
        assert_eq!(config.recording_bit_depth, 24);
        assert_eq!(config.recording_max_seconds, 3_600);
    }

    #[test]
    fn settings_roundtrip_is_atomic_and_has_version() {
        let dir = unique_temp_dir("settings");
        let path = dir.join("settings.json");
        let config = AppConfig {
            version: CONFIG_VERSION,
            mute_hotkey: "Ctrl+Alt+M".to_string(),
            sample_rate: 44_100,
            buffer_size: 512,
            recording_dir: dir.join("rec").to_string_lossy().to_string(),
            recording_sample_rate: 44_100,
            recording_bit_depth: 16,
            recording_source: RecordingSource::Raw,
            recording_max_seconds: 120,
        };
        write_json_atomic(&path, &config).expect("simpan");
        let (loaded, warning) = read_json_or_default::<AppConfig>(&path, "konfigurasi");
        assert!(warning.is_none());
        assert_eq!(loaded, config);
        assert!(!temp_path(&path).exists(), "berkas sementara harus hilang");
        let value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("baca")).expect("json");
        assert_eq!(value["version"], CONFIG_VERSION);
        assert_eq!(value["muteHotkey"], "Ctrl+Alt+M");
        assert_eq!(value["recordingSource"], "raw");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_settings_fall_back_to_default_with_warning() {
        let dir = unique_temp_dir("corrupt");
        let path = dir.join("settings.json");
        fs::write(&path, "{ bukan json").expect("tulis rusak");
        let (loaded, warning) = read_json_or_default::<AppConfig>(&path, "konfigurasi");
        assert!(warning.is_some());
        assert_eq!(loaded, AppConfig::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn presets_roundtrip_and_corrupt_handling() {
        let dir = unique_temp_dir("presets");
        let path = dir.join("presets.json");
        let mut file = PresetsFile::default();
        file.presets.push(Preset {
            id: "vokal".to_string(),
            name: "Vokal".to_string(),
            eq: EqParams::default(),
            effects: EffectsParams::default(),
        });
        write_json_atomic(&path, &file).expect("simpan preset");
        let (loaded, warning) = read_json_or_default::<PresetsFile>(&path, "preset");
        assert!(warning.is_none());
        assert_eq!(loaded, file);

        fs::write(&path, "[1,2,3]").expect("tulis rusak");
        let (loaded, warning) = read_json_or_default::<PresetsFile>(&path, "preset");
        assert!(warning.is_some());
        assert_eq!(loaded, PresetsFile::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn preset_id_is_unique_and_slugified() {
        let existing = vec![Preset {
            id: "vokal".to_string(),
            name: "Vokal".to_string(),
            eq: EqParams::default(),
            effects: EffectsParams::default(),
        }];
        assert_eq!(make_preset_id("Vokal", &existing), "vokal-2");
        assert_eq!(
            make_preset_id("  Podcast  Malam ", &existing),
            "podcast-malam"
        );
        assert_eq!(make_preset_id("!!!", &existing), "preset");
    }
}
