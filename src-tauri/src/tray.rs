//! System tray: menu mute, tampilkan jendela, dan keluar.
//!
//! Status mute di menu centang selalu disinkronkan dengan engine audio dan
//! dikirim ke UI lewat event `mute-changed`, baik perubahan berasal dari UI,
//! tray, maupun pintasan global.

use std::sync::Mutex;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::audio::engine::AudioEngine;

/// Event backend → UI setiap kali status mute berubah.
pub const MUTE_CHANGED_EVENT: &str = "mute-changed";

const TRAY_ID: &str = "main-tray";
const MENU_MUTE: &str = "tray-mute";
const MENU_SHOW: &str = "tray-show";
const MENU_QUIT: &str = "tray-quit";

/// Item menu mute yang perlu diperbarui status centangnya.
struct TrayState {
    mute_item: Mutex<Option<CheckMenuItem<Wry>>>,
}

/// Membuat ikon tray beserta menunya. Dipanggil sekali saat setup aplikasi.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let mute_item = CheckMenuItem::with_id(app, MENU_MUTE, "Mute", true, false, None::<&str>)?;
    let show_item = MenuItem::with_id(app, MENU_SHOW, "Tampilkan", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, "Keluar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&mute_item, &show_item, &separator, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("OpenMic Studio")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_MUTE => toggle_mute(app),
            MENU_SHOW => show_main_window(app),
            MENU_QUIT => {
                if let Some(engine) = app.try_state::<AudioEngine>() {
                    let _ = engine.stop();
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => show_main_window(app),
                _ => {}
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;

    app.manage(TrayState {
        mute_item: Mutex::new(Some(mute_item)),
    });
    Ok(())
}

/// Menampilkan, memulihkan, dan memfokuskan jendela utama.
fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Mengubah mute menjadi kebalikannya lalu menyinkronkan tray dan UI.
pub fn toggle_mute(app: &AppHandle) {
    let Some(engine) = app.try_state::<AudioEngine>() else {
        return;
    };
    let current = engine
        .audio_state()
        .map(|state| state.muted)
        .unwrap_or(false);
    let next = !current;
    if engine.set_muted(next).is_ok() {
        sync_mute(app, next);
    }
}

/// Menyinkronkan status mute ke menu tray dan UI.
pub fn sync_mute(app: &AppHandle, muted: bool) {
    let _ = app.emit(MUTE_CHANGED_EVENT, muted);
    if let Some(state) = app.try_state::<TrayState>() {
        if let Ok(guard) = state.mute_item.lock() {
            if let Some(item) = guard.as_ref() {
                let _ = item.set_checked(muted);
            }
        }
    }
}
