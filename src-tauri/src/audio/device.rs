//! Enumerasi perangkat audio dan pemantauan hot-plug.
//!
//! ID perangkat diambil dari [`cpal::DeviceId`] (bukan indeks enumerasi) sehingga
//! tetap stabil saat perangkat lain dicabut/dipasang. Catatan: cpal tidak
//! menyediakan ID yang dijamin sama lintas backend audio; aplikasi hanya memakai
//! host default. Dua mikrofon dengan nama tampilan identik tetap punya ID berbeda,
//! tetapi UI belum bisa membedakannya selain lewat ID tersebut.

use std::collections::BTreeSet;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, ErrorKind, Host, SupportedBufferSize, SupportedStreamConfigRange};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// Event yang dikirim saat daftar perangkat input/output berubah.
pub const DEVICES_CHANGED_EVENT: &str = "devices-changed";

/// Interval polling hot-plug di thread non-audio.
const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// Sample rate umum yang dilaporkan bila didukung rentang konfigurasi perangkat.
const COMMON_SAMPLE_RATES: [u32; 15] = [
    8_000, 11_025, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400,
    192_000, 352_800, 384_000, 768_000,
];

/// Informasi satu perangkat audio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_virtual: bool,
    pub sample_rates: Vec<u32>,
    pub channels: u16,
    /// Ukuran buffer yang didukung perangkat (kosong = hanya default perangkat).
    pub buffer_sizes: Vec<u32>,
}

/// Deteksi nama perangkat kabel audio virtual umum lintas OS.
pub fn is_virtual_audio_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    const KEYWORDS: &[&str] = &[
        "cable input",
        "cable output",
        "vb-audio",
        "vb-cable",
        "voicemeeter",
        "blackhole",
        "loopback",
        "soundflower",
        "virtual",
        "openmic",
        "null sink",
    ];
    KEYWORDS.iter().any(|keyword| lower.contains(keyword))
}

/// Command Tauri (Linux): buat virtual sink + source "OpenMic Studio Mic"
/// lewat `pactl` (PipeWire/PulseAudio).
#[tauri::command]
pub fn create_linux_virtual_mic() -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let sink_out = Command::new("pactl")
            .args([
                "load-module",
                "module-null-sink",
                "sink_name=OpenMicStudioSink",
                "sink_properties=device.description=OpenMic_Studio_Virtual_Sink",
            ])
            .output()
            .map_err(|error| format!("Gagal menjalankan pactl: {error}"))?;
        if !sink_out.status.success() {
            let stderr = String::from_utf8_lossy(&sink_out.stderr);
            return Err(format!("Gagal membuat virtual sink: {stderr}"));
        }
        let source_out = Command::new("pactl")
            .args([
                "load-module",
                "module-remap-source",
                "master=OpenMicStudioSink.monitor",
                "source_name=OpenMicStudioMic",
                "source_properties=device.description=OpenMic_Studio_Mic",
            ])
            .output()
            .map_err(|error| format!("Gagal menjalankan pactl: {error}"))?;
        if !source_out.status.success() {
            let stderr = String::from_utf8_lossy(&source_out.stderr);
            return Err(format!("Gagal membuat virtual source: {stderr}"));
        }
        Ok("OpenMicStudioSink".to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("Pembuatan virtual mic otomatis hanya tersedia di Linux.".to_string())
    }
}

/// Daftar perangkat input dan output.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLists {
    pub inputs: Vec<DeviceInfo>,
    pub outputs: Vec<DeviceInfo>,
}

/// Command Tauri untuk membaca daftar perangkat saat ini.
#[tauri::command]
pub fn list_devices() -> Result<DeviceLists, String> {
    enumerate_devices()
}

/// Enumerasi perangkat input dan output dari host audio default.
pub fn enumerate_devices() -> Result<DeviceLists, String> {
    let host = cpal::default_host();
    enumerate_host(&host)
}

fn enumerate_host(host: &Host) -> Result<DeviceLists, String> {
    let default_input = host
        .default_input_device()
        .and_then(|device| device.id().ok());
    let default_output = host
        .default_output_device()
        .and_then(|device| device.id().ok());

    let devices = host
        .devices()
        .map_err(|error| describe_error(&error, "membaca daftar perangkat audio"))?;

    let mut lists = DeviceLists::default();
    for device in devices {
        // Perangkat bisa hilang di tengah enumerasi; lewati tanpa menggagalkan semuanya.
        let Ok(id) = device.id() else {
            continue;
        };
        let name = device
            .description()
            .map(|description| description.name().to_string())
            .unwrap_or_else(|_| device.to_string());

        let is_default_input = default_input.as_ref() == Some(&id);
        let is_default_output = default_output.as_ref() == Some(&id);
        let id_string = id.to_string();

        match collect_device_info(&device, true, &name, &id_string, is_default_input) {
            Ok(Some(info)) => lists.inputs.push(info),
            Ok(None) => {}
            Err(error) => return Err(describe_error(&error, "membaca konfigurasi input")),
        }
        match collect_device_info(&device, false, &name, &id_string, is_default_output) {
            Ok(Some(info)) => lists.outputs.push(info),
            Ok(None) => {}
            Err(error) => return Err(describe_error(&error, "membaca konfigurasi output")),
        }
    }

    // Urutan stabil agar perbandingan snapshot hot-plug tidak berisik.
    lists.inputs.sort_by_key(sort_key);
    lists.outputs.sort_by_key(sort_key);
    Ok(lists)
}

fn sort_key(device: &DeviceInfo) -> (String, String) {
    (device.name.to_lowercase(), device.id.clone())
}

fn collect_device_info(
    device: &Device,
    input: bool,
    name: &str,
    id: &str,
    is_default: bool,
) -> Result<Option<DeviceInfo>, cpal::Error> {
    let configs: Vec<SupportedStreamConfigRange> = if input {
        match device.supported_input_configs() {
            Ok(configs) => configs.collect(),
            Err(error) => return handle_config_error(error),
        }
    } else {
        match device.supported_output_configs() {
            Ok(configs) => configs.collect(),
            Err(error) => return handle_config_error(error),
        }
    };
    if configs.is_empty() {
        return Ok(None);
    }

    let default_config = if input {
        device.default_input_config().ok()
    } else {
        device.default_output_config().ok()
    };
    let ranges = configs
        .iter()
        .map(|config| (config.min_sample_rate(), config.max_sample_rate()));
    let sample_rates =
        collect_sample_rates(ranges, default_config.map(|config| config.sample_rate()));
    let channels = configs
        .iter()
        .map(SupportedStreamConfigRange::channels)
        .chain(default_config.map(|config| config.channels()))
        .max()
        .unwrap_or(0);
    let buffer_sizes = collect_buffer_sizes(&configs);

    Ok(Some(DeviceInfo {
        id: id.to_string(),
        name: name.to_string(),
        is_default,
        is_virtual: is_virtual_audio_name(name),
        sample_rates,
        channels,
        buffer_sizes,
    }))
}

const COMMON_BUFFER_SIZES: [u32; 6] = [64, 128, 256, 512, 1_024, 2_048];

fn collect_buffer_sizes(configs: &[SupportedStreamConfigRange]) -> Vec<u32> {
    let mut sizes = BTreeSet::new();
    for config in configs {
        if let SupportedBufferSize::Range { min, max } = config.buffer_size() {
            for size in COMMON_BUFFER_SIZES {
                if *min <= size && size <= *max {
                    sizes.insert(size);
                }
            }
            if *min > 0 {
                sizes.insert(*min);
            }
            if *max > 0 {
                sizes.insert(*max);
            }
        }
    }
    sizes.into_iter().collect()
}

/// Perangkat yang tidak mendukung arah ini atau sedang dilepas diabaikan;
/// `PermissionDenied` tetap digemakan agar UI bisa menampilkan pesan izin.
fn handle_config_error(error: cpal::Error) -> Result<Option<DeviceInfo>, cpal::Error> {
    if error.kind() == ErrorKind::PermissionDenied {
        Err(error)
    } else {
        Ok(None)
    }
}

fn collect_sample_rates(
    ranges: impl Iterator<Item = (u32, u32)>,
    default_rate: Option<u32>,
) -> Vec<u32> {
    let mut rates = BTreeSet::new();
    for (min, max) in ranges {
        for rate in COMMON_SAMPLE_RATES {
            if (min..=max).contains(&rate) {
                rates.insert(rate);
            }
        }
        rates.insert(min);
        rates.insert(max);
    }
    if let Some(rate) = default_rate {
        rates.insert(rate);
    }
    rates.into_iter().collect()
}

fn describe_error(error: &cpal::Error, context: &str) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "Izin akses perangkat audio ditolak. Berikan izin mikrofon kepada OpenMic Studio di pengaturan privasi sistem, lalu coba lagi.".to_string(),
        ErrorKind::HostUnavailable => "Layanan audio sistem tidak tersedia. Pastikan layanan audio berjalan, lalu coba lagi.".to_string(),
        _ => format!("Gagal {context}: {error}"),
    }
}

/// Memantau hot-plug setiap 2 detik di thread non-audio dan mengirim
/// `devices-changed` hanya saat snapshot perangkat berubah.
pub fn spawn_device_watcher(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("devices-watcher".to_string())
        .spawn(move || {
            let mut previous = enumerate_devices().ok();
            loop {
                std::thread::sleep(POLL_INTERVAL);
                let Ok(current) = enumerate_devices() else {
                    // Gagal sementara (mis. host sibuk): coba lagi tanpa emit.
                    continue;
                };
                if previous.as_ref() == Some(&current) {
                    continue;
                }
                // Jangan memperbarui `previous` bila event gagal terkirim, agar
                // perubahan dicoba lagi pada tick berikutnya.
                if app.emit(DEVICES_CHANGED_EVENT, &current).is_ok() {
                    previous = Some(current);
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("Gagal memulai pemantau perangkat audio: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_sample_rates_uses_common_rates_inside_range() {
        let rates = collect_sample_rates([(44_100, 48_000)].into_iter(), Some(48_000));
        assert_eq!(rates, vec![44_100, 48_000]);
    }

    #[test]
    fn collect_sample_rates_keeps_endpoints_and_default() {
        let rates = collect_sample_rates([(10_000, 20_000)].into_iter(), Some(12_345));
        assert_eq!(rates, vec![10_000, 11_025, 12_345, 16_000, 20_000]);
    }

    #[test]
    fn device_info_serializes_as_camel_case() {
        let info = DeviceInfo {
            id: "wasapi:mic-1".to_string(),
            name: "USB Mic".to_string(),
            is_default: true,
            is_virtual: false,
            sample_rates: vec![48_000],
            channels: 2,
            buffer_sizes: vec![128, 256, 512],
        };
        let value = serde_json::to_value(&info).expect("serialisasi DeviceInfo");
        assert_eq!(value["isDefault"], true);
        assert_eq!(value["isVirtual"], false);
        assert_eq!(value["sampleRates"][0], 48_000);
        assert_eq!(value["channels"], 2);
        assert_eq!(value["bufferSizes"][1], 256);
        assert!(value.get("is_default").is_none());
    }

    #[test]
    fn detects_virtual_audio_device_names() {
        assert!(is_virtual_audio_name(
            "CABLE Input (VB-Audio Virtual Cable)"
        ));
        assert!(is_virtual_audio_name("BlackHole 2ch"));
        assert!(is_virtual_audio_name("OpenMic_Studio_Virtual_Sink"));
        assert!(!is_virtual_audio_name("Speaker (Realtek(R) Audio)"));
    }

    #[test]
    fn permission_denied_error_has_clear_message() {
        let error = cpal::Error::new(ErrorKind::PermissionDenied);
        let message = describe_error(&error, "uji");
        assert!(message.contains("Izin akses perangkat audio ditolak"));
    }
}
