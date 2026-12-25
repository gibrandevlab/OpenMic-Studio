//! Engine audio: stream input, gain/mute, monitor output, dan meter.
//!
//! Alur monitor: callback input (downmix mono + gain) menulis ke ring buffer
//! SPSC; callback output mengambil dari ring buffer, melakukan resampling
//! (termasuk kompensasi drift clock), menerapkan volume, lalu menulis ke
//! perangkat output. Underrun diisi senyap.
//!
//! Aturan callback audio: tidak ada alokasi heap, blocking lock, file I/O,
//! `println!`, atau emit event. Satu-satunya primitive sinkronisasi di callback
//! output adalah `Mutex::try_lock` non-blocking untuk mengambil consumer ring
//! buffer; thread kontrol hanya memegang lock tersebut setelah stream dihentikan
//! dan thread pemilik stream selesai di-join.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, SampleFormat, StreamConfig, SupportedBufferSize, SupportedStreamConfig,
};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use super::effects::{SharedEffects, SharedEq};
use super::meter::{MeterPayload, MeterProcessor, CLIP_THRESHOLD};
use crate::dsp::dynamics::{DynamicsChain, EffectsParams};
use crate::dsp::eq::EqParams;
use crate::dsp::gain::{
    clamp_gain_db, clamp_volume_percent, db_to_linear, percent_to_linear, SmoothedGain,
    DEFAULT_GAIN_DB, DEFAULT_MONITOR_VOLUME_PERCENT, SMOOTHING_TIME_MS,
};
use crate::dsp::processor::Processor;
use crate::dsp::resampler::MonitorResampler;
use crate::dsp::stream_resampler::{StreamResampler, MAX_OUTPUT_PER_INPUT};
use crate::recorder::{Recorder, RecorderCapture, RECORDER_RING_CAPACITY};
use crate::voice_changer::VoiceChangerManager;

/// Event level meter dari backend ke UI.
pub const METER_EVENT: &str = "meter";

/// Event status monitor (latensi antrean, underrun, error) dari backend ke UI.
pub const MONITOR_STATUS_EVENT: &str = "monitor-status";

/// Interval emit meter (±30 FPS).
const METER_INTERVAL: Duration = Duration::from_millis(33);

/// Interval emit status monitor.
const MONITOR_STATUS_INTERVAL: Duration = Duration::from_millis(500);

/// Bila tidak ada callback audio baru selama ini, meter dianggap hening.
const STALE_TIMEOUT: Duration = Duration::from_millis(500);

/// Batas waktu menunggu stream selesai dibangun di thread audio.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(5);

/// Interval polling sinyal berhenti di thread pemilik stream.
const STOP_POLL: Duration = Duration::from_millis(100);

/// Kapasitas ring buffer input→output dalam sampel input. Cukup untuk
/// menyerap jitter callback; target keterisian diatur resampler.
const RING_CAPACITY_SAMPLES: usize = 16_384;

/// Ukuran blok kerja stack di callback output (tanpa alokasi heap).
const OUTPUT_CHUNK_FRAMES: usize = 256;

/// Bila antrean melebihi `target * faktor` (mis. callback output sempat
/// tertunda atau drift di luar rentang kompensasi), sampel tertua dibuang agar
/// latensi kembali ke target dan tidak menumpuk.
const MAX_QUEUED_FACTOR: usize = 4;

/// Pesan error bila stream output berhenti karena error perangkat.
const MONITOR_FAILED_MESSAGE: &str =
    "Stream output berhenti. Periksa perangkat keluaran atau izin audio.";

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

/// Konversi `f32` ternormalisasi ke sampel PCM keluaran dengan clamping.
pub trait F32ToSample: Copy {
    fn from_f32(value: f32) -> Self;
}

impl F32ToSample for f32 {
    fn from_f32(value: f32) -> Self {
        if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

impl F32ToSample for i16 {
    fn from_f32(value: f32) -> Self {
        let finite = if value.is_finite() { value } else { 0.0 };
        let scaled = (finite.clamp(-1.0, 1.0) * 32_768.0).round();
        scaled.clamp(-32_768.0, 32_767.0) as i16
    }
}

impl F32ToSample for u16 {
    fn from_f32(value: f32) -> Self {
        let finite = if value.is_finite() { value } else { 0.0 };
        let scaled = (finite.clamp(-1.0, 1.0) * 32_768.0).round();
        (scaled.clamp(-32_768.0, 32_767.0) + 32_768.0) as u16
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

fn write_silence<T: F32ToSample>(data: &mut [T]) {
    let silence = T::from_f32(0.0);
    data.fill(silence);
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

/// Statistik monitor yang ditulis callback dan dibaca thread status.
#[derive(Debug, Default)]
struct MonitorMetrics {
    dropped_samples: AtomicU64,
    underrun_frames: AtomicU64,
    rendered_frames: AtomicU64,
    latency_bits: AtomicU32,
}

impl MonitorMetrics {
    fn reset(&self) {
        self.dropped_samples.store(0, Ordering::Relaxed);
        self.underrun_frames.store(0, Ordering::Relaxed);
        self.rendered_frames.store(0, Ordering::Relaxed);
        self.latency_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
    }

    fn add_dropped(&self, count: u64) {
        if count > 0 {
            self.dropped_samples.fetch_add(count, Ordering::Relaxed);
        }
    }

    fn add_underrun(&self, count: u64) {
        if count > 0 {
            self.underrun_frames.fetch_add(count, Ordering::Relaxed);
        }
    }

    fn add_rendered(&self, count: u64) {
        if count > 0 {
            self.rendered_frames.fetch_add(count, Ordering::Relaxed);
        }
    }

    fn set_latency_ms(&self, latency_ms: f32) {
        let value = if latency_ms.is_finite() && latency_ms >= 0.0 {
            latency_ms
        } else {
            0.0
        };
        self.latency_bits.store(value.to_bits(), Ordering::Relaxed);
    }

    fn latency_ms(&self) -> f32 {
        f32::from_bits(self.latency_bits.load(Ordering::Relaxed))
    }

    fn underrun_frames(&self) -> u64 {
        self.underrun_frames.load(Ordering::Relaxed)
    }

    fn dropped_samples(&self) -> u64 {
        self.dropped_samples.load(Ordering::Relaxed)
    }
}

/// Parameter runtime yang dibaca callback audio lewat atomik.
#[derive(Debug)]
struct SharedParams {
    gain_db_bits: AtomicU32,
    muted: AtomicBool,
    volume_percent_bits: AtomicU32,
    /// True hanya saat stream output monitor benar-benar aktif.
    gate: AtomicBool,
    /// True hanya saat stream output virtual mic benar-benar aktif.
    virtual_mic_gate: AtomicBool,
    effects: SharedEffects,
    eq: SharedEq,
}

impl Default for SharedParams {
    fn default() -> Self {
        Self {
            gain_db_bits: AtomicU32::new(DEFAULT_GAIN_DB.to_bits()),
            muted: AtomicBool::new(false),
            volume_percent_bits: AtomicU32::new(DEFAULT_MONITOR_VOLUME_PERCENT.to_bits()),
            gate: AtomicBool::new(false),
            virtual_mic_gate: AtomicBool::new(false),
            effects: SharedEffects::new(&EffectsParams::default()),
            eq: SharedEq::default(),
        }
    }
}

impl SharedParams {
    fn gain_db(&self) -> f32 {
        f32::from_bits(self.gain_db_bits.load(Ordering::Relaxed))
    }

    fn gain_linear(&self) -> f32 {
        db_to_linear(self.gain_db())
    }

    fn set_gain_db(&self, gain_db: f32) -> f32 {
        let clamped = clamp_gain_db(gain_db);
        self.gain_db_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
        clamped
    }

    fn muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    fn volume_percent(&self) -> f32 {
        f32::from_bits(self.volume_percent_bits.load(Ordering::Relaxed))
    }

    fn volume_linear(&self) -> f32 {
        percent_to_linear(self.volume_percent())
    }

    fn set_volume_percent(&self, percent: f32) -> f32 {
        let clamped = clamp_volume_percent(percent);
        self.volume_percent_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
        clamped
    }
}

/// Data status monitor yang dikirim ke UI lewat event `monitor-status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorStatus {
    pub active: bool,
    /// Latensi antrean ring buffer + sampel yang ditahan resampler, dalam ms.
    pub latency_ms: f32,
    pub underrun_frames: u64,
    pub dropped_samples: u64,
    pub input_sample_rate: u32,
    pub output_sample_rate: u32,
    pub error: Option<String>,
}

/// Ringkasan state audio saat ini.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioState {
    pub gain_db: f32,
    pub muted: bool,
    pub monitor_enabled: bool,
    pub monitor_device_id: Option<String>,
    pub monitor_volume_percent: f32,
    pub virtual_mic_enabled: bool,
    pub virtual_mic_device_id: Option<String>,
}

/// Engine audio yang menyimpan stream input dan monitor aktif.
pub struct AudioEngine {
    state: Mutex<EngineState>,
    recorder: Arc<Recorder>,
    voice_changer: Arc<VoiceChangerManager>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new(
            Arc::new(Recorder::new()),
            Arc::new(VoiceChangerManager::new()),
        )
    }
}

impl AudioEngine {
    /// Membuat engine dengan pengelola perekam dan voice changer bersama.
    pub fn new(recorder: Arc<Recorder>, voice_changer: Arc<VoiceChangerManager>) -> Self {
        Self {
            state: Mutex::new(EngineState::default()),
            recorder,
            voice_changer,
        }
    }

    fn lock_state(&self) -> Result<std::sync::MutexGuard<'_, EngineState>, String> {
        self.state
            .lock()
            .map_err(|_| "Status engine audio tidak dapat diakses.".to_string())
    }

    /// Menghentikan stream monitor dan input (bila ada), tanpa mematikan niat
    /// `monitor_enabled` agar monitor bisa dipulihkan saat input dimulai lagi.
    pub fn stop(&self) -> Result<(), String> {
        // Finalisasi rekaman sebelum stream input dihentikan (mis. mic dicabut
        // atau aplikasi keluar).
        let _ = self.recorder.stop();
        let mut state = self.lock_state()?;
        state.stop_monitor_stream();
        state.stop_virtual_mic_stream();
        if let Some(mut input) = state.input.take() {
            input.shutdown();
        }
        Ok(())
    }

    /// Menghentikan stream lama lalu memulai stream input untuk `device_id`.
    /// Bila monitor atau virtual mic sedang diinginkan, stream output ikut dipulihkan.
    pub fn start(&self, device_id: &str, app: AppHandle) -> Result<(), String> {
        let _ = self.recorder.stop();
        let mut state = self.lock_state()?;
        state.stop_monitor_stream();
        state.stop_virtual_mic_stream();
        if let Some(mut input) = state.input.take() {
            input.shutdown();
        }
        let input = spawn_input_stream(
            device_id,
            Arc::clone(&state.params),
            app.clone(),
            self.recorder.capture(),
            Arc::clone(&self.voice_changer),
        )?;
        state.input = Some(input);
        if state.monitor_enabled {
            if let Err(error) = state.start_monitor_stream(app.clone()) {
                state.monitor_enabled = false;
                return Err(error);
            }
        }
        if state.virtual_mic_enabled {
            if let Err(error) = state.start_virtual_mic_stream(app) {
                state.virtual_mic_enabled = false;
                return Err(error);
            }
        }
        Ok(())
    }

    /// Mengatur gain dalam dB (di-clamp ke -24..+24) dan mengembalikan nilai
    /// yang benar-benar dipakai.
    pub fn set_gain_db(&self, gain_db: f32) -> Result<f32, String> {
        let state = self.lock_state()?;
        Ok(state.params.set_gain_db(gain_db))
    }

    /// Mengatur mute; berlaku instan pada monitor (callback output memeriksa
    /// atomik ini dan langsung menulis senyap).
    pub fn set_muted(&self, muted: bool) -> Result<(), String> {
        let state = self.lock_state()?;
        state.params.set_muted(muted);
        Ok(())
    }

    /// Mengatur volume monitor 0–100% dan mengembalikan nilai yang dipakai.
    pub fn set_monitor_volume(&self, volume_percent: f32) -> Result<f32, String> {
        let state = self.lock_state()?;
        Ok(state.params.set_volume_percent(volume_percent))
    }

    /// Membaca parameter efek dinamis saat ini.
    pub fn effects(&self) -> Result<EffectsParams, String> {
        let state = self.lock_state()?;
        Ok(state.params.effects.snapshot())
    }

    /// Mengatur parameter efek dinamis; nilai di-clamp dan dikembalikan.
    pub fn set_effects(&self, params: EffectsParams) -> Result<EffectsParams, String> {
        let state = self.lock_state()?;
        Ok(state.params.effects.apply(&params))
    }

    /// Membaca parameter equalizer saat ini.
    pub fn eq(&self) -> Result<EqParams, String> {
        let state = self.lock_state()?;
        Ok(state.params.eq.snapshot())
    }

    /// Mengatur parameter equalizer; nilai di-clamp dan dikembalikan.
    pub fn set_eq(&self, params: EqParams) -> Result<EqParams, String> {
        let state = self.lock_state()?;
        Ok(state.params.eq.apply(&params))
    }

    /// Menyalakan/mematikan monitor. Menyalakan tanpa input yang aktif akan
    /// menyimpan niat dan stream output dibuat saat input tersedia.
    pub fn set_monitor_enabled(&self, enabled: bool, app: AppHandle) -> Result<(), String> {
        let mut state = self.lock_state()?;
        if enabled {
            state.monitor_enabled = true;
            if state.input.is_none() {
                return Ok(());
            }
            if let Some(monitor) = state.monitor.as_ref() {
                if monitor.is_running() {
                    state.params.gate.store(true, Ordering::SeqCst);
                    return Ok(());
                }
            }
            if let Err(error) = state.start_monitor_stream(app) {
                state.monitor_enabled = false;
                return Err(error);
            }
            Ok(())
        } else {
            state.monitor_enabled = false;
            state.stop_monitor_stream();
            Ok(())
        }
    }

    /// Memilih perangkat output monitor. Bila monitor sedang aktif, stream
    /// output lama dihentikan dan stream baru dibuat.
    pub fn set_monitor_device(&self, device_id: &str, app: AppHandle) -> Result<(), String> {
        let mut state = self.lock_state()?;
        let trimmed = device_id.trim();
        let next = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
        let unchanged = state.monitor_device_id == next;
        state.monitor_device_id = next;
        if !state.monitor_enabled || state.input.is_none() {
            return Ok(());
        }
        if unchanged {
            if let Some(monitor) = state.monitor.as_ref() {
                if monitor.is_running() {
                    return Ok(());
                }
            }
        }
        state.stop_monitor_stream();
        if let Err(error) = state.start_monitor_stream(app) {
            state.monitor_enabled = false;
            return Err(error);
        }
        Ok(())
    }

    /// Menyalakan/mematikan pengiriman ke Virtual Mic Output.
    pub fn set_virtual_mic_enabled(&self, enabled: bool, app: AppHandle) -> Result<(), String> {
        let mut state = self.lock_state()?;
        if enabled {
            state.virtual_mic_enabled = true;
            if state.input.is_none() {
                return Ok(());
            }
            if let Some(virt) = state.virtual_mic.as_ref() {
                if virt.is_running() {
                    state.params.virtual_mic_gate.store(true, Ordering::SeqCst);
                    return Ok(());
                }
            }
            if let Err(error) = state.start_virtual_mic_stream(app) {
                state.virtual_mic_enabled = false;
                return Err(error);
            }
            Ok(())
        } else {
            state.virtual_mic_enabled = false;
            state.stop_virtual_mic_stream();
            Ok(())
        }
    }

    /// Memilih perangkat output Virtual Mic.
    pub fn set_virtual_mic_device(&self, device_id: &str, app: AppHandle) -> Result<(), String> {
        let mut state = self.lock_state()?;
        let trimmed = device_id.trim();
        let next = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
        let unchanged = state.virtual_mic_device_id == next;
        state.virtual_mic_device_id = next;
        if !state.virtual_mic_enabled || state.input.is_none() {
            return Ok(());
        }
        if unchanged {
            if let Some(virt) = state.virtual_mic.as_ref() {
                if virt.is_running() {
                    return Ok(());
                }
            }
        }
        state.stop_virtual_mic_stream();
        if let Err(error) = state.start_virtual_mic_stream(app) {
            state.virtual_mic_enabled = false;
            return Err(error);
        }
        Ok(())
    }

    /// Ringkasan state audio untuk sinkronisasi/debug.
    pub fn audio_state(&self) -> Result<AudioState, String> {
        let state = self.lock_state()?;
        Ok(AudioState {
            gain_db: state.params.gain_db(),
            muted: state.params.muted(),
            monitor_enabled: state.monitor_enabled,
            monitor_device_id: state.monitor_device_id.clone(),
            monitor_volume_percent: state.params.volume_percent(),
            virtual_mic_enabled: state.virtual_mic_enabled,
            virtual_mic_device_id: state.virtual_mic_device_id.clone(),
        })
    }
}

struct EngineState {
    params: Arc<SharedParams>,
    input: Option<ActiveInput>,
    monitor: Option<ActiveMonitor>,
    monitor_enabled: bool,
    monitor_device_id: Option<String>,
    virtual_mic: Option<ActiveMonitor>,
    virtual_mic_enabled: bool,
    virtual_mic_device_id: Option<String>,
}

impl Default for EngineState {
    fn default() -> Self {
        Self {
            params: Arc::new(SharedParams::default()),
            input: None,
            monitor: None,
            monitor_enabled: false,
            monitor_device_id: None,
            virtual_mic: None,
            virtual_mic_enabled: false,
            virtual_mic_device_id: None,
        }
    }
}

impl EngineState {
    /// Menghentikan stream output monitor dan mengembalikan consumer ring
    /// buffer ke stream input agar bisa dipakai lagi.
    fn stop_monitor_stream(&mut self) {
        self.params.gate.store(false, Ordering::SeqCst);
        if let Some(mut monitor) = self.monitor.take() {
            if let Some(consumer) = monitor.shutdown() {
                self.return_consumer(consumer);
            }
        }
    }

    fn return_consumer(&self, consumer: HeapCons<f32>) {
        if let Some(input) = self.input.as_ref() {
            if let Ok(mut slot) = input.consumer_slot.lock() {
                *slot = Some(consumer);
            }
        }
    }

    fn stop_virtual_mic_stream(&mut self) {
        self.params.virtual_mic_gate.store(false, Ordering::SeqCst);
        if let Some(mut virt) = self.virtual_mic.take() {
            if let Some(consumer) = virt.shutdown() {
                self.return_virtual_consumer(consumer);
            }
        }
    }

    fn return_virtual_consumer(&self, consumer: HeapCons<f32>) {
        if let Some(input) = self.input.as_ref() {
            if let Ok(mut slot) = input.virtual_consumer_slot.lock() {
                *slot = Some(consumer);
            }
        }
    }

    /// Membuat stream output monitor untuk perangkat yang dipilih (atau
    /// default sistem) memakai consumer dari stream input aktif.
    fn start_monitor_stream(&mut self, app: AppHandle) -> Result<(), String> {
        self.stop_monitor_stream();
        let Some(input) = self.input.as_ref() else {
            return Err("Input belum aktif. Pilih mikrofon lalu coba lagi.".to_string());
        };
        let input_rate = input.sample_rate;
        let metrics = Arc::clone(&input.metrics);
        let input_slot = Arc::clone(&input.consumer_slot);
        let consumer = {
            let mut slot = input_slot
                .lock()
                .map_err(|_| "Buffer monitor tidak dapat diakses.".to_string())?;
            slot.take()
                .ok_or_else(|| "Buffer monitor sedang tidak tersedia.".to_string())?
        };

        // Consumer ditempatkan di slot yang sama dengan yang dipegang callback
        // output. Bila pembukaan stream gagal, consumer masih di slot dan
        // dikembalikan ke stream input.
        let consumer_slot = Arc::new(Mutex::new(Some(consumer)));
        if let Ok(mut slot) = consumer_slot.lock() {
            if let Some(consumer) = slot.as_mut() {
                consumer.clear();
            }
        }
        metrics.reset();

        let device_id = self.monitor_device_id.clone();
        let spawned = spawn_monitor(
            device_id.as_deref(),
            input_rate,
            Arc::clone(&consumer_slot),
            Arc::clone(&self.params),
            Arc::clone(&metrics),
            app,
            OutputRole::Monitor,
        );
        match spawned {
            Ok(monitor) => {
                self.monitor = Some(monitor);
                self.params.gate.store(true, Ordering::SeqCst);
                Ok(())
            }
            Err(error) => {
                if let Some(consumer) = consumer_slot.lock().ok().and_then(|mut slot| slot.take()) {
                    if let Ok(mut slot) = input_slot.lock() {
                        *slot = Some(consumer);
                    }
                }
                Err(error)
            }
        }
    }

    /// Membuat stream output virtual mic untuk perangkat kabel virtual yang dipilih.
    fn start_virtual_mic_stream(&mut self, app: AppHandle) -> Result<(), String> {
        self.stop_virtual_mic_stream();
        let Some(input) = self.input.as_ref() else {
            return Err("Input belum aktif. Pilih mikrofon lalu coba lagi.".to_string());
        };
        let Some(device_id) = self.virtual_mic_device_id.clone() else {
            return Err("Pilih perangkat output virtual mic terlebih dahulu.".to_string());
        };
        let input_rate = input.sample_rate;
        let metrics = Arc::clone(&input.virtual_metrics);
        let input_slot = Arc::clone(&input.virtual_consumer_slot);
        let consumer = {
            let mut slot = input_slot
                .lock()
                .map_err(|_| "Buffer virtual mic tidak dapat diakses.".to_string())?;
            slot.take()
                .ok_or_else(|| "Buffer virtual mic sedang tidak tersedia.".to_string())?
        };

        let consumer_slot = Arc::new(Mutex::new(Some(consumer)));
        if let Ok(mut slot) = consumer_slot.lock() {
            if let Some(consumer) = slot.as_mut() {
                consumer.clear();
            }
        }
        metrics.reset();

        let spawned = spawn_monitor(
            Some(device_id.as_str()),
            input_rate,
            Arc::clone(&consumer_slot),
            Arc::clone(&self.params),
            Arc::clone(&metrics),
            app,
            OutputRole::VirtualMic,
        );
        match spawned {
            Ok(virt) => {
                self.virtual_mic = Some(virt);
                self.params.virtual_mic_gate.store(true, Ordering::SeqCst);
                Ok(())
            }
            Err(error) => {
                if let Some(consumer) = consumer_slot.lock().ok().and_then(|mut slot| slot.take()) {
                    if let Ok(mut slot) = input_slot.lock() {
                        *slot = Some(consumer);
                    }
                }
                Err(error)
            }
        }
    }
}

/// Handle stream input yang sedang berjalan beserta thread pemiliknya.
struct ActiveInput {
    running: Arc<AtomicBool>,
    stop_tx: mpsc::Sender<()>,
    stream_thread: Option<JoinHandle<()>>,
    meter_thread: Option<JoinHandle<()>>,
    sample_rate: u32,
    metrics: Arc<MonitorMetrics>,
    consumer_slot: Arc<Mutex<Option<HeapCons<f32>>>>,
    virtual_metrics: Arc<MonitorMetrics>,
    virtual_consumer_slot: Arc<Mutex<Option<HeapCons<f32>>>>,
}

impl ActiveInput {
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

impl Drop for ActiveInput {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Handle stream output monitor yang sedang berjalan.
struct ActiveMonitor {
    running: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    stop_tx: mpsc::Sender<()>,
    stream_thread: Option<JoinHandle<()>>,
    status_thread: Option<JoinHandle<()>>,
    consumer_slot: Arc<Mutex<Option<HeapCons<f32>>>>,
}

impl ActiveMonitor {
    fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst) && !self.failed.load(Ordering::SeqCst)
    }

    /// Menghentikan thread stream dan status, lalu mengambil kembali consumer
    /// ring buffer dari slot (aman karena callback sudah tidak berjalan).
    fn shutdown(&mut self) -> Option<HeapCons<f32>> {
        self.running.store(false, Ordering::SeqCst);
        let _ = self.stop_tx.send(());
        if let Some(handle) = self.stream_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.status_thread.take() {
            let _ = handle.join();
        }
        self.consumer_slot
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }
}

impl Drop for ActiveMonitor {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

/// Membuka stream input di thread khusus. `cpal::Stream` tidak pernah berpindah
/// thread: stream dibangun, dijalankan, dan di-drop di dalam thread yang sama.
fn spawn_input_stream(
    device_id: &str,
    params: Arc<SharedParams>,
    app: AppHandle,
    recorder: Arc<RecorderCapture>,
    voice_changer: Arc<VoiceChangerManager>,
) -> Result<ActiveInput, String> {
    let running = Arc::new(AtomicBool::new(true));
    let slot = Arc::new(MeterSlot::default());
    let metrics = Arc::new(MonitorMetrics::default());
    let consumer_slot = Arc::new(Mutex::new(None));
    let virtual_metrics = Arc::new(MonitorMetrics::default());
    let virtual_consumer_slot = Arc::new(Mutex::new(None));
    let (producer, consumer) = HeapRb::<f32>::new(RING_CAPACITY_SAMPLES).split();
    let (virt_producer, virt_consumer) = HeapRb::<f32>::new(RING_CAPACITY_SAMPLES).split();
    let (rec_producer, rec_consumer) = HeapRb::<f32>::new(RECORDER_RING_CAPACITY).split();
    if let Ok(mut guard) = consumer_slot.lock() {
        *guard = Some(consumer);
    }
    if let Ok(mut guard) = virtual_consumer_slot.lock() {
        *guard = Some(virt_consumer);
    }
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, String>>(1);

    let thread_device_id = device_id.to_string();
    let thread_running = Arc::clone(&running);
    let thread_slot = Arc::clone(&slot);
    let thread_params = Arc::clone(&params);
    let thread_metrics = Arc::clone(&metrics);
    let thread_recorder = Arc::clone(&recorder);
    let thread_voice_changer = Arc::clone(&voice_changer);
    let stream_thread = thread::Builder::new()
        .name("audio-stream".to_string())
        .spawn(move || {
            let opened = open_input_stream(
                &thread_device_id,
                &thread_running,
                &thread_slot,
                producer,
                virt_producer,
                rec_producer,
                &thread_params,
                &thread_metrics,
                &thread_recorder,
                &thread_voice_changer,
            );
            match opened {
                Ok((stream, sample_rate)) => {
                    if ready_tx.send(Ok(sample_rate)).is_err() {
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
    let sample_rate = match startup {
        Ok(Ok(sample_rate)) => sample_rate,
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
    };
    recorder.set_consumer(rec_consumer);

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

    Ok(ActiveInput {
        running,
        stop_tx,
        stream_thread: Some(stream_thread),
        meter_thread: Some(meter_thread),
        sample_rate,
        metrics,
        consumer_slot,
        virtual_metrics,
        virtual_consumer_slot,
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

#[allow(clippy::too_many_arguments)]
fn open_input_stream(
    device_id: &str,
    running: &Arc<AtomicBool>,
    slot: &Arc<MeterSlot>,
    producer: HeapProd<f32>,
    virt_producer: HeapProd<f32>,
    rec_producer: HeapProd<f32>,
    params: &Arc<SharedParams>,
    metrics: &Arc<MonitorMetrics>,
    recorder: &Arc<RecorderCapture>,
    voice_changer: &Arc<VoiceChangerManager>,
) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let id: cpal::DeviceId = device_id
        .parse()
        .map_err(|_| "ID perangkat input tidak valid.".to_string())?;
    let device = host
        .device_by_id(&id)
        .ok_or_else(|| "Perangkat input tidak ditemukan atau sudah terputus.".to_string())?;

    let default_supported = device
        .default_input_config()
        .map_err(|error| describe_stream_error(&error, "membaca konfigurasi input"))?;
    let app_config = crate::config::load_app_config().0;
    let supported = select_input_config(&device, default_supported, app_config.sample_rate);
    let fixed_buffer = if app_config.buffer_size > 0 {
        match supported.buffer_size() {
            SupportedBufferSize::Range { min, max }
                if *min <= app_config.buffer_size && app_config.buffer_size <= *max =>
            {
                Some(app_config.buffer_size)
            }
            _ => None,
        }
    } else {
        None
    };
    let sample_format = supported.sample_format();
    let mut config: StreamConfig = supported.into();
    config.buffer_size = fixed_buffer
        .map(BufferSize::Fixed)
        .unwrap_or(BufferSize::Default);
    let sample_rate = config.sample_rate.max(1);
    let channels = usize::from(config.channels.max(1));

    let stream = match sample_format {
        SampleFormat::F32 => build_input_stream::<f32>(
            &device,
            &config,
            channels,
            sample_rate,
            slot,
            running,
            producer,
            virt_producer,
            rec_producer,
            params,
            metrics,
            recorder,
            voice_changer,
        ),
        SampleFormat::I16 => build_input_stream::<i16>(
            &device,
            &config,
            channels,
            sample_rate,
            slot,
            running,
            producer,
            virt_producer,
            rec_producer,
            params,
            metrics,
            recorder,
            voice_changer,
        ),
        SampleFormat::U16 => build_input_stream::<u16>(
            &device,
            &config,
            channels,
            sample_rate,
            slot,
            running,
            producer,
            virt_producer,
            rec_producer,
            params,
            metrics,
            recorder,
            voice_changer,
        ),
        other => return Err(unsupported_sample_format(other)),
    }
    .map_err(|error| describe_stream_error(&error, "membuka stream input"))?;

    stream
        .play()
        .map_err(|error| describe_stream_error(&error, "memulai stream input"))?;
    Ok((stream, sample_rate))
}

/// Memilih konfigurasi input dengan sample rate yang diinginkan bila didukung;
/// jika tidak, memakai konfigurasi default perangkat.
fn select_input_config(
    device: &cpal::Device,
    default: SupportedStreamConfig,
    desired_rate: u32,
) -> SupportedStreamConfig {
    if default.sample_rate() == desired_rate {
        return default;
    }
    let Ok(configs) = device.supported_input_configs() else {
        return default;
    };
    let mut fallback = None;
    for range in configs {
        if !range.contains_rate(desired_rate) {
            continue;
        }
        let Some(candidate) = range.try_with_sample_rate(desired_rate) else {
            continue;
        };
        if range.sample_format() == default.sample_format()
            && range.channels() == default.channels()
        {
            return candidate;
        }
        if fallback.is_none() {
            fallback = Some(candidate);
        }
    }
    fallback.unwrap_or(default)
}

#[allow(clippy::too_many_arguments)]
fn build_input_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    sample_rate: u32,
    slot: &Arc<MeterSlot>,
    running: &Arc<AtomicBool>,
    mut producer: HeapProd<f32>,
    mut virt_producer: HeapProd<f32>,
    mut rec_producer: HeapProd<f32>,
    params: &Arc<SharedParams>,
    metrics: &Arc<MonitorMetrics>,
    recorder: &Arc<RecorderCapture>,
    voice_changer: &Arc<VoiceChangerManager>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: cpal::SizedSample + SampleToF32,
{
    let slot = Arc::clone(slot);
    let error_running = Arc::clone(running);
    let params = Arc::clone(params);
    let metrics = Arc::clone(metrics);
    let recorder = Arc::clone(recorder);
    let mut gain = SmoothedGain::new(params.gain_linear(), sample_rate, SMOOTHING_TIME_MS);
    let mut chain = DynamicsChain::new(sample_rate);
    let mut rec_resampler_44 = StreamResampler::new(sample_rate, 44_100);
    let mut rec_resampler_48 = StreamResampler::new(sample_rate, 48_000);
    let mut last_rec_session = recorder.session_id();
    let mut was_processing = false;
    let vc_in_rb = HeapRb::<f32>::new(RING_CAPACITY_SAMPLES * 4);
    let (mut vc_in_prod, mut vc_in_cons) = vc_in_rb.split();
    let vc_out_rb = HeapRb::<f32>::new(RING_CAPACITY_SAMPLES * 4);
    let (mut vc_out_prod, mut vc_out_cons) = vc_out_rb.split();
    let vc_flag = voice_changer.enabled_flag();
    let vc_worker_flag = Arc::clone(&vc_flag);
    let vc_worker_running = Arc::clone(running);
    let vc_worker_mgr = Arc::clone(voice_changer);
    let _vc_worker = thread::Builder::new()
        .name("openmic-vc-worker".into())
        .spawn(move || {
            let chunk_size = (sample_rate as usize / 2).max(8_192);
            let mut buf = Vec::with_capacity(chunk_size);
            while vc_worker_running.load(Ordering::Relaxed) {
                while buf.len() < chunk_size {
                    if let Some(s) = vc_in_cons.try_pop() {
                        buf.push(s);
                    } else {
                        break;
                    }
                }
                if buf.len() >= chunk_size && vc_worker_flag.load(Ordering::Relaxed) {
                    if let Ok(converted) = vc_worker_mgr.process_chunk(&buf, sample_rate) {
                        for s in converted {
                            let _ = vc_out_prod.try_push(s);
                        }
                    }
                    buf.clear();
                } else {
                    if !vc_worker_flag.load(Ordering::Relaxed) {
                        buf.clear();
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
        });

    device.build_input_stream::<T, _, _>(
        *config,
        move |data: &[T], _info: &cpal::InputCallbackInfo| {
            let mut peak = 0.0f32;
            let mut sum_squares = 0.0f64;
            let mut frames = 0usize;
            let mut clipped = false;
            let monitor_enabled = params.gate.load(Ordering::Relaxed);
            let virtual_enabled = params.virtual_mic_gate.load(Ordering::Relaxed);
            let muted = params.muted();
            let monitoring = monitor_enabled && !muted;
            let virtual_sending = virtual_enabled && !muted;
            let recording = recorder.is_capturing();
            let source_processed = recorder.is_source_processed();
            let need_processing =
                !muted && (monitor_enabled || virtual_enabled || (recording && source_processed));
            if need_processing {
                gain.set_target(params.gain_linear());
                if !was_processing {
                    chain.reset();
                }
                chain.set_params(&params.effects.snapshot());
                chain.set_eq(&params.eq.snapshot());
            }
            let session = recorder.session_id();
            if session != last_rec_session {
                last_rec_session = session;
                rec_resampler_44.reset();
                rec_resampler_48.reset();
            }
            let rec_target = recorder.target_rate();
            let mut dropped = 0u64;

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
                let mut processed = 0.0f32;
                if need_processing {
                    processed = mono * gain.next_sample();
                    chain.process(std::slice::from_mut(&mut processed));
                }
                let out_sample = if need_processing && vc_flag.load(Ordering::Relaxed) {
                    let _ = vc_in_prod.try_push(processed);
                    vc_out_cons.try_pop().unwrap_or(0.0)
                } else {
                    processed
                };
                if monitoring && producer.try_push(out_sample).is_err() {
                    dropped += 1;
                }
                if virtual_sending {
                    let _ = virt_producer.try_push(out_sample);
                }
                if recording {
                    // Mute membungkam rekaman juga; sumber raw = sebelum gain.
                    let value = if muted {
                        0.0
                    } else if source_processed {
                        processed
                    } else {
                        mono
                    };
                    let resampler = if rec_target == 44_100 {
                        &mut rec_resampler_44
                    } else {
                        &mut rec_resampler_48
                    };
                    let mut rec_out = [0.0f32; MAX_OUTPUT_PER_INPUT];
                    let count = resampler.push(value, &mut rec_out);
                    for sample in &rec_out[..count] {
                        if rec_producer.try_push(*sample).is_err() {
                            recorder.add_dropped(1);
                        }
                    }
                }
            }
            was_processing = need_processing;

            if dropped > 0 {
                metrics.add_dropped(dropped);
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

/// Membuka stream output monitor di thread khusus dan mengembalikan handle
/// setelah stream berhasil berjalan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputRole {
    Monitor,
    VirtualMic,
}

#[allow(clippy::too_many_arguments)]
fn spawn_monitor(
    device_id: Option<&str>,
    input_rate: u32,
    consumer_slot: Arc<Mutex<Option<HeapCons<f32>>>>,
    params: Arc<SharedParams>,
    metrics: Arc<MonitorMetrics>,
    app: AppHandle,
    role: OutputRole,
) -> Result<ActiveMonitor, String> {
    let running = Arc::new(AtomicBool::new(true));
    let failed = Arc::new(AtomicBool::new(false));
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, String>>(1);

    let thread_device_id = device_id.map(str::to_string);
    let thread_running = Arc::clone(&running);
    let thread_failed = Arc::clone(&failed);
    let thread_slot = Arc::clone(&consumer_slot);
    let thread_params = Arc::clone(&params);
    let thread_metrics = Arc::clone(&metrics);
    let thread_name = match role {
        OutputRole::Monitor => "monitor-output",
        OutputRole::VirtualMic => "virtual-mic-output",
    };
    let stream_thread = thread::Builder::new()
        .name(thread_name.to_string())
        .spawn(move || {
            let opened = open_output_stream(
                thread_device_id.as_deref(),
                input_rate,
                &thread_running,
                &thread_failed,
                &thread_slot,
                &thread_params,
                &thread_metrics,
                role,
            );
            match opened {
                Ok((stream, output_rate)) => {
                    if ready_tx.send(Ok(output_rate)).is_err() {
                        return;
                    }
                    wait_for_stop(&thread_running, &stop_rx);
                    drop(stream);
                    if thread_failed.load(Ordering::SeqCst) {
                        match role {
                            OutputRole::Monitor => {
                                thread_params.gate.store(false, Ordering::SeqCst)
                            }
                            OutputRole::VirtualMic => thread_params
                                .virtual_mic_gate
                                .store(false, Ordering::SeqCst),
                        }
                    }
                }
                Err(error) => {
                    thread_running.store(false, Ordering::SeqCst);
                    let _ = ready_tx.send(Err(error));
                }
            }
        })
        .map_err(|error| format!("Gagal memulai thread output: {error}"))?;

    let output_rate = match ready_rx.recv_timeout(STARTUP_TIMEOUT) {
        Ok(Ok(output_rate)) => output_rate,
        Ok(Err(error)) => {
            let _ = stream_thread.join();
            return Err(error);
        }
        Err(_) => {
            running.store(false, Ordering::SeqCst);
            let _ = stop_tx.send(());
            let _ = stream_thread.join();
            return Err(
                "Waktu habis saat membuka stream output. Perangkat mungkin sedang dipakai aplikasi lain.".to_string(),
            );
        }
    };

    let status_thread = if role == OutputRole::Monitor {
        let status_running = Arc::clone(&running);
        let status_failed = Arc::clone(&failed);
        let status_metrics = Arc::clone(&metrics);
        let status_app = app;
        match thread::Builder::new()
            .name("monitor-status".to_string())
            .spawn(move || {
                emit_monitor_status(
                    status_app,
                    status_metrics,
                    status_running,
                    status_failed,
                    input_rate,
                    output_rate,
                )
            }) {
            Ok(handle) => Some(handle),
            Err(error) => {
                running.store(false, Ordering::SeqCst);
                let _ = stop_tx.send(());
                let _ = stream_thread.join();
                return Err(format!("Gagal memulai thread status monitor: {error}"));
            }
        }
    } else {
        None
    };

    Ok(ActiveMonitor {
        running,
        failed,
        stop_tx,
        stream_thread: Some(stream_thread),
        status_thread,
        consumer_slot,
    })
}

#[allow(clippy::too_many_arguments)]
fn open_output_stream(
    device_id: Option<&str>,
    input_rate: u32,
    running: &Arc<AtomicBool>,
    failed: &Arc<AtomicBool>,
    consumer_slot: &Arc<Mutex<Option<HeapCons<f32>>>>,
    params: &Arc<SharedParams>,
    metrics: &Arc<MonitorMetrics>,
    role: OutputRole,
) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let device = match device_id.map(str::trim).filter(|id| !id.is_empty()) {
        Some(raw) => {
            let id: cpal::DeviceId = raw
                .parse()
                .map_err(|_| "ID perangkat output tidak valid.".to_string())?;
            host.device_by_id(&id).ok_or_else(|| {
                "Perangkat output tidak ditemukan atau sudah terputus.".to_string()
            })?
        }
        None => host
            .default_output_device()
            .ok_or_else(|| "Tidak ada perangkat output default.".to_string())?,
    };

    let supported = device
        .default_output_config()
        .map_err(|error| describe_output_error(&error, "membaca konfigurasi output"))?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let output_rate = config.sample_rate.max(1);
    let channels = usize::from(config.channels.max(1));

    let stream = match sample_format {
        SampleFormat::F32 => build_output_stream::<f32>(
            &device,
            &config,
            channels,
            output_rate,
            input_rate,
            running,
            failed,
            consumer_slot,
            params,
            metrics,
            role,
        ),
        SampleFormat::I16 => build_output_stream::<i16>(
            &device,
            &config,
            channels,
            output_rate,
            input_rate,
            running,
            failed,
            consumer_slot,
            params,
            metrics,
            role,
        ),
        SampleFormat::U16 => build_output_stream::<u16>(
            &device,
            &config,
            channels,
            output_rate,
            input_rate,
            running,
            failed,
            consumer_slot,
            params,
            metrics,
            role,
        ),
        other => return Err(unsupported_output_sample_format(other)),
    }
    .map_err(|error| describe_output_error(&error, "membuka stream output"))?;

    stream
        .play()
        .map_err(|error| describe_output_error(&error, "memulai stream output"))?;
    Ok((stream, output_rate))
}

#[allow(clippy::too_many_arguments)]
fn build_output_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    output_rate: u32,
    input_rate: u32,
    running: &Arc<AtomicBool>,
    failed: &Arc<AtomicBool>,
    consumer_slot: &Arc<Mutex<Option<HeapCons<f32>>>>,
    params: &Arc<SharedParams>,
    metrics: &Arc<MonitorMetrics>,
    role: OutputRole,
) -> Result<cpal::Stream, cpal::Error>
where
    T: cpal::SizedSample + F32ToSample,
{
    let slot = Arc::clone(consumer_slot);
    let params = Arc::clone(params);
    let metrics = Arc::clone(metrics);
    let error_running = Arc::clone(running);
    let error_failed = Arc::clone(failed);
    let mut resampler = MonitorResampler::new(input_rate, output_rate);
    let initial_vol = if role == OutputRole::Monitor {
        params.volume_linear()
    } else {
        1.0
    };
    let mut volume = SmoothedGain::new(initial_vol, output_rate, SMOOTHING_TIME_MS);

    device.build_output_stream::<T, _, _>(
        *config,
        move |data: &mut [T], _info: &cpal::OutputCallbackInfo| {
            let frames = data.len() / channels;
            let Ok(mut guard) = slot.try_lock() else {
                write_silence(data);
                return;
            };
            let Some(consumer) = guard.as_mut() else {
                write_silence(data);
                return;
            };

            let gate_open = match role {
                OutputRole::Monitor => params.gate.load(Ordering::Relaxed),
                OutputRole::VirtualMic => params.virtual_mic_gate.load(Ordering::Relaxed),
            };
            if params.muted() || !gate_open {
                consumer.clear();
                resampler.reset();
                write_silence(data);
                metrics.set_latency_ms(0.0);
                return;
            }

            if role == OutputRole::Monitor {
                volume.set_target(percent_to_linear(params.volume_percent()));
            } else {
                volume.set_target(1.0);
            }
            let fill_before = consumer.occupied_len();
            let high_water = resampler.target_fill().saturating_mul(MAX_QUEUED_FACTOR);
            let fill_before = if fill_before > high_water {
                let excess = fill_before - resampler.target_fill();
                let skipped = consumer.skip(excess);
                if skipped > 0 {
                    metrics.add_dropped(skipped as u64);
                    resampler.reset();
                }
                fill_before.saturating_sub(skipped)
            } else {
                fill_before
            };
            let queued_before = fill_before + resampler.held_samples();
            resampler.update_step(fill_before);

            let mut mono = [0.0f32; OUTPUT_CHUNK_FRAMES];
            let mut underruns = 0u64;
            let mut rendered = 0u64;
            let mut frame_index = 0usize;
            while frame_index < frames {
                let chunk_len = (frames - frame_index).min(OUTPUT_CHUNK_FRAMES);
                let report = resampler.process(consumer, &mut mono[..chunk_len]);
                underruns += report.underrun_frames as u64;
                for (offset, mono_sample) in mono[..chunk_len].iter().enumerate() {
                    let value = mono_sample * volume.next_sample();
                    let sample = T::from_f32(value);
                    let base = (frame_index + offset) * channels;
                    for channel in 0..channels {
                        data[base + channel] = sample;
                    }
                }
                rendered += chunk_len as u64;
                frame_index += chunk_len;
            }

            metrics.add_underrun(underruns);
            metrics.add_rendered(rendered);
            let latency_ms = queued_before as f64 * 1000.0 / f64::from(input_rate.max(1));
            metrics.set_latency_ms(latency_ms as f32);
        },
        move |error: cpal::Error| {
            // Xrun hanya membuat underrun yang diisi senyap; error lain
            // menghentikan stream dan dilaporkan lewat thread status.
            if error.kind() != ErrorKind::Xrun {
                error_failed.store(true, Ordering::SeqCst);
                error_running.store(false, Ordering::SeqCst);
            }
        },
        None,
    )
}

/// Mengirim event `meter` ±30 FPS selama stream input aktif dan event hening
/// terakhir saat berhenti.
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

/// Mengirim status monitor setiap ±500 ms dan status akhir saat stream
/// berhenti. Berjalan di thread non-audio.
fn emit_monitor_status(
    app: AppHandle,
    metrics: Arc<MonitorMetrics>,
    running: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    input_rate: u32,
    output_rate: u32,
) {
    let mut last_emit: Option<Instant> = None;
    loop {
        let is_failed = failed.load(Ordering::SeqCst);
        let active = running.load(Ordering::SeqCst) && !is_failed;
        let now = Instant::now();
        let should_emit = !active
            || last_emit.is_none_or(|last| now.duration_since(last) >= MONITOR_STATUS_INTERVAL);
        if should_emit {
            let payload = MonitorStatus {
                active,
                latency_ms: if active { metrics.latency_ms() } else { 0.0 },
                underrun_frames: metrics.underrun_frames(),
                dropped_samples: metrics.dropped_samples(),
                input_sample_rate: input_rate,
                output_sample_rate: output_rate,
                error: if is_failed {
                    Some(MONITOR_FAILED_MESSAGE.to_string())
                } else {
                    None
                },
            };
            let _ = app.emit(MONITOR_STATUS_EVENT, &payload);
            last_emit = Some(now);
        }
        if !active {
            break;
        }
        // Poll pendek agar thread cepat selesai saat monitor dimatikan.
        thread::sleep(Duration::from_millis(25));
    }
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

fn describe_output_error(error: &cpal::Error, context: &str) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => "Izin akses perangkat output ditolak. Berikan izin audio kepada OpenMic Studio di pengaturan privasi sistem, lalu coba lagi.".to_string(),
        ErrorKind::DeviceNotAvailable => "Perangkat output tidak tersedia atau sudah terputus.".to_string(),
        ErrorKind::DeviceBusy => "Perangkat output sedang dipakai aplikasi lain. Tutup aplikasi tersebut lalu coba lagi.".to_string(),
        ErrorKind::HostUnavailable => "Layanan audio sistem tidak tersedia. Pastikan layanan audio berjalan, lalu coba lagi.".to_string(),
        ErrorKind::UnsupportedConfig => format!("Konfigurasi output perangkat tidak didukung: {error}"),
        _ => format!("Gagal {context}: {error}"),
    }
}

fn unsupported_sample_format(format: SampleFormat) -> String {
    format!("Format sampel {format:?} tidak didukung. OpenMic Studio mendukung f32, i16, dan u16.")
}

fn unsupported_output_sample_format(format: SampleFormat) -> String {
    format!("Format sampel output {format:?} tidak didukung. OpenMic Studio mendukung f32, i16, dan u16.")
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

/// Command Tauri: atur gain -24..+24 dB (dengan smoothing di callback input).
#[tauri::command]
pub async fn set_gain(engine: State<'_, AudioEngine>, gain_db: f32) -> Result<f32, String> {
    engine.set_gain_db(gain_db)
}

/// Command Tauri: mute/unmute monitor dan rekaman.
#[tauri::command]
pub async fn set_mute(
    engine: State<'_, AudioEngine>,
    app: AppHandle,
    muted: bool,
) -> Result<(), String> {
    engine.set_muted(muted)?;
    crate::tray::sync_mute(&app, muted);
    Ok(())
}

/// Command Tauri: nyalakan/matikan monitoring.
#[tauri::command]
pub async fn set_monitor_enabled(
    engine: State<'_, AudioEngine>,
    app: AppHandle,
    enabled: bool,
) -> Result<(), String> {
    engine.set_monitor_enabled(enabled, app)
}

/// Command Tauri: pilih perangkat output monitor.
#[tauri::command]
pub async fn set_monitor_device(
    engine: State<'_, AudioEngine>,
    app: AppHandle,
    device_id: String,
) -> Result<(), String> {
    engine.set_monitor_device(&device_id, app)
}

/// Command Tauri: atur volume monitor 0–100%.
#[tauri::command]
pub async fn set_monitor_volume(
    engine: State<'_, AudioEngine>,
    volume_percent: f32,
) -> Result<f32, String> {
    engine.set_monitor_volume(volume_percent)
}

/// Command Tauri: nyalakan/matikan pengiriman ke Virtual Mic Output.
#[tauri::command]
pub async fn set_virtual_mic_enabled(
    engine: State<'_, AudioEngine>,
    app: AppHandle,
    enabled: bool,
) -> Result<(), String> {
    engine.set_virtual_mic_enabled(enabled, app)
}

/// Command Tauri: pilih perangkat output Virtual Mic.
#[tauri::command]
pub async fn set_virtual_mic_device(
    engine: State<'_, AudioEngine>,
    app: AppHandle,
    device_id: String,
) -> Result<(), String> {
    engine.set_virtual_mic_device(&device_id, app)
}

/// Command Tauri: baca ringkasan state audio.
#[tauri::command]
pub async fn get_audio_state(engine: State<'_, AudioEngine>) -> Result<AudioState, String> {
    engine.audio_state()
}

/// Command Tauri: baca parameter efek dinamis.
#[tauri::command]
pub async fn get_effects(engine: State<'_, AudioEngine>) -> Result<EffectsParams, String> {
    engine.effects()
}

/// Command Tauri: atur parameter efek dinamis (di-clamp di backend).
#[tauri::command]
pub async fn set_effects(
    engine: State<'_, AudioEngine>,
    params: EffectsParams,
) -> Result<EffectsParams, String> {
    engine.set_effects(params)
}

/// Command Tauri: baca parameter equalizer 8 band.
#[tauri::command]
pub async fn get_eq(engine: State<'_, AudioEngine>) -> Result<EqParams, String> {
    engine.eq()
}

/// Command Tauri: atur parameter equalizer 8 band (di-clamp di backend).
#[tauri::command]
pub async fn set_eq(engine: State<'_, AudioEngine>, params: EqParams) -> Result<EqParams, String> {
    engine.set_eq(params)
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
    fn converts_f32_to_output_formats_with_clamping() {
        assert_eq!(f32::from_f32(0.25), 0.25);
        assert_eq!(f32::from_f32(2.0), 1.0);
        assert_eq!(f32::from_f32(-2.0), -1.0);
        assert_eq!(f32::from_f32(f32::NAN), 0.0);
        assert_eq!(i16::from_f32(0.0), 0);
        assert_eq!(i16::from_f32(1.0), i16::MAX);
        assert_eq!(i16::from_f32(-1.0), i16::MIN);
        assert_eq!(i16::from_f32(2.0), i16::MAX);
        assert_eq!(u16::from_f32(0.0), 32_768);
        assert_eq!(u16::from_f32(1.0), u16::MAX);
        assert_eq!(u16::from_f32(-1.0), 0);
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

    #[test]
    fn engine_defaults_match_monitor_contract() {
        let engine = AudioEngine::default();
        let state = engine.audio_state().expect("state audio");
        assert_eq!(state.gain_db, 0.0);
        assert!(!state.muted);
        assert!(!state.monitor_enabled, "monitoring harus default mati");
        assert_eq!(state.monitor_device_id, None);
        assert_eq!(state.monitor_volume_percent, 80.0);
    }

    #[test]
    fn engine_clamps_gain_volume_and_toggles_mute() {
        let engine = AudioEngine::default();
        assert_eq!(engine.set_gain_db(99.0).expect("gain"), 24.0);
        assert_eq!(engine.set_gain_db(-99.0).expect("gain"), -24.0);
        assert_eq!(engine.set_gain_db(f32::NAN).expect("gain"), 0.0);
        assert_eq!(engine.set_monitor_volume(150.0).expect("volume"), 100.0);
        assert_eq!(engine.set_monitor_volume(-1.0).expect("volume"), 0.0);
        engine.set_muted(true).expect("mute");
        let state = engine.audio_state().expect("state audio");
        assert!(state.muted);
    }

    #[test]
    fn engine_clamps_effects_and_returns_applied_values() {
        let engine = AudioEngine::default();
        let defaults = engine.effects().expect("efek default");
        assert_eq!(defaults, EffectsParams::default());

        let applied = engine
            .set_effects(EffectsParams {
                hpf_frequency: 999.0,
                gate_threshold: 10.0,
                compressor_ratio: 99.0,
                compressor_makeup: -1.0,
                limiter_ceiling: 5.0,
                ..EffectsParams::default()
            })
            .expect("set efek");
        assert_eq!(applied.hpf_frequency, 300.0);
        assert_eq!(applied.gate_threshold, 0.0);
        assert_eq!(applied.compressor_ratio, 20.0);
        assert_eq!(applied.compressor_makeup, 0.0);
        assert_eq!(applied.limiter_ceiling, 0.0);
        assert_eq!(engine.effects().expect("efek tersimpan"), applied);
    }

    #[test]
    fn engine_clamps_eq_and_returns_applied_values() {
        let engine = AudioEngine::default();
        let defaults = engine.eq().expect("eq default");
        assert_eq!(defaults, EqParams::default());
        assert!(defaults.enabled);
        assert!(defaults.bands.iter().all(|band| band.gain_db == 0.0));

        let mut bands = defaults.bands;
        bands[3].gain_db = 99.0;
        bands[3].frequency = 0.0;
        bands[3].q = 99.0;
        let applied = engine
            .set_eq(EqParams {
                enabled: true,
                bands,
            })
            .expect("set eq");
        assert_eq!(applied.bands[3].gain_db, 12.0);
        assert_eq!(applied.bands[3].frequency, 20.0);
        assert_eq!(applied.bands[3].q, 10.0);
        assert_eq!(engine.eq().expect("eq tersimpan"), applied);
    }

    #[test]
    fn monitor_status_serializes_as_camel_case() {
        let status = MonitorStatus {
            active: true,
            latency_ms: 20.5,
            underrun_frames: 4,
            dropped_samples: 2,
            input_sample_rate: 48_000,
            output_sample_rate: 44_100,
            error: None,
        };
        let value = serde_json::to_value(&status).expect("serialisasi status");
        assert_eq!(value["active"], true);
        assert_eq!(value["latencyMs"], 20.5);
        assert_eq!(value["underrunFrames"], 4);
        assert_eq!(value["droppedSamples"], 2);
        assert_eq!(value["inputSampleRate"], 48_000);
        assert_eq!(value["outputSampleRate"], 44_100);
        assert!(value.get("latency_ms").is_none());
    }
}
