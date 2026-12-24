//! Pintasan global untuk mute mikrofon.
//!
//! Default Ctrl+Shift+M, dapat diubah dari UI, dan batasan disimpan di berkas
//! konfigurasi. Pendaftaran yang bentrok dengan aplikasi lain ditolak tanpa
//! melepas pintasan lama. Di Linux Wayland, dukungan pintasan global bergantung
//! pada compositor (lihat docs/UJI-MANUAL.md).

use std::str::FromStr;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut};

/// Pintasan mute default.
pub const DEFAULT_MUTE_HOTKEY: &str = "Ctrl+Shift+M";

/// Status pintasan global yang ditampilkan di UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyStatus {
    /// Bentuk tampilan pintasan, mis. `Ctrl+Shift+M`.
    pub shortcut: String,
    /// True bila pintasan berhasil terdaftar di sistem.
    pub registered: bool,
    /// Pesan bila pendaftaran gagal (mis. bentrok aplikasi lain).
    pub error: Option<String>,
}

/// State pintasan yang dibagi ke command Tauri.
pub struct HotkeyState {
    current: Mutex<HotkeyStatus>,
}

/// Memuat konfigurasi pintasan lalu mendaftarkannya. Mengembalikan status awal.
pub fn setup(app: &AppHandle) -> HotkeyStatus {
    let saved = crate::config::load_app_config().0.mute_hotkey;
    let status = match Shortcut::from_str(saved.trim()) {
        Ok(shortcut) => match app.global_shortcut().register(shortcut) {
            Ok(()) => HotkeyStatus {
                shortcut: format_hotkey(&shortcut),
                registered: true,
                error: None,
            },
            Err(error) => HotkeyStatus {
                shortcut: format_hotkey(&shortcut),
                registered: false,
                error: Some(format!(
                    "Pintasan {} tidak dapat didaftarkan karena kemungkinan sudah dipakai aplikasi lain ({error}).",
                    format_hotkey(&shortcut)
                )),
            },
        },
        Err(error) => HotkeyStatus {
            shortcut: saved,
            registered: false,
            error: Some(format!("Format pintasan tersimpan tidak valid: {error}")),
        },
    };
    app.manage(HotkeyState {
        current: Mutex::new(status.clone()),
    });
    status
}

fn format_hotkey(shortcut: &Shortcut) -> String {
    let mut parts: Vec<String> = Vec::new();
    if shortcut.mods.contains(Modifiers::CONTROL) {
        parts.push("Ctrl".to_string());
    }
    if shortcut.mods.contains(Modifiers::SHIFT) {
        parts.push("Shift".to_string());
    }
    if shortcut.mods.contains(Modifiers::ALT) {
        parts.push("Alt".to_string());
    }
    if shortcut.mods.contains(Modifiers::SUPER) {
        parts.push(if cfg!(target_os = "macos") {
            "Cmd".to_string()
        } else {
            "Super".to_string()
        });
    }
    let code = format!("{:?}", shortcut.key);
    let label = if let Some(rest) = code.strip_prefix("Key") {
        rest.to_string()
    } else if let Some(rest) = code.strip_prefix("Digit") {
        rest.to_string()
    } else {
        code
    };
    parts.push(label);
    parts.join("+")
}

/// Command Tauri: baca status pintasan mute saat ini.
#[tauri::command]
pub fn get_hotkey_status(state: State<'_, HotkeyState>) -> Result<HotkeyStatus, String> {
    state
        .current
        .lock()
        .map(|guard| guard.clone())
        .map_err(|_| "Status pintasan tidak dapat diakses.".to_string())
}

/// Command Tauri: ganti pintasan mute global.
///
/// Bila pendaftaran gagal (mis. bentrok), pintasan lama tetap aktif dan berkas
/// konfigurasi dikembalikan ke nilai sebelumnya.
#[tauri::command]
pub fn set_mute_hotkey(
    app: AppHandle,
    state: State<'_, HotkeyState>,
    shortcut: String,
) -> Result<HotkeyStatus, String> {
    let raw = shortcut.trim();
    if raw.is_empty() {
        return Err("Pintasan tidak boleh kosong.".to_string());
    }
    let parsed = Shortcut::from_str(raw)
        .map_err(|_| format!("Format pintasan \"{raw}\" tidak dikenali. Contoh: Ctrl+Shift+M."))?;
    let display = format_hotkey(&parsed);
    let current = state
        .current
        .lock()
        .map_err(|_| "Status pintasan tidak dapat diakses.".to_string())?
        .clone();
    let current_shortcut = Shortcut::from_str(current.shortcut.trim()).ok();
    if current.registered && current_shortcut == Some(parsed) {
        return Ok(current);
    }

    let previous_config = crate::config::load_app_config().0;
    crate::config::update_app_config(|config| {
        config.mute_hotkey = display.clone();
    })?;

    if let Err(error) = app.global_shortcut().register(parsed) {
        // Kembalikan berkas konfigurasi agar tidak menunjuk pintasan yang gagal.
        let _ = crate::config::save_app_config(&previous_config);
        return Err(format!(
            "Pintasan {display} tidak dapat didaftarkan karena kemungkinan sudah dipakai aplikasi lain ({error})."
        ));
    }

    if let Some(old) = current_shortcut {
        if old != parsed {
            let _ = app.global_shortcut().unregister(old);
        }
    }

    let next = HotkeyStatus {
        shortcut: display,
        registered: true,
        error: None,
    };
    if let Ok(mut guard) = state.current.lock() {
        *guard = next.clone();
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_hotkey_parses_and_formats_back() {
        let shortcut = Shortcut::from_str(DEFAULT_MUTE_HOTKEY).expect("pintasan default valid");
        assert_eq!(format_hotkey(&shortcut), "Ctrl+Shift+M");
        assert_eq!(shortcut.mods, Modifiers::CONTROL | Modifiers::SHIFT);
    }

    #[test]
    fn accepts_raw_key_codes_from_frontend() {
        let shortcut = Shortcut::from_str("Ctrl+Alt+KeyM").expect("kode tombol valid");
        assert_eq!(format_hotkey(&shortcut), "Ctrl+Alt+M");
        assert!(Shortcut::from_str("").is_err());
        assert!(Shortcut::from_str("Ctrl+Shift").is_err());
    }
}
