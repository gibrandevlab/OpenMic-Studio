pub mod audio;
pub mod config;
pub mod dsp;
pub mod export;
pub mod hotkey;
pub mod library;
pub mod recorder;
pub mod tray;
pub mod voice_changer;

use audio::device::{create_linux_virtual_mic, list_devices, spawn_device_watcher};
use audio::engine::{
    get_audio_state, get_effects, get_eq, set_effects, set_eq, set_gain, set_monitor_device,
    set_monitor_enabled, set_monitor_volume, set_mute, set_virtual_mic_device,
    set_virtual_mic_enabled, start_meter, stop_meter, AudioEngine,
};
use export::{export_recording, ffmpeg_available};
use hotkey::{get_hotkey_status, set_mute_hotkey};
use library::{delete_recording, list_recordings, rename_recording};
use std::sync::Arc;
use tauri_plugin_global_shortcut::ShortcutState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let recorder = Arc::new(recorder::Recorder::new());
    let voice_changer = Arc::new(voice_changer::VoiceChangerManager::new());
    let engine = AudioEngine::new(Arc::clone(&recorder), Arc::clone(&voice_changer));
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        tray::toggle_mute(app);
                    }
                })
                .build(),
        )
        .manage(engine)
        .manage(recorder)
        .manage(voice_changer)
        .setup(|app| {
            let handle = app.handle().clone();
            tray::setup(&handle)?;
            let hotkey_status = hotkey::setup(&handle);
            if let Some(error) = hotkey_status.error {
                eprintln!("Pintasan mute global tidak aktif: {error}");
            }
            spawn_device_watcher(handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_devices,
            create_linux_virtual_mic,
            start_meter,
            stop_meter,
            set_gain,
            set_mute,
            set_monitor_enabled,
            set_monitor_device,
            set_monitor_volume,
            set_virtual_mic_enabled,
            set_virtual_mic_device,
            get_audio_state,
            get_effects,
            set_effects,
            get_eq,
            set_eq,
            get_hotkey_status,
            set_mute_hotkey,
            config::get_settings,
            config::save_settings,
            config::get_presets,
            config::save_preset,
            config::delete_preset,
            recorder::get_recorder_state,
            recorder::start_recording,
            recorder::pause_recording,
            recorder::stop_recording,
            list_recordings,
            rename_recording,
            delete_recording,
            export_recording,
            ffmpeg_available,
            voice_changer::get_voice_changer_state,
            voice_changer::list_voice_models,
            voice_changer::check_python_env,
            voice_changer::install_voice_engine,
            voice_changer::set_voice_changer_enabled,
            voice_changer::set_voice_changer_model,
            voice_changer::set_voice_changer_pitch,
            voice_changer::download_voice_model,
            voice_changer::delete_voice_model
        ]);

    match builder.build(tauri::generate_context!()) {
        Ok(app) => app.run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                let _ = app_handle.state::<AudioEngine>().stop();
                let _ = app_handle.state::<Arc<recorder::Recorder>>().stop();
                app_handle
                    .state::<Arc<voice_changer::VoiceChangerManager>>()
                    .shutdown();
            }
        }),
        Err(error) => eprintln!("Gagal menjalankan OpenMic Studio: {error}"),
    }
}
