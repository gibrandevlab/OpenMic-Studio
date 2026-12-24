pub mod audio;
pub mod config;
pub mod dsp;
pub mod recorder;

use audio::device::{list_devices, spawn_device_watcher};
use audio::engine::{start_meter, stop_meter, AudioEngine};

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
            stop_meter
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
