//! Engine input audio: membuka stream input di thread khusus (karena `Stream`
//! tidak selalu `Send`), mengonversi sampel ke mono, lalu mengirim level meter
//! ke UI ±30 FPS dari thread non-audio.
//!
//! Aturan callback audio: tidak ada alokasi heap, blocking lock, file I/O,
//! `println!`, atau emit event. Callback hanya menghitung statistik blok dengan
//! variabel di stack lalu menyimpannya ke atomik.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, SampleFormat, StreamConfig};
use tauri::{AppHandle, Emitter, State};

use super::meter::{MeterPayload, MeterProcessor, CLIP_THRESHOLD};

/// Event level meter dari backend ke UI.
pub const METER_EVENT: &str = "meter";

/// Interval emit meter (±30 FPS).
const METER_INTERVAL: Duration = Duration::from_millis(33);

/// Bila tidak ada callback audio baru selama ini, meter dianggap hening.
const STALE_TIMEOUT: Duration = Duration::from_millis(500);

/// Batas waktu menunggu stream selesai dibangun di thread audio.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(5);

/// Interval polling sinyal berhenti di thread pemilik stream.
const STOP_POLL: Duration = Duration::from_millis(100);

/// Konversi sampel PCM ke `f32` ternormalisasi.
pub trait SampleToF32: Copy {
    fn to_f32(self) -> f32;
}

impl SampleToF32 for f32 {
    fn to_f32(self) -> f32 {
        self
    }
}

impl SampleToF32 for i16 {
    fn to_f32(self) -> f32 {
        f32::from(self) / 32_768.0
    }
}

impl SampleToF32 for u16 {
    fn to_f32(self) -> f32 {
        (f32::from(self) - 32_768.0) / 32_768.0
    }
}

/// Downmix satu frame interleaved menjadi mono dengan merata-ratakan kanal.
///
/// Sampel non-finite (NaN/tak hingga) dianggap nol agar tidak merusak meter.
pub fn downmix_frame<T: SampleToF32>(frame: &[T]) -> f32 {
    if frame.is_empty() {
        return 0.0;
    }
    let sum: f32 = frame
        .iter()
        .map(|sample| {
            let value = sample.to_f32();
            if value.is_finite() {
                value
            } else {
                0.0
            }
        })
        .sum();
    sum / frame.len() as f32
}

/// Slot lock-free berisi statistik blok terakhir dari callback audio.
#[derive(Debug, Default)]
struct MeterSlot {
    peak_bits: AtomicU32,
    rms_bits: AtomicU32,
    clip: AtomicBool,
    seq: AtomicU64,
}

impl MeterSlot {
    /// Dipanggil dari callback audio: hanya store atomik, tanpa alokasi/lock.
    fn publish(&self, peak: f32, rms: f32, clipped: bool) {
        self.peak_bits.store(peak.to_bits(), Ordering::Relaxed);
        self.rms_bits.store(rms.to_bits(), Ordering::Relaxed);
        if clipped {
            self.clip.store(true, Ordering::Relaxed);
        }
        self.seq.fetch_add(1, Ordering::Release);
    }

    /// Dipanggil dari thread meter. `clipping` di-reset setelah dibaca agar
    /// puncak clipping tidak hilang di antara dua tick.
    fn read(&self) -> (u64, f32, f32, bool) {
        let seq = self.seq.load(Ordering::Acquire);
        let peak = f32::from_bits(self.peak_bits.load(Ordering::Relaxed));
        let rms = f32::from_bits(self.rms_bits.load(Ordering::Relaxed));
        let clipped = self.clip.swap(false, Ordering::Relaxed);
        (seq, peak, rms, clipped)
    }
}

/// Engine audio yang menyimpan satu stream input aktif.
#[derive(Default)]
pub struct AudioEngine {
    active: Mutex<Option<ActiveStream>>,
}

impl AudioEngine {
    /// Menghentikan stream aktif (bila ada) tanpa memulai yang baru.
    pub fn stop(&self) -> Result<(), String> {
        let active = self
            .active
            .lock()
            .map_err(|_| "Status engine audio tidak dapat diakses.".to_string())?
            .take();
        if let Some(active) = active {
            active.stop();
        }
        Ok(())
    }

    /// Menghentikan stream lama lalu memulai stream input untuk `device_id`.
    /// Stream dan thread meter hanya dibuat setelah stream lama berhenti.
    pub fn start(&self, device_id: &str, app: AppHandle) -> Result<(), String> {
        let mut guard = self
            .active
            .lock()
            .map_err(|_| "Status engine audio tidak dapat diakses.".to_string())?;
        if let Some(active) = guard.take() {
            active.stop();
        }
        let active = spawn_input_stream(device_id, app)?;
        *guard = Some(active);
        Ok(())
    }
}

/// Handle stream yang sedang berjalan beserta thread pemiliknya.
struct ActiveStream {
    running: Arc<AtomicBool>,
    stop_tx: mpsc::Sender<()>,
    stream_thread: Option<JoinHandle<()>>,
    meter_thread: Option<JoinHandle<()>>,
}

impl ActiveStream {
    fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        // Abaikan error kirim: thread bisa saja sudah keluar karena error stream.
        let _ = self.stop_tx.send(());
        if let Some(handle) = self.stream_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.meter_thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ActiveStream {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Membuka stream di thread khusus. `cpal::Stream` tidak pernah berpindah
/// thread: stream dibangun, dijalankan, dan di-drop di dalam thread yang sama.
fn spawn_input_stream(device_id: &str, app: AppHandle) -> Result<ActiveStream, String> {
    let running = Arc::new(AtomicBool::new(true));
    let slot = Arc::new(MeterSlot::default());
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);

    let thread_device_id = device_id.to_string();
    let thread_running = Arc::clone(&running);
    let thread_slot = Arc::clone(&slot);
    let stream_thread = thread::Builder::new()
        .name("audio-stream".to_string())
        .spawn(move || {
            let opened = open_input_stream(&thread_device_id, &thread_running, &thread_slot);
            match opened {
                Ok(stream) => {
                    if ready_tx.send(Ok(())).is_err() {
                        // Perintah start sudah dibatalkan; lepaskan stream.
                        return;
                    }
                    wait_for_stop(&thread_running, &stop_rx);
                    drop(stream);
                }
                Err(error) => {
                    thread_running.store(false, Ordering::SeqCst);
                    let _ = ready_tx.send(Err(error));
                }
            }
        })
        .map_err(|error| format!("Gagal memulai thread audio: {error}"))?;

    let startup = ready_rx.recv_timeout(STARTUP_TIMEOUT);
    match startup {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            let _ = stream_thread.join();
            return Err(error);
        }
        Err(_) => {
            running.store(false, Ordering::SeqCst);
            let _ = stop_tx.send(());
            let _ = stream_thread.join();
            return Err(
                "Waktu habis saat membuka stream input. Perangkat mungkin sedang dipakai aplikasi lain.".to_string(),
            );
        }
    }

    let meter_running = Arc::clone(&running);
    let meter_slot = Arc::clone(&slot);
    let meter_thread = match thread::Builder::new()
        .name("meter-emitter".to_string())
        .spawn(move || emit_meter(app, meter_slot, meter_running))
    {
        Ok(handle) => handle,
        Err(error) => {
            running.store(false, Ordering::SeqCst);
            let _ = stop_tx.send(());
            let _ = stream_thread.join();
            return Err(format!("Gagal memulai thread meter: {error}"));
        }
    };

    Ok(ActiveStream {
        running,
        stop_tx,
        stream_thread: Some(stream_thread),
        meter_thread: Some(meter_thread),
    })
}

fn wait_for_stop(running: &AtomicBool, stop_rx: &Receiver<()>) {
    while running.load(Ordering::SeqCst) {
        match stop_rx.recv_timeout(STOP_POLL) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn open_input_stream(
    device_id: &str,
    running: &Arc<AtomicBool>,
    slot: &Arc<MeterSlot>,
) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let id: cpal::DeviceId = device_id
        .parse()
        .map_err(|_| "ID perangkat input tidak valid.".to_string())?;
    let device = host
        .device_by_id(&id)
        .ok_or_else(|| "Perangkat input tidak ditemukan atau sudah terputus.".to_string())?;

    let supported = device
        .default_input_config()
        .map_err(|error| describe_stream_error(&error, "membaca konfigurasi input"))?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = usize::from(config.channels.max(1));

    let stream = match sample_format {
        SampleFormat::F32 => build_stream::<f32>(&device, &config, channels, slot, running),
        SampleFormat::I16 => build_stream::<i16>(&device, &config, channels, slot, running),
        SampleFormat::U16 => build_stream::<u16>(&device, &config, channels, slot, running),
        other => return Err(unsupported_sample_format(other)),
    }
    .map_err(|error| describe_stream_error(&error, "membuka stream input"))?;

    stream
        .play()
        .map_err(|error| describe_stream_error(&error, "memulai stream input"))?;
    Ok(stream)
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    slot: &Arc<MeterSlot>,
    running: &Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: cpal::SizedSample + SampleToF32,
{
    let slot = Arc::clone(slot);
    let error_running = Arc::clone(running);

    device.build_input_stream::<T, _, _>(
        *config,
        move |data: &[T], _info: &cpal::InputCallbackInfo| {
            let mut peak = 0.0f32;
            let mut sum_squares = 0.0f64;
            let mut frames = 0usize;
            let mut clipped = false;

            for frame in data.chunks_exact(channels) {
                for sample in frame {
                    let value = sample.to_f32();
                    if value.is_finite() {
                        let amplitude = value.abs();
                        if amplitude > peak {
                            peak = amplitude;
                        }
                        if amplitude >= CLIP_THRESHOLD {
                            clipped = true;
                        }
                    }
                }
                let mono = downmix_frame(frame);
                sum_squares += f64::from(mono) * f64::from(mono);
                frames += 1;
            }

            let rms = if frames > 0 {
                (sum_squares / frames as f64).sqrt() as f32
            } else {
                0.0
            };
            slot.publish(peak, rms, clipped);
        },
        move |error: cpal::Error| {
            // Callback error tidak boleh log/emit. Xrun bersifat sementara;
            // error lain (mis. perangkat dicabut) menghentikan stream.
            if error.kind() != ErrorKind::Xrun {
                error_running.store(false, Ordering::SeqCst);
            }
        },
        None,
    )
}

/// Mengirim event `meter` ±30 FPS selama stream aktif dan event hening terakhir
/// saat berhenti.
fn emit_meter(app: AppHandle, slot: Arc<MeterSlot>, running: Arc<AtomicBool>) {
    let mut processor = MeterProcessor::new();
    let mut last_seq = 0u64;
    let mut last_update = Instant::now();

    while running.load(Ordering::SeqCst) {
        let now = Instant::now();
        let (seq, peak, rms, clipped) = slot.read();
        if seq != last_seq {
            last_seq = seq;
            last_update = now;
        }
        let stale = now.duration_since(last_update) >= STALE_TIMEOUT;
        let (peak, rms, clipped) = if stale {
            (0.0, 0.0, false)
        } else {
            (peak, rms, clipped)
        };

        let payload = processor.update(peak, rms, clipped, now);
        let _ = app.emit(METER_EVENT, &payload);
        thread::sleep(METER_INTERVAL);
    }

    // Bersihkan meter di UI walau frontend belum sempat mereset state.
    let _ = app.emit(METER_EVENT, &MeterPayload::SILENT);
}

fn describe_stream_error(error: &cpal::Error, context: &str) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "Izin akses mikrofon ditolak. Berikan izin mikrofon kepada OpenMic Studio di pengaturan privasi sistem, lalu coba lagi.".to_string(),
        ErrorKind::DeviceNotAvailable => "Perangkat input tidak tersedia atau sudah terputus.".to_string(),
        ErrorKind::DeviceBusy => "Perangkat input sedang dipakai aplikasi lain. Tutup aplikasi tersebut lalu coba lagi.".to_string(),
        ErrorKind::HostUnavailable => "Layanan audio sistem tidak tersedia. Pastikan layanan audio berjalan, lalu coba lagi.".to_string(),
        ErrorKind::UnsupportedConfig => format!("Konfigurasi audio perangkat tidak didukung: {error}"),
        _ => format!("Gagal {context}: {error}"),
    }
}

fn unsupported_sample_format(format: SampleFormat) -> String {
    format!("Format sampel {format:?} tidak didukung. OpenMic Studio mendukung f32, i16, dan u16.")
}

/// Command Tauri: mulai menangkap input dari `device_id` dan kirim meter.
#[tauri::command]
pub async fn start_meter(
    engine: State<'_, AudioEngine>,
    app: AppHandle,
    device_id: String,
) -> Result<(), String> {
    engine.start(&device_id, app)
}

/// Command Tauri: hentikan stream input dan pengiriman meter.
#[tauri::command]
pub async fn stop_meter(engine: State<'_, AudioEngine>) -> Result<(), String> {
    engine.stop()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::meter::FLOOR_DB;

    #[test]
    fn converts_i16_to_normalized_f32() {
        assert_eq!(0i16.to_f32(), 0.0);
        assert!((i16::MAX.to_f32() - 0.999_969_5).abs() < 1e-6);
        assert_eq!(i16::MIN.to_f32(), -1.0);
    }

    #[test]
    fn converts_u16_to_normalized_f32() {
        assert_eq!(32_768u16.to_f32(), 0.0);
        assert_eq!(0u16.to_f32(), -1.0);
        assert!((u16::MAX.to_f32() - 0.999_969_5).abs() < 1e-6);
    }

    #[test]
    fn keeps_f32_samples() {
        assert_eq!(0.25f32.to_f32(), 0.25);
        assert_eq!((-0.75f32).to_f32(), -0.75);
    }

    #[test]
    fn downmix_frame_averages_channels() {
        assert_eq!(downmix_frame(&[1.0f32, 0.0]), 0.5);
        assert_eq!(downmix_frame(&[0.5f32]), 0.5);
        assert_eq!(downmix_frame(&[0i16, i16::MAX]), 0.499_984_74);
        assert_eq!(downmix_frame::<f32>(&[]), 0.0);
    }

    #[test]
    fn downmix_ignores_non_finite_samples() {
        assert_eq!(downmix_frame(&[f32::NAN, 1.0]), 0.5);
    }

    #[test]
    fn meter_slot_publishes_peak_rms_and_resets_clip() {
        let slot = MeterSlot::default();
        slot.publish(0.5, 0.25, true);
        let (seq, peak, rms, clipped) = slot.read();
        assert_eq!(seq, 1);
        assert_eq!(peak, 0.5);
        assert_eq!(rms, 0.25);
        assert!(clipped);

        // Clipping sudah dikonsumsi; pembacaan berikutnya tanpa clipping.
        slot.publish(0.0, 0.0, false);
        let (seq, peak, rms, clipped) = slot.read();
        assert_eq!(seq, 2);
        assert_eq!(peak, 0.0);
        assert_eq!(rms, 0.0);
        assert!(!clipped);
    }

    #[test]
    fn silent_payload_uses_floor() {
        let value = serde_json::to_value(MeterPayload::SILENT).expect("serialisasi payload hening");
        assert_eq!(value["peakDb"], FLOOR_DB);
        assert_eq!(value["rmsDb"], FLOOR_DB);
        assert_eq!(value["peakHoldDb"], FLOOR_DB);
        assert_eq!(value["clipping"], false);
    }
}
