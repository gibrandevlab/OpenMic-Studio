//! Export rekaman: resample, normalisasi LUFS (ebur128), batas true peak, dan
//! encoding WAV/MP3/FLAC. MP3/FLAC hanya tersedia bila FFmpeg terdeteksi dan
//! dipanggil dengan argumen terpisah (tanpa shell).

use std::fs::{self, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use ebur128::{EbuR128, Mode};
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};

use crate::dsp::stream_resampler::StreamResampler;
use crate::library::{recording_dir, resolve_recording};

/// Batas true peak yang diminta (dBTP).
pub const TRUE_PEAK_LIMIT_DB: f32 = -1.0;
/// Ceiling limiter internal (dBFS), sedikit di bawah batas untuk memberi ruang
/// antar-sampel saat true peak diukur dengan oversampling.
const LIMITER_CEILING_DB: f32 = -1.5;

/// Request export dari UI.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub file_name: String,
    pub format: String,
    pub sample_rate: u32,
    pub target_lufs: f32,
    pub bit_depth: u16,
}

/// Hasil export yang ditampilkan ke pengguna.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub file_path: String,
    pub file_name: String,
    pub lufs_before: f32,
    pub lufs_after: f32,
    pub true_peak_db: f32,
    pub target_lufs: f32,
    pub sample_rate: u32,
    pub format: String,
    pub peak_limited: bool,
    pub warning: Option<String>,
}

fn db_to_linear(db: f64) -> f64 {
    10.0f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    if linear > 0.0 {
        20.0 * linear.log10()
    } else {
        f64::NEG_INFINITY
    }
}

/// Membaca WAV menjadi mono f32 ternormalisasi beserta sample rate asalnya.
fn read_wav_mono(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut reader =
        WavReader::open(path).map_err(|error| format!("Gagal membaca berkas WAV: {error}"))?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels.max(1));
    let samples: Vec<f32> = match spec.sample_format {
        SampleFormat::Float => reader
            .samples::<f32>()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("Gagal membaca sampel WAV: {error}"))?,
        SampleFormat::Int => {
            if spec.bits_per_sample <= 16 {
                let scale = 32_768.0f32;
                reader
                    .samples::<i16>()
                    .map(|sample| {
                        sample
                            .map(|value| f32::from(value) / scale)
                            .map_err(|error| format!("Gagal membaca sampel WAV: {error}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                let scale = 2f32.powi(i32::from(spec.bits_per_sample).saturating_sub(1));
                reader
                    .samples::<i32>()
                    .map(|sample| {
                        sample
                            .map(|value| value as f32 / scale)
                            .map_err(|error| format!("Gagal membaca sampel WAV: {error}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?
            }
        }
    };
    let mono = if channels <= 1 {
        samples
    } else {
        samples
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };
    Ok((mono, spec.sample_rate))
}

fn resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate {
        return samples.to_vec();
    }
    StreamResampler::new(from_rate, to_rate).process(samples)
}

/// Mengukur loudness terintegrasi (LUFS) dan true peak (linear) sekaligus.
fn measure(samples: &[f32], rate: u32) -> Result<(f64, f64), String> {
    let mut meter = EbuR128::new(1, rate, Mode::I | Mode::TRUE_PEAK)
        .map_err(|error| format!("Gagal menyiapkan pengukur LUFS: {error}"))?;
    meter
        .add_frames_f32(samples)
        .map_err(|error| format!("Gagal mengukur LUFS: {error}"))?;
    let loudness = meter
        .loudness_global()
        .map_err(|error| format!("Gagal menghitung LUFS: {error}"))?;
    let true_peak = meter
        .true_peak(0)
        .map_err(|error| format!("Gagal menghitung true peak: {error}"))?;
    Ok((loudness, true_peak))
}

fn measure_lufs(samples: &[f32], rate: u32) -> Result<f64, String> {
    measure(samples, rate).map(|(loudness, _)| loudness)
}

/// Limiter offline attack instan dengan release 80 ms untuk menekan puncak.
fn apply_limiter(samples: &mut [f32], rate: u32, ceiling_db: f32) {
    let ceiling = db_to_linear(f64::from(ceiling_db)) as f32;
    let release_samples = f64::from(rate.max(1)) * 0.08;
    let release_coeff = (1.0 - (-1.0 / release_samples).exp()) as f32;
    let mut gain = 1.0f32;
    for sample in samples {
        let value = if sample.is_finite() { *sample } else { 0.0 };
        let peak = value.abs();
        let desired = if peak > ceiling && peak > 0.0 {
            ceiling / peak
        } else {
            1.0
        };
        if desired < gain {
            gain = desired;
        } else {
            gain += (desired - gain) * release_coeff;
        }
        *sample = value * gain;
    }
}

struct NormalizationOutcome {
    lufs_before: f64,
    lufs_after: f64,
    true_peak_db: f64,
    peak_limited: bool,
    warning: Option<String>,
}

fn write_wav_to(path: &Path, samples: &[f32], rate: u32, bit_depth: u16) -> Result<(), String> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: bit_depth,
        sample_format: SampleFormat::Int,
    };
    let mut writer =
        WavWriter::create(path, spec).map_err(|error| format!("Gagal membuat WAV: {error}"))?;
    for &sample in samples {
        let value = if sample.is_finite() { sample } else { 0.0 };
        match bit_depth {
            16 => {
                let scaled = (value.clamp(-1.0, 1.0) * 32_768.0)
                    .round()
                    .clamp(-32_768.0, 32_767.0) as i16;
                writer
                    .write_sample(scaled)
                    .map_err(|error| format!("Gagal menulis sampel WAV: {error}"))?;
            }
            24 => {
                let scaled = (value.clamp(-1.0, 1.0) * 8_388_608.0)
                    .round()
                    .clamp(-8_388_608.0, 8_388_607.0) as i32;
                writer
                    .write_sample(scaled)
                    .map_err(|error| format!("Gagal menulis sampel WAV: {error}"))?;
            }
            other => return Err(format!("Kedalaman bit {other} tidak didukung.")),
        }
    }
    writer
        .finalize()
        .map_err(|error| format!("Gagal memfinalisasi WAV: {error}"))
}

fn unique_export_path(dir: &Path, stem: &str, tag: &str, extension: &str) -> PathBuf {
    for attempt in 0..1_000u32 {
        let name = if attempt == 0 {
            format!("{stem}-{tag}.{extension}")
        } else {
            format!("{stem}-{tag}-{}.{extension}", attempt + 1)
        };
        let path = dir.join(name);
        if !path.exists() {
            return path;
        }
    }
    dir.join(format!("{stem}-{tag}-baru.{extension}"))
}

/// Menulis WAV ekspor baru tanpa menimpa berkas yang sudah ada.
fn write_unique_wav(
    dir: &Path,
    stem: &str,
    tag: &str,
    samples: &[f32],
    rate: u32,
    bit_depth: u16,
) -> Result<(PathBuf, String), String> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: bit_depth,
        sample_format: SampleFormat::Int,
    };
    for attempt in 0..1_000u32 {
        let file_name = if attempt == 0 {
            format!("{stem}-{tag}.wav")
        } else {
            format!("{stem}-{tag}-{}.wav", attempt + 1)
        };
        let path = dir.join(&file_name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => {
                let mut writer = WavWriter::new(BufWriter::new(file), spec)
                    .map_err(|error| format!("Gagal menulis header WAV: {error}"))?;
                for &sample in samples {
                    let value = if sample.is_finite() { sample } else { 0.0 };
                    match bit_depth {
                        16 => {
                            let scaled = (value.clamp(-1.0, 1.0) * 32_768.0)
                                .round()
                                .clamp(-32_768.0, 32_767.0)
                                as i16;
                            writer
                                .write_sample(scaled)
                                .map_err(|error| format!("Gagal menulis sampel WAV: {error}"))?;
                        }
                        24 => {
                            let scaled = (value.clamp(-1.0, 1.0) * 8_388_608.0)
                                .round()
                                .clamp(-8_388_608.0, 8_388_607.0)
                                as i32;
                            writer
                                .write_sample(scaled)
                                .map_err(|error| format!("Gagal menulis sampel WAV: {error}"))?;
                        }
                        other => return Err(format!("Kedalaman bit {other} tidak didukung.")),
                    }
                }
                writer
                    .finalize()
                    .map_err(|error| format!("Gagal memfinalisasi WAV: {error}"))?;
                return Ok((path, file_name));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Gagal membuat berkas ekspor: {error}")),
        }
    }
    Err("Gagal membuat nama berkas ekspor yang unik.".to_string())
}

fn validate_request(request: &ExportRequest) -> Result<String, String> {
    let format = request.format.trim().to_lowercase();
    if !matches!(format.as_str(), "wav" | "mp3" | "flac") {
        return Err("Format ekspor harus WAV, MP3, atau FLAC.".to_string());
    }
    if !(8_000..=192_000).contains(&request.sample_rate) {
        return Err("Sample rate ekspor tidak didukung.".to_string());
    }
    if !request.target_lufs.is_finite() || !(-30.0..=0.0).contains(&request.target_lufs) {
        return Err("Target LUFS harus antara -30 dan 0.".to_string());
    }
    if !matches!(request.bit_depth, 16 | 24) {
        return Err("Kedalaman bit harus 16 atau 24-bit.".to_string());
    }
    Ok(format)
}

fn target_tag(target: f32) -> String {
    if (target.fract()).abs() < 1e-6 {
        format!("{:.0}", target)
    } else {
        format!("{:.1}", target)
    }
}

/// Menjalankan FFmpeg dengan argumen terpisah untuk menghasilkan MP3/FLAC.
fn run_ffmpeg(
    temp_wav: &Path,
    output: &Path,
    format: &str,
    sample_rate: u32,
) -> Result<(), String> {
    let mut command = Command::new("ffmpeg");
    command.arg("-n").arg("-i").arg(temp_wav);
    command.arg("-ar").arg(sample_rate.to_string());
    match format {
        "mp3" => {
            command
                .arg("-codec:a")
                .arg("libmp3lame")
                .arg("-b:a")
                .arg("192k");
        }
        "flac" => {
            command.arg("-codec:a").arg("flac");
        }
        other => return Err(format!("Format {other} tidak didukung FFmpeg.")),
    }
    command.arg(output);
    let result = command
        .output()
        .map_err(|error| format!("Gagal menjalankan FFmpeg: {error}"))?;
    if !result.status.success() {
        let _ = fs::remove_file(output);
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(format!(
            "FFmpeg gagal mengonversi berkas: {}",
            stderr.trim().lines().last().unwrap_or("tanpa detail")
        ));
    }
    Ok(())
}

/// Deteksi FFmpeg di PATH dengan menjalankan `ffmpeg -version`.
pub fn detect_ffmpeg() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Implementasi export yang bisa dites dengan folder sementara.
pub fn export_recording_to(dir: &Path, request: &ExportRequest) -> Result<ExportResult, String> {
    let format = validate_request(request)?;
    let source = resolve_recording(dir, &request.file_name)?;
    let (source_samples, source_rate) = read_wav_mono(&source)?;
    let mut samples = resample(&source_samples, source_rate, request.sample_rate);
    let outcome = normalize_loudness(&mut samples, request.sample_rate, request.target_lufs)?;
    let stem = Path::new(&request.file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("rekaman")
        .to_string();
    let tag = format!(
        "{}-LUFS-{}Hz",
        target_tag(request.target_lufs),
        request.sample_rate
    );

    let (output_path, output_name) = match format.as_str() {
        "wav" => write_unique_wav(
            dir,
            &stem,
            &tag,
            &samples,
            request.sample_rate,
            request.bit_depth,
        )?,
        other => {
            if !detect_ffmpeg() {
                return Err(
                    "FFmpeg tidak terdeteksi di PATH. Export MP3/FLAC tidak tersedia; gunakan WAV."
                        .to_string(),
                );
            }
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let temp_path = std::env::temp_dir()
                .join(format!("openmic-export-{}-{nanos}.wav", std::process::id()));
            write_wav_to(&temp_path, &samples, request.sample_rate, 24)?;
            let output_path = unique_export_path(dir, &stem, &tag, other);
            let result = run_ffmpeg(&temp_path, &output_path, other, request.sample_rate);
            let _ = fs::remove_file(&temp_path);
            result?;
            let output_name = output_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("export")
                .to_string();
            (output_path, output_name)
        }
    };

    Ok(ExportResult {
        file_path: output_path.to_string_lossy().to_string(),
        file_name: output_name,
        lufs_before: outcome.lufs_before as f32,
        lufs_after: outcome.lufs_after as f32,
        true_peak_db: outcome.true_peak_db as f32,
        target_lufs: request.target_lufs,
        sample_rate: request.sample_rate,
        format,
        peak_limited: outcome.peak_limited,
        warning: outcome.warning,
    })
}

/// Command Tauri: export rekaman ke WAV/MP3/FLAC dengan normalisasi LUFS.
#[tauri::command]
pub fn export_recording(request: ExportRequest) -> Result<ExportResult, String> {
    let dir = recording_dir()?;
    export_recording_to(&dir, &request)
}

/// Command Tauri: apakah FFmpeg tersedia untuk MP3/FLAC.
#[tauri::command]
pub fn ffmpeg_available() -> bool {
    detect_ffmpeg()
}

/// Menormalisasi sampel ke `target_lufs` dengan batas true peak -1 dBTP.
fn normalize_loudness(
    samples: &mut [f32],
    rate: u32,
    target_lufs: f32,
) -> Result<NormalizationOutcome, String> {
    let (lufs_before, _) = measure(samples, rate)?;
    if !lufs_before.is_finite() {
        return Err("Sinyal terlalu pendek atau hening untuk diukur LUFS-nya.".to_string());
    }
    let original = samples.to_vec();
    let target = f64::from(target_lufs);
    let limit = f64::from(TRUE_PEAK_LIMIT_DB);
    let mut gain_db = target - lufs_before;
    let mut candidate = original.clone();
    let mut peak_limited = false;

    for iteration in 0..4 {
        let gain = db_to_linear(gain_db);
        candidate.clear();
        candidate.extend(original.iter().map(|sample| (*sample as f64 * gain) as f32));
        let (_, true_peak) = measure(&candidate, rate)?;
        let true_peak_db = linear_to_db(true_peak);
        if true_peak_db > limit {
            peak_limited = true;
            apply_limiter(&mut candidate, rate, LIMITER_CEILING_DB);
            let (_, true_peak_after) = measure(&candidate, rate)?;
            let true_peak_after_db = linear_to_db(true_peak_after);
            if true_peak_after_db > limit {
                // Masih melewati batas setelah limiter: turunkan gain keseluruhan
                // sedikit agar batas true peak terjamin.
                let scale = 10.0f64.powf((limit - 0.05 - true_peak_after_db) / 20.0) as f32;
                for sample in candidate.iter_mut() {
                    *sample *= scale;
                }
            }
        }
        let lufs = measure_lufs(&candidate, rate)?;
        if (lufs - target).abs() <= 0.5 || iteration == 3 {
            break;
        }
        gain_db += target - lufs;
    }

    let (mut lufs_after, true_peak) = measure(&candidate, rate)?;
    let mut true_peak_db = linear_to_db(true_peak);
    if true_peak_db > limit {
        // Jamin batas true peak dengan menurunkan gain keseluruhan.
        let scale = 10.0f64.powf((limit - true_peak_db) / 20.0) as f32;
        for sample in candidate.iter_mut() {
            *sample *= scale;
        }
        peak_limited = true;
        let (final_lufs, final_peak) = measure(&candidate, rate)?;
        lufs_after = final_lufs;
        true_peak_db = linear_to_db(final_peak);
    }
    let warning = if (lufs_after - target).abs() > 1.0 {
        Some(format!(
            "Batas true peak {:.0} dBTP membatasi normalisasi: LUFS terukur {:.1} (target {:.1}).",
            TRUE_PEAK_LIMIT_DB, lufs_after, target
        ))
    } else if true_peak_db > f64::from(TRUE_PEAK_LIMIT_DB) + 0.05 {
        Some(format!(
            "True peak terukur {:.2} dBTP melebihi batas {:.0} dBTP; gain diturunkan.",
            true_peak_db, TRUE_PEAK_LIMIT_DB
        ))
    } else {
        None
    };
    samples.copy_from_slice(&candidate);
    Ok(NormalizationOutcome {
        lufs_before,
        lufs_after,
        true_peak_db,
        peak_limited,
        warning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "openmic-export-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("buat dir test");
        dir
    }

    fn sine(frequency: f32, amplitude: f32, rate: u32, milliseconds: usize) -> Vec<f32> {
        let length = (rate as usize * milliseconds) / 1_000;
        (0..length)
            .map(|index| {
                let phase = 2.0 * std::f32::consts::PI * frequency * index as f32 / rate as f32;
                amplitude * phase.sin()
            })
            .collect()
    }

    #[test]
    fn normalize_sine_reaches_target_lufs() {
        let rate = 48_000;
        let mut samples = sine(1_000.0, 0.5, rate, 2_000);
        let outcome = normalize_loudness(&mut samples, rate, -16.0).expect("normalisasi");
        assert!(outcome.warning.is_none(), "warning: {:?}", outcome.warning);
        assert!(
            (outcome.lufs_after - (-16.0)).abs() <= 1.0,
            "LUFS akhir {} tidak dalam ±1 LU",
            outcome.lufs_after
        );
        let remeasured = measure_lufs(&samples, rate).expect("ukur ulang");
        assert!((remeasured - (-16.0)).abs() <= 1.0);
    }

    #[test]
    fn normalize_impulse_respects_true_peak_or_explains_limit() {
        let rate = 48_000;
        let mut samples = sine(1_000.0, 0.02, rate, 2_000);
        samples[rate as usize / 2] = 2.0;
        let outcome = normalize_loudness(&mut samples, rate, -14.0).expect("normalisasi");
        assert!(
            outcome.true_peak_db <= f64::from(TRUE_PEAK_LIMIT_DB) + 0.05,
            "true peak {} melebihi batas",
            outcome.true_peak_db
        );
        assert!(outcome.peak_limited);
        if (outcome.lufs_after - (-14.0)).abs() > 1.0 {
            assert!(outcome.warning.is_some(), "batas peak harus dijelaskan");
        }
    }

    #[test]
    fn export_wav_resamples_and_meets_target() {
        let dir = temp_dir("wav");
        let rate = 48_000;
        let source = dir.join("sumber.wav");
        let samples = sine(1_000.0, 0.4, rate, 2_000);
        write_wav_to(&source, &samples, rate, 16).expect("tulis sumber");
        let request = ExportRequest {
            file_name: "sumber.wav".to_string(),
            format: "wav".to_string(),
            sample_rate: 44_100,
            target_lufs: -16.0,
            bit_depth: 16,
        };
        let result = export_recording_to(&dir, &request).expect("export");
        assert!(result.warning.is_none(), "warning: {:?}", result.warning);
        assert!(
            (result.lufs_after - (-16.0)).abs() <= 1.0,
            "LUFS {}",
            result.lufs_after
        );
        let output = Path::new(&result.file_path);
        let reader = WavReader::open(output).expect("buka hasil");
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, 44_100);
        assert_eq!(reader.spec().bits_per_sample, 16);
        let duration_ms = u64::from(reader.duration()) * 1_000 / 44_100;
        assert!(
            (duration_ms as i64 - 2_000).abs() <= 2,
            "durasi {duration_ms} ms"
        );
        let (measured_samples, measured_rate) = read_wav_mono(output).expect("baca hasil");
        let measured = measure_lufs(&measured_samples, measured_rate).expect("ukur ulang");
        assert!(
            (measured - (-16.0)).abs() <= 1.0,
            "LUFS terukur ulang {measured}"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn export_rejects_invalid_request() {
        let dir = temp_dir("invalid");
        let request = ExportRequest {
            file_name: "tidak-ada.wav".to_string(),
            format: "wav".to_string(),
            sample_rate: 44_100,
            target_lufs: -16.0,
            bit_depth: 16,
        };
        assert!(export_recording_to(&dir, &request).is_err());
        let request = ExportRequest {
            file_name: "../keluar.wav".to_string(),
            format: "wav".to_string(),
            sample_rate: 44_100,
            target_lufs: -16.0,
            bit_depth: 16,
        };
        assert!(export_recording_to(&dir, &request).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
