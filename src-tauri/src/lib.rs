pub mod audio;
pub mod config;
pub mod dsp;
pub mod recorder;

use audio::device::{list_devices, spawn_device_watcher};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .setup(|app| {
            spawn_device_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![list_devices]);

    if let Err(error) = builder.run(tauri::generate_context!()) {
        eprintln!("Gagal menjalankan OpenMic Studio: {error}");
    }
}
