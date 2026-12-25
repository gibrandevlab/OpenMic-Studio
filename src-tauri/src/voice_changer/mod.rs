//! Modul Voice Changer berbasis sidecar Python RVC v2 (Opsi A).
//!
//! Model berasal dari repo Hugging Face `aa444rt/RVC_V2_models_5_japanese_womens`.
//! File `.pth` diunduh on-demand ke folder data aplikasi agar installer tetap ringan.
//! Tidak ada proses/alokasi yang menyentuh callback audio `cpal`.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use tauri::State;

pub const HF_REPO: &str = "aa444rt/RVC_V2_models_5_japanese_womens";
const HF_BASE_URL: &str =
    "https://huggingface.co/aa444rt/RVC_V2_models_5_japanese_womens/resolve/main";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceModelInfo {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub description: String,
    pub size_mb: f32,
    pub download_url: String,
    pub downloaded: bool,
    pub local_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceChangerState {
    pub enabled: bool,
    pub selected_model_id: Option<String>,
    pub pitch_semitones: i32,
    pub index_rate: f32,
    pub sidecar_ready: bool,
    pub status: String,
    pub models_dir: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PythonEnvStatus {
    pub available: bool,
    pub executable: Option<String>,
    pub version: Option<String>,
    pub message: String,
}

struct CatalogEntry {
    id: &'static str,
    name: &'static str,
    file_name: &'static str,
    description: &'static str,
    size_mb: f32,
}

const MODEL_CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: "howatto",
        name: "Howatto (ほわっと)",
        file_name: "V2-AISO-HOWATTO.pth",
        description: "Suara lembut, hangat, dan santai (RVC v2).",
        size_mb: 55.1,
    },
    CatalogEntry {
        id: "kakkoii",
        name: "Kakkoii (かっこいい)",
        file_name: "V2-AISO-KAKKOII.pth",
        description: "Suara tegas, rendah-sedang, dan keren (RVC v2).",
        size_mb: 55.1,
    },
    CatalogEntry {
        id: "sarasara",
        name: "Sarasara (さらさら)",
        file_name: "V2-AISO-SARASARA.pth",
        description: "Suara ringan, halus, dan natural (RVC v2).",
        size_mb: 55.1,
    },
    CatalogEntry {
        id: "sittori",
        name: "Sittori (しっとり)",
        file_name: "V2-AISO-SITTORI.pth",
        description: "Suara tenang, matang, dan lembut (RVC v2).",
        size_mb: 55.1,
    },
    CatalogEntry {
        id: "syakitto",
        name: "Syakitto (しゃきっと)",
        file_name: "V2-AISO-SYAKITTO.pth",
        description: "Suara cerah, jelas, dan energik (RVC v2).",
        size_mb: 55.1,
    },
];

struct SidecarProcess {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl SidecarProcess {
    fn spawn(python_exe: &str, script_path: &PathBuf) -> Result<Self, String> {
        let mut child = Command::new(python_exe)
            .arg(script_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| format!("Gagal menjalankan sidecar Python: {error}"))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Gagal membuka stdin sidecar Python.".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Gagal membuka stdout sidecar Python.".to_string())?;
        let mut process = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        };

        // Baca event "started" dari sidecar.
        let _ = process.read_response()?;
        Ok(process)
    }

    fn send_command(&mut self, payload: &serde_json::Value) -> Result<serde_json::Value, String> {
        let line = serde_json::to_string(payload)
            .map_err(|error| format!("Gagal serialize perintah sidecar: {error}"))?;
        writeln!(self.stdin, "{line}")
            .and_then(|()| self.stdin.flush())
            .map_err(|error| format!("Gagal mengirim perintah ke sidecar: {error}"))?;
        self.read_response()
    }

    fn read_response(&mut self) -> Result<serde_json::Value, String> {
        let mut line = String::new();
        let bytes = self
            .stdout
            .read_line(&mut line)
            .map_err(|error| format!("Gagal membaca respon sidecar: {error}"))?;
        if bytes == 0 {
            return Err("Proses sidecar Python berhenti secara tak terduga.".to_string());
        }
        serde_json::from_str::<serde_json::Value>(line.trim())
            .map_err(|error| format!("Respon sidecar bukan JSON valid: {error}"))
    }

    fn shutdown(&mut self) {
        let _ = self.send_command(&serde_json::json!({ "cmd": "shutdown" }));
        let _ = self.child.wait();
    }
}

pub struct VoiceChangerManager {
    inner: Mutex<VoiceChangerState>,
    sidecar: Mutex<Option<SidecarProcess>>,
    enabled_flag: Arc<AtomicBool>,
    models_dir: PathBuf,
}

impl Default for VoiceChangerManager {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceChangerManager {
    pub fn new() -> Self {
        let models_dir = default_models_dir();
        let state = VoiceChangerState {
            enabled: false,
            selected_model_id: Some("howatto".to_string()),
            pitch_semitones: 0,
            index_rate: 0.0,
            sidecar_ready: false,
            status: "Nonaktif".to_string(),
            models_dir: models_dir.to_string_lossy().to_string(),
            error: None,
        };
        Self {
            inner: Mutex::new(state),
            sidecar: Mutex::new(None),
            enabled_flag: Arc::new(AtomicBool::new(false)),
            models_dir,
        }
    }

    /// Flag atomik lock-free untuk callback audio `cpal`.
    pub fn enabled_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.enabled_flag)
    }

    /// Proses satu chunk audio mono `f32` lewat sidecar RVC v2.
    pub fn process_chunk(&self, samples: &[f32], sample_rate: u32) -> Result<Vec<f32>, String> {
        if samples.is_empty() || !self.enabled_flag.load(Ordering::Relaxed) {
            return Ok(samples.to_vec());
        }
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for &sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let audio_b64 = base64_encode(&bytes);

        let mut guard = self
            .sidecar
            .lock()
            .map_err(|_| "Gagal mengunci sidecar voice changer.".to_string())?;
        let Some(proc) = guard.as_mut() else {
            return Ok(samples.to_vec());
        };

        let resp = proc.send_command(&serde_json::json!({
            "cmd": "process_audio",
            "audioB64": audio_b64,
            "sampleRate": sample_rate,
        }))?;

        if resp.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            let msg = resp
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("Sidecar gagal memproses chunk audio.");
            return Err(msg.to_string());
        }

        let out_b64 = resp.get("audioB64").and_then(|v| v.as_str()).unwrap_or("");
        if out_b64.is_empty() {
            return Ok(Vec::new());
        }
        let out_bytes = base64_decode(out_b64)?;
        let mut out_samples = Vec::with_capacity(out_bytes.len() / 4);
        for &chunk in out_bytes.as_chunks::<4>().0 {
            out_samples.push(f32::from_le_bytes(chunk));
        }
        Ok(out_samples)
    }

    pub fn shutdown(&self) {
        self.enabled_flag.store(false, Ordering::Relaxed);
        if let Ok(mut guard) = self.sidecar.lock() {
            if let Some(mut proc) = guard.take() {
                proc.shutdown();
            }
        }
    }

    pub fn list_models(&self) -> Vec<VoiceModelInfo> {
        MODEL_CATALOG
            .iter()
            .map(|entry| {
                let path = self.models_dir.join(entry.file_name);
                let downloaded = path.is_file();
                VoiceModelInfo {
                    id: entry.id.to_string(),
                    name: entry.name.to_string(),
                    file_name: entry.file_name.to_string(),
                    description: entry.description.to_string(),
                    size_mb: entry.size_mb,
                    download_url: format!("{HF_BASE_URL}/{}", entry.file_name),
                    downloaded,
                    local_path: if downloaded {
                        Some(path.to_string_lossy().to_string())
                    } else {
                        None
                    },
                }
            })
            .collect()
    }

    fn find_entry(model_id: &str) -> Option<&'static CatalogEntry> {
        MODEL_CATALOG.iter().find(|entry| entry.id == model_id)
    }
}

fn find_sidecar_script() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("scripts").join("rvc_sidecar.py"));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join("scripts").join("rvc_sidecar.py"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("scripts").join("rvc_sidecar.py"));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn default_models_dir() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("com", "GibranDevLab", "OpenMic Studio") {
        return dirs.data_local_dir().join("voice-models").join("rvc-v2");
    }
    PathBuf::from("voice-models").join("rvc-v2")
}

fn default_runtime_dir() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("com", "GibranDevLab", "OpenMic Studio") {
        return dirs.data_local_dir().join("voice-runtime");
    }
    PathBuf::from("voice-runtime")
}

fn runtime_python_path(runtime_dir: &std::path::Path) -> PathBuf {
    if cfg!(target_os = "windows") {
        runtime_dir.join("Scripts").join("python.exe")
    } else {
        runtime_dir.join("bin").join("python")
    }
}

fn detect_python() -> PythonEnvStatus {
    let runtime_py = runtime_python_path(&default_runtime_dir());
    if runtime_py.is_file() {
        let exe_str = runtime_py.to_string_lossy().to_string();
        if let Ok(out) = Command::new(&runtime_py).arg("--version").output() {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let version = if !stdout.is_empty() { stdout } else { stderr };
                return PythonEnvStatus {
                    available: true,
                    executable: Some(exe_str),
                    version: if version.is_empty() {
                        None
                    } else {
                        Some(version)
                    },
                    message: "Engine Voice Changer lokal (venv) terdeteksi dan siap dipakai."
                        .to_string(),
                };
            }
        }
    }

    let mut candidates: Vec<String> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local_app_data)
                .join("Programs")
                .join("Python");
            for ver in ["Python312", "Python311", "Python310", "Python313"] {
                let candidate = base.join(ver).join("python.exe");
                if candidate.is_file() {
                    candidates.push(candidate.to_string_lossy().to_string());
                }
            }
        }
        candidates.push("py".to_string());
        candidates.push("python".to_string());
    }
    #[cfg(not(target_os = "windows"))]
    {
        candidates.push("python3".to_string());
        candidates.push("python".to_string());
    }

    for exe in &candidates {
        let output = Command::new(exe).arg("--version").output();
        if let Ok(out) = output {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let version = if !stdout.is_empty() { stdout } else { stderr };
                return PythonEnvStatus {
                    available: true,
                    executable: Some(exe.clone()),
                    version: if version.is_empty() {
                        None
                    } else {
                        Some(version)
                    },
                    message: "Python terdeteksi. Siap dipakai untuk sidecar RVC v2.".to_string(),
                };
            }
        }
    }

    PythonEnvStatus {
        available: false,
        executable: None,
        version: None,
        message:
            "Python belum terdeteksi di PATH. Instal Python 3.10+ untuk menjalankan sidecar RVC v2."
                .to_string(),
    }
}

#[tauri::command]
pub fn get_voice_changer_state(
    manager: State<'_, Arc<VoiceChangerManager>>,
) -> Result<VoiceChangerState, String> {
    let state = manager
        .inner
        .lock()
        .map_err(|_| "Gagal membaca state voice changer.".to_string())?;
    Ok(state.clone())
}

#[tauri::command]
pub fn list_voice_models(
    manager: State<'_, Arc<VoiceChangerManager>>,
) -> Result<Vec<VoiceModelInfo>, String> {
    Ok(manager.list_models())
}

#[tauri::command]
pub fn check_python_env() -> Result<PythonEnvStatus, String> {
    Ok(detect_python())
}

#[tauri::command]
pub async fn install_voice_engine() -> Result<PythonEnvStatus, String> {
    let base_py = detect_python();
    if !base_py.available {
        return Err(
            "Python 3.10+ belum ditemukan di sistem. Instal Python sekali, lalu klik Pasang Engine lagi."
                .to_string(),
        );
    }

    let runtime_dir = default_runtime_dir();
    let runtime_py = runtime_python_path(&runtime_dir);
    if !runtime_py.is_file() {
        let py_exe = base_py.executable.unwrap_or_else(|| "python".to_string());
        let venv_status = Command::new(&py_exe)
            .args(["-m", "venv"])
            .arg(&runtime_dir)
            .status()
            .map_err(|error| format!("Gagal membuat environment lokal: {error}"))?;
        if !venv_status.success() {
            return Err(format!(
                "Pembuatan environment lokal gagal (kode {venv_status})."
            ));
        }
    }

    let pip_status = Command::new(&runtime_py)
        .args([
            "-m",
            "pip",
            "install",
            "--upgrade",
            "pip",
            "torch",
            "torchaudio",
            "numpy",
            "soundfile",
            "rvc-python",
        ])
        .status()
        .map_err(|error| format!("Gagal memasang dependensi Voice Changer: {error}"))?;

    if !pip_status.success() {
        return Err(format!(
            "Pemasangan paket RVC gagal (kode {pip_status}). Periksa koneksi internet."
        ));
    }

    Ok(detect_python())
}

#[tauri::command]
pub async fn set_voice_changer_enabled(
    manager: State<'_, Arc<VoiceChangerManager>>,
    enabled: bool,
) -> Result<VoiceChangerState, String> {
    let mut state = manager
        .inner
        .lock()
        .map_err(|_| "Gagal mengubah state voice changer.".to_string())?;

    if enabled {
        let model_id = state
            .selected_model_id
            .clone()
            .ok_or_else(|| "Pilih model suara terlebih dahulu.".to_string())?;
        let entry = VoiceChangerManager::find_entry(&model_id)
            .ok_or_else(|| "Model suara tidak dikenali.".to_string())?;
        let model_path = manager.models_dir.join(entry.file_name);
        if !model_path.is_file() {
            state.enabled = false;
            state.sidecar_ready = false;
            state.status = "Model belum diunduh".to_string();
            state.error = Some(format!("Unduh model {} terlebih dahulu.", entry.name));
            return Ok(state.clone());
        }

        let py = detect_python();
        if !py.available {
            state.enabled = false;
            state.sidecar_ready = false;
            state.status = "Python tidak ditemukan".to_string();
            state.error = Some(py.message);
            return Ok(state.clone());
        }

        let Some(script_path) = find_sidecar_script() else {
            state.enabled = false;
            state.sidecar_ready = false;
            state.status = "Script sidecar tidak ditemukan".to_string();
            state.error = Some("File scripts/rvc_sidecar.py tidak ditemukan.".to_string());
            return Ok(state.clone());
        };

        let python_exe = py.executable.unwrap_or_else(|| "python".to_string());
        let mut proc = match SidecarProcess::spawn(&python_exe, &script_path) {
            Ok(p) => p,
            Err(err) => {
                state.enabled = false;
                state.sidecar_ready = false;
                state.status = "Gagal menjalankan sidecar".to_string();
                state.error = Some(err);
                return Ok(state.clone());
            }
        };

        let load_resp = proc.send_command(&serde_json::json!({
            "cmd": "load",
            "modelPath": model_path.to_string_lossy(),
            "pitch": state.pitch_semitones,
            "indexRate": state.index_rate,
        }));

        match load_resp {
            Ok(resp) if resp.get("ok").and_then(|v| v.as_bool()) == Some(true) => {
                if let Ok(mut guard) = manager.sidecar.lock() {
                    if let Some(mut old) = guard.take() {
                        old.shutdown();
                    }
                    *guard = Some(proc);
                }
                state.enabled = true;
                state.sidecar_ready = true;
                state.status = format!("Aktif (sidecar berjalan) — {}", entry.name);
                state.error = None;
                manager.enabled_flag.store(true, Ordering::Relaxed);
            }
            Ok(resp) => {
                proc.shutdown();
                let msg = resp
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Sidecar gagal memuat model.")
                    .to_string();
                state.enabled = false;
                state.sidecar_ready = false;
                state.status = "Gagal memuat model".to_string();
                state.error = Some(msg);
            }
            Err(err) => {
                proc.shutdown();
                state.enabled = false;
                state.sidecar_ready = false;
                state.status = "Error IPC sidecar".to_string();
                state.error = Some(err);
            }
        }
    } else {
        manager.shutdown();
        state.enabled = false;
        state.sidecar_ready = false;
        state.status = "Nonaktif".to_string();
        state.error = None;
    }

    Ok(state.clone())
}

#[tauri::command]
pub fn set_voice_changer_model(
    manager: State<'_, Arc<VoiceChangerManager>>,
    model_id: String,
) -> Result<VoiceChangerState, String> {
    let entry = VoiceChangerManager::find_entry(&model_id)
        .ok_or_else(|| "Model suara tidak ditemukan di katalog.".to_string())?;
    let mut state = manager
        .inner
        .lock()
        .map_err(|_| "Gagal mengubah model voice changer.".to_string())?;
    state.selected_model_id = Some(entry.id.to_string());
    state.error = None;
    if state.enabled {
        let model_path = manager.models_dir.join(entry.file_name);
        if model_path.is_file() {
            state.status = format!("Aktif (sidecar siap) — {}", entry.name);
        } else {
            state.enabled = false;
            state.sidecar_ready = false;
            state.status = "Model belum diunduh".to_string();
            state.error = Some(format!("Unduh model {} terlebih dahulu.", entry.name));
        }
    }
    Ok(state.clone())
}

#[tauri::command]
pub fn set_voice_changer_pitch(
    manager: State<'_, Arc<VoiceChangerManager>>,
    pitch_semitones: i32,
) -> Result<VoiceChangerState, String> {
    let mut state = manager
        .inner
        .lock()
        .map_err(|_| "Gagal mengubah pitch voice changer.".to_string())?;
    state.pitch_semitones = pitch_semitones.clamp(-12, 12);
    Ok(state.clone())
}

#[tauri::command]
pub fn download_voice_model(
    manager: State<'_, Arc<VoiceChangerManager>>,
    model_id: String,
) -> Result<VoiceModelInfo, String> {
    let entry = VoiceChangerManager::find_entry(&model_id)
        .ok_or_else(|| "Model suara tidak ditemukan di katalog.".to_string())?;
    fs::create_dir_all(&manager.models_dir)
        .map_err(|error| format!("Gagal membuat folder model: {error}"))?;

    let target = manager.models_dir.join(entry.file_name);
    let url = format!("{HF_BASE_URL}/{}", entry.file_name);
    let temp = manager.models_dir.join(format!("{}.part", entry.file_name));

    let curl_bin = if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    };

    let status = Command::new(curl_bin)
        .args(["-L", "-f", "--silent", "--show-error", "-o"])
        .arg(&temp)
        .arg(&url)
        .status()
        .map_err(|error| format!("Gagal menjalankan {curl_bin}: {error}"))?;

    if !status.success() {
        let _ = fs::remove_file(&temp);
        return Err(format!(
            "Unduhan {} gagal (kode {status}).",
            entry.file_name
        ));
    }

    fs::rename(&temp, &target).map_err(|error| {
        let _ = fs::remove_file(&temp);
        format!("Gagal menyimpan model: {error}")
    })?;

    Ok(VoiceModelInfo {
        id: entry.id.to_string(),
        name: entry.name.to_string(),
        file_name: entry.file_name.to_string(),
        description: entry.description.to_string(),
        size_mb: entry.size_mb,
        download_url: url,
        downloaded: true,
        local_path: Some(target.to_string_lossy().to_string()),
    })
}

#[tauri::command]
pub fn delete_voice_model(
    manager: State<'_, Arc<VoiceChangerManager>>,
    model_id: String,
) -> Result<Vec<VoiceModelInfo>, String> {
    let entry = VoiceChangerManager::find_entry(&model_id)
        .ok_or_else(|| "Model suara tidak ditemukan di katalog.".to_string())?;
    let target = manager.models_dir.join(entry.file_name);
    if target.is_file() {
        fs::remove_file(&target).map_err(|error| format!("Gagal menghapus model: {error}"))?;
    }

    if let Ok(mut state) = manager.inner.lock() {
        if state.selected_model_id.as_deref() == Some(entry.id) && state.enabled {
            state.enabled = false;
            state.sidecar_ready = false;
            state.status = "Nonaktif (model dihapus)".to_string();
        }
    }

    Ok(manager.list_models())
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    fn val(b: u8) -> Result<u32, String> {
        match b {
            b'A'..=b'Z' => Ok(u32::from(b - b'A')),
            b'a'..=b'z' => Ok(u32::from(b - b'a') + 26),
            b'0'..=b'9' => Ok(u32::from(b - b'0') + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("Karakter base64 tidak valid.".to_string()),
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        if chunk.len() < 4 {
            break;
        }
        let n0 = val(chunk[0])?;
        let n1 = val(chunk[1])?;
        let n2 = if chunk[2] == b'=' { 0 } else { val(chunk[2])? };
        let n3 = if chunk[3] == b'=' { 0 } else { val(chunk[3])? };
        let n = (n0 << 18) | (n1 << 12) | (n2 << 6) | n3;
        out.push(((n >> 16) & 0xff) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xff) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_five_japanese_models() {
        assert_eq!(MODEL_CATALOG.len(), 5);
        assert!(VoiceChangerManager::find_entry("howatto").is_some());
        assert!(VoiceChangerManager::find_entry("kakkoii").is_some());
        assert!(VoiceChangerManager::find_entry("sarasara").is_some());
        assert!(VoiceChangerManager::find_entry("sittori").is_some());
        assert!(VoiceChangerManager::find_entry("syakitto").is_some());
        assert!(VoiceChangerManager::find_entry("unknown").is_none());
    }

    #[test]
    fn manager_defaults_to_disabled_and_index_rate_zero() {
        let manager = VoiceChangerManager::new();
        let state = manager.inner.lock().unwrap();
        assert!(!state.enabled);
        assert_eq!(state.pitch_semitones, 0);
        assert!((state.index_rate - 0.0).abs() < f32::EPSILON);
    }
}
