pub mod audio;
pub mod config;
pub mod dsp;
pub mod recorder;

use audio::device::{list_devices, spawn_device_watcher};
use audio::engine::{
    get_audio_state, get_effects, set_effects, set_gain, set_monitor_device, set_monitor_enabled,
    set_monitor_volume, set_mute, start_meter, stop_meter, AudioEngine,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .manage(AudioEngine::default())
        .setup(|app| {
            spawn_device_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_devices,
            start_meter,
            stop_meter,
            set_gain,
            set_mute,
            set_monitor_enabled,
            set_monitor_device,
            set_monitor_volume,
            get_audio_state,
            get_effects,
            set_effects
        ]);

    match builder.build(tauri::generate_context!()) {
        Ok(app) => app.run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                let _ = app_handle.state::<AudioEngine>().stop();
            }
        }),
        Err(error) => eprintln!("Gagal menjalankan OpenMic Studio: {error}"),
    }
}
