pub mod audio;
pub mod config;
pub mod dsp;
pub mod recorder;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Err(error) = tauri::Builder::default().run(tauri::generate_context!()) {
        eprintln!("Gagal menjalankan OpenMic Studio: {error}");
    }
}
