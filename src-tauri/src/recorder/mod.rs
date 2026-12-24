//! Perekam audio: callback → ring buffer → thread penulis (hound) → WAV.
//!
//! Callback hanya membaca atomik dan menulis ke ring buffer SPSC; tidak ada
//! alokasi, lock, atau I/O di callback. Thread penulis menulis WAV mono 16/24-bit
//! pada 44,1 atau 48 kHz dan memfinalisasi berkas saat Stop, keluar aplikasi,
//! atau mikrofon dicabut. Nama berkas selalu baru (tidak menimpa berkas lama).

use std::fs::{self, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hound::{SampleFormat, WavSpec, WavWriter};
use ringbuf::traits::Consumer;
use ringbuf::HeapCons;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::config::{self, RecordingSource};

/// Sample rate rekaman yang didukung.
pub const RECORDER_SAMPLE_RATES: [u32; 2] = [44_100, 48_000];
/// Kedalaman bit rekaman yang didukung.
pub const RECORDER_BIT_DEPTHS: [u16; 2] = [16, 24];
/// Durasi maksimum yang diizinkan (6 jam).
pub const MAX_DURATION_SECONDS_LIMIT: u32 = 6 * 3_600;
/// Kapasitas ring buffer callback → penulis (4 detik @48 kHz).
pub const RECORDER_RING_CAPACITY: usize = 48_000 * 4;

/// Atomik + slot consumer yang dipakai bersama callback input dan perekam.
pub struct RecorderCapture {
    capturing: AtomicBool,
    source_processed: AtomicBool,
    target_rate: AtomicU32,
    session_id: AtomicU64,
    dropped_samples: AtomicU64,
    samples_written: AtomicU64,
    stop_requested: AtomicBool,
    writer_done: AtomicBool,
    session_active: AtomicBool,
    consumer_slot: Mutex<Option<HeapCons<f32>>>,
}

impl Default for RecorderCapture {
    fn default() -> Self {
        Self {
            capturing: AtomicBool::new(false),
            source_processed: AtomicBool::new(true),
            target_rate: AtomicU32::new(48_000),
            session_id: AtomicU64::new(0),
            dropped_samples: AtomicU64::new(0),
            samples_written: AtomicU64::new(0),
            stop_requested: AtomicBool::new(false),
            writer_done: AtomicBool::new(true),
            session_active: AtomicBool::new(false),
            consumer_slot: Mutex::new(None),
        }
    }
}

impl RecorderCapture {
    /// Dipanggil dari engine saat stream input dibuka.
    pub fn set_consumer(&self, consumer: HeapCons<f32>) {
        if let Ok(mut slot) = self.consumer_slot.lock() {
            *slot = Some(consumer);
        }
    }

    fn take_consumer(&self) -> Option<HeapCons<f32>> {
        self.consumer_slot
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    fn return_consumer(&self, consumer: HeapCons<f32>) {
        if let Ok(mut slot) = self.consumer_slot.lock() {
            *slot = Some(consumer);
        }
    }

    /// True bila callback harus menulis sampel ke ring buffer.
    pub fn is_capturing(&self) -> bool {
        self.capturing.load(Ordering::Relaxed)
    }

    /// True bila rekaman bersumber dari rantai pemrosesan (bukan raw).
    pub fn is_source_processed(&self) -> bool {
        self.source_processed.load(Ordering::Relaxed)
    }

    /// Sample rate tujuan rekaman (44,1/48 kHz).
    pub fn target_rate(&self) -> u32 {
        self.target_rate.load(Ordering::Relaxed)
    }

    /// ID sesi; berubah setiap start sehingga callback mereset resampler.
    pub fn session_id(&self) -> u64 {
        self.session_id.load(Ordering::Relaxed)
    }

    /// Menambahkan jumlah sampel yang terbuang karena ring buffer penuh.
    pub fn add_dropped(&self, count: u64) {
        if count > 0 {
            self.dropped_samples.fetch_add(count, Ordering::Relaxed);
        }
    }
}

/// State perekam yang dikirim ke UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderState {
    pub recording: bool,
    pub paused: bool,
    pub file_name: Option<String>,
    pub file_path: Option<String>,
    pub elapsed_ms: u64,
    pub samples_written: u64,
    pub dropped_samples: u64,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub source: RecordingSource,
    pub max_duration_seconds: u32,
    pub error: Option<String>,
}

impl Default for RecorderState {
    fn default() -> Self {
        Self {
            recording: false,
            paused: false,
            file_name: None,
            file_path: None,
            elapsed_ms: 0,
            samples_written: 0,
            dropped_samples: 0,
            sample_rate: 48_000,
            bit_depth: 24,
            source: RecordingSource::Processed,
            max_duration_seconds: 3_600,
            error: None,
        }
    }
}

/// Opsi memulai rekaman (camelCase dari frontend).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRecordingOptions {
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub source: RecordingSource,
    pub max_duration_seconds: u32,
}

#[derive(Debug, Clone)]
struct SessionInfo {
    file_name: String,
    file_path: PathBuf,
    sample_rate: u32,
    bit_depth: u16,
    source: RecordingSource,
    max_duration_seconds: u32,
}

#[derive(Debug, Default)]
struct Inner {
    session: Option<SessionInfo>,
    writer: Option<JoinHandle<()>>,
}

/// Pengelola perekaman yang dibagi ke engine dan command Tauri.
pub struct Recorder {
    capture: Arc<RecorderCapture>,
    inner: Mutex<Inner>,
    error: Arc<Mutex<Option<String>>>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self::new()
    }
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            capture: Arc::new(RecorderCapture::default()),
            inner: Mutex::new(Inner::default()),
            error: Arc::new(Mutex::new(None)),
        }
    }

    /// Akses atomik/slot yang dipakai callback input.
    pub fn capture(&self) -> Arc<RecorderCapture> {
        Arc::clone(&self.capture)
    }

    /// Memfinalisasi rekaman yang selesai otomatis (mis. batas durasi).
    fn join_finished(&self, inner: &mut Inner) {
        if !self.capture.session_active.load(Ordering::SeqCst)
            && self.capture.writer_done.load(Ordering::SeqCst)
        {
            if let Some(handle) = inner.writer.take() {
                let _ = handle.join();
            }
        }
    }

    /// Memulai rekaman baru. Berkas dibuat sebelum thread penulis dimulai.
    pub fn start(&self, options: StartRecordingOptions) -> Result<RecorderState, String> {
        if !RECORDER_SAMPLE_RATES.contains(&options.sample_rate) {
            return Err("Sample rate rekaman harus 44,1 atau 48 kHz.".to_string());
        }
        if !RECORDER_BIT_DEPTHS.contains(&options.bit_depth) {
            return Err("Kedalaman bit rekaman harus 16 atau 24-bit.".to_string());
        }
        if options.max_duration_seconds == 0
            || options.max_duration_seconds > MAX_DURATION_SECONDS_LIMIT
        {
            return Err(format!(
                "Durasi maksimum harus 1–{} detik.",
                MAX_DURATION_SECONDS_LIMIT
            ));
        }

        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Status perekam tidak dapat diakses.".to_string())?;
        if self.capture.session_active.load(Ordering::SeqCst) {
            return Err("Rekaman sedang berjalan. Hentikan dulu sebelum memulai lagi.".to_string());
        }
        self.join_finished(&mut inner);

        let consumer = self.capture.take_consumer().ok_or_else(|| {
            "Stream input belum aktif. Pilih mikrofon lalu coba lagi.".to_string()
        })?;

        let config = config::load_app_config().0;
        let folder = config.effective_recording_dir();
        if let Err(error) = fs::create_dir_all(&folder) {
            self.capture.return_consumer(consumer);
            return Err(format!("Gagal membuat folder rekaman: {error}"));
        }

        let spec = WavSpec {
            channels: 1,
            sample_rate: options.sample_rate,
            bits_per_sample: options.bit_depth,
            sample_format: SampleFormat::Int,
        };
        let (file_path, file_name, writer) = match create_unique_writer(&folder, spec) {
            Ok(created) => created,
            Err(error) => {
                self.capture.return_consumer(consumer);
                return Err(error);
            }
        };

        if let Ok(mut slot) = self.error.lock() {
            *slot = None;
        }
        self.capture
            .source_processed
            .store(options.source.is_processed(), Ordering::SeqCst);
        self.capture
            .target_rate
            .store(options.sample_rate, Ordering::SeqCst);
        self.capture.dropped_samples.store(0, Ordering::SeqCst);
        self.capture.samples_written.store(0, Ordering::SeqCst);
        self.capture.stop_requested.store(false, Ordering::SeqCst);
        self.capture.writer_done.store(false, Ordering::SeqCst);
        self.capture.session_active.store(true, Ordering::SeqCst);
        self.capture.session_id.fetch_add(1, Ordering::SeqCst);
        self.capture.capturing.store(true, Ordering::SeqCst);

        let consumer_holder = Arc::new(Mutex::new(Some(consumer)));
        let thread_consumer_holder = Arc::clone(&consumer_holder);
        let error_slot = Arc::clone(&self.error);
        let max_samples = u64::from(options.sample_rate) * u64::from(options.max_duration_seconds);
        let thread_capture = Arc::clone(&self.capture);
        let spawned = thread::Builder::new()
            .name("recorder-writer".to_string())
            .spawn(move || {
                let Some(mut consumer) = thread_consumer_holder
                    .lock()
                    .ok()
                    .and_then(|mut slot| slot.take())
                else {
                    thread_capture.capturing.store(false, Ordering::SeqCst);
                    thread_capture.session_active.store(false, Ordering::SeqCst);
                    thread_capture.writer_done.store(true, Ordering::SeqCst);
                    return;
                };
                let result = write_loop(
                    writer,
                    &mut consumer,
                    &thread_capture,
                    max_samples,
                    options.bit_depth,
                );
                thread_capture.capturing.store(false, Ordering::SeqCst);
                thread_capture.session_active.store(false, Ordering::SeqCst);
                if let Err(error) = result {
                    if let Ok(mut slot) = error_slot.lock() {
                        *slot = Some(error);
                    }
                }
                thread_capture.writer_done.store(true, Ordering::SeqCst);
                thread_capture.return_consumer(consumer);
            });

        let handle = match spawned {
            Ok(handle) => handle,
            Err(error) => {
                self.capture.capturing.store(false, Ordering::SeqCst);
                self.capture.session_active.store(false, Ordering::SeqCst);
                self.capture.writer_done.store(true, Ordering::SeqCst);
                if let Some(consumer) = consumer_holder.lock().ok().and_then(|mut slot| slot.take())
                {
                    self.capture.return_consumer(consumer);
                }
                let _ = fs::remove_file(&file_path);
                return Err(format!("Gagal memulai thread penulis: {error}"));
            }
        };

        inner.session = Some(SessionInfo {
            file_name,
            file_path,
            sample_rate: options.sample_rate,
            bit_depth: options.bit_depth,
            source: options.source,
            max_duration_seconds: options.max_duration_seconds,
        });
        inner.writer = Some(handle);
        Ok(self.state_locked(&inner))
    }

    /// Menjeda/melanjutkan rekaman. Waktu pause tidak dihitung dalam durasi.
    pub fn pause(&self, paused: bool) -> Result<RecorderState, String> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "Status perekam tidak dapat diakses.".to_string())?;
        if !self.capture.session_active.load(Ordering::SeqCst) {
            return Err("Tidak ada rekaman aktif.".to_string());
        }
        self.capture.capturing.store(!paused, Ordering::SeqCst);
        Ok(self.state_locked(&inner))
    }

    /// Menghentikan rekaman dan memfinalisasi berkas.
    pub fn stop(&self) -> Result<RecorderState, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Status perekam tidak dapat diakses.".to_string())?;
        self.capture.capturing.store(false, Ordering::SeqCst);
        self.capture.stop_requested.store(true, Ordering::SeqCst);
        if let Some(handle) = inner.writer.take() {
            if handle.join().is_err() {
                if let Ok(mut slot) = self.error.lock() {
                    *slot = Some("Thread penulis rekaman berhenti tak terduga.".to_string());
                }
            }
        }
        self.capture.session_active.store(false, Ordering::SeqCst);
        self.capture.writer_done.store(true, Ordering::SeqCst);
        Ok(self.state_locked(&inner))
    }

    /// Mengembalikan state rekaman saat ini.
    pub fn state(&self) -> Result<RecorderState, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Status perekam tidak dapat diakses.".to_string())?;
        self.join_finished(&mut inner);
        Ok(self.state_locked(&inner))
    }

    fn state_locked(&self, inner: &Inner) -> RecorderState {
        let active = self.capture.session_active.load(Ordering::SeqCst);
        let capturing = self.capture.capturing.load(Ordering::SeqCst);
        let samples_written = self.capture.samples_written.load(Ordering::SeqCst);
        let dropped_samples = self.capture.dropped_samples.load(Ordering::SeqCst);
        let error = self.error.lock().ok().and_then(|slot| slot.clone());
        let Some(session) = inner.session.as_ref() else {
            return RecorderState {
                error,
                ..RecorderState::default()
            };
        };
        let elapsed_ms = if session.sample_rate == 0 {
            0
        } else {
            samples_written * 1_000 / u64::from(session.sample_rate)
        };
        RecorderState {
            recording: active,
            paused: active && !capturing,
            file_name: Some(session.file_name.clone()),
            file_path: Some(session.file_path.to_string_lossy().to_string()),
            elapsed_ms,
            samples_written,
            dropped_samples,
            sample_rate: session.sample_rate,
            bit_depth: session.bit_depth,
            source: session.source,
            max_duration_seconds: session.max_duration_seconds,
            error,
        }
    }
}

fn timestamp_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Membuat berkas WAV baru tanpa menimpa berkas yang sudah ada.
fn create_unique_writer(
    folder: &Path,
    spec: WavSpec,
) -> Result<(PathBuf, String, WavWriter<BufWriter<fs::File>>), String> {
    let base = timestamp_seconds();
    for attempt in 0..1_000u32 {
        let file_name = if attempt == 0 {
            format!("rekaman-{base}.wav")
        } else {
            format!("rekaman-{base}-{attempt}.wav")
        };
        let path = folder.join(&file_name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => {
                let writer = WavWriter::new(BufWriter::new(file), spec)
                    .map_err(|error| format!("Gagal menulis header WAV: {error}"))?;
                return Ok((path, file_name, writer));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Gagal membuat berkas rekaman: {error}")),
        }
    }
    Err("Gagal membuat nama berkas rekaman yang unik.".to_string())
}

fn write_sample(
    writer: &mut WavWriter<BufWriter<fs::File>>,
    sample: f32,
    bit_depth: u16,
) -> Result<(), String> {
    let value = if sample.is_finite() { sample } else { 0.0 };
    match bit_depth {
        16 => {
            let scaled = (value.clamp(-1.0, 1.0) * 32_768.0)
                .round()
                .clamp(-32_768.0, 32_767.0) as i16;
            writer
                .write_sample(scaled)
                .map_err(|error| format!("Gagal menulis sampel WAV: {error}"))
        }
        24 => {
            let scaled = (value.clamp(-1.0, 1.0) * 8_388_608.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32;
            writer
                .write_sample(scaled)
                .map_err(|error| format!("Gagal menulis sampel WAV: {error}"))
        }
        other => Err(format!("Kedalaman bit {other} tidak didukung.")),
    }
}

/// Loop thread penulis: menguras ring buffer, menghormati durasi maksimum dan
/// permintaan stop, lalu memfinalisasi header WAV.
fn write_loop(
    mut writer: WavWriter<BufWriter<fs::File>>,
    consumer: &mut HeapCons<f32>,
    capture: &RecorderCapture,
    max_samples: u64,
    bit_depth: u16,
) -> Result<(), String> {
    const CHUNK: usize = 1_024;
    let mut buffer = [0.0f32; CHUNK];
    let mut total = 0u64;
    let mut write_error: Option<String> = None;

    loop {
        let mut count = 0usize;
        while count < CHUNK {
            match consumer.try_pop() {
                Some(sample) => {
                    buffer[count] = sample;
                    count += 1;
                }
                None => break,
            }
        }
        if count > 0 {
            for &sample in &buffer[..count] {
                if total >= max_samples {
                    capture.capturing.store(false, Ordering::SeqCst);
                    capture.stop_requested.store(true, Ordering::SeqCst);
                    break;
                }
                if write_error.is_none() {
                    if let Err(error) = write_sample(&mut writer, sample, bit_depth) {
                        write_error = Some(error);
                        capture.capturing.store(false, Ordering::SeqCst);
                        capture.stop_requested.store(true, Ordering::SeqCst);
                    } else {
                        total += 1;
                    }
                }
            }
            capture.samples_written.store(total, Ordering::SeqCst);
            if total >= max_samples {
                capture.capturing.store(false, Ordering::SeqCst);
                capture.stop_requested.store(true, Ordering::SeqCst);
            }
        }

        let stop = capture.stop_requested.load(Ordering::SeqCst);
        if stop && count == 0 {
            break;
        }
        if count == 0 && !stop {
            thread::sleep(Duration::from_millis(2));
        }
    }

    let finalize = writer
        .finalize()
        .map_err(|error| format!("Gagal memfinalisasi berkas WAV: {error}"));
    match (write_error, finalize) {
        (Some(error), _) => Err(error),
        (None, Err(error)) => Err(error),
        (None, Ok(())) => Ok(()),
    }
}

/// Command Tauri: baca state perekam.
#[tauri::command]
pub fn get_recorder_state(recorder: State<'_, Arc<Recorder>>) -> Result<RecorderState, String> {
    recorder.state()
}

/// Command Tauri: mulai merekam.
#[tauri::command]
pub fn start_recording(
    recorder: State<'_, Arc<Recorder>>,
    options: StartRecordingOptions,
) -> Result<RecorderState, String> {
    recorder.start(options)
}

/// Command Tauri: jeda/lanjutkan rekaman.
#[tauri::command]
pub fn pause_recording(
    recorder: State<'_, Arc<Recorder>>,
    paused: bool,
) -> Result<RecorderState, String> {
    recorder.pause(paused)
}

/// Command Tauri: hentikan dan finalisasi rekaman.
#[tauri::command]
pub fn stop_recording(recorder: State<'_, Arc<Recorder>>) -> Result<RecorderState, String> {
    recorder.stop()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hound::WavReader;
    use ringbuf::traits::{Producer, Split};
    use ringbuf::HeapRb;

    fn unique_temp_file(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "openmic-rec-{label}-{}-{nanos}.wav",
            std::process::id()
        ))
    }

    #[test]
    fn write_loop_writes_playable_wav_with_matching_duration() {
        let path = unique_temp_file("roundtrip");
        let spec = WavSpec {
            channels: 1,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let writer = WavWriter::create(&path, spec).expect("buat wav");

        let frame_count = 44_100usize * 2;
        let (mut producer, mut consumer) = HeapRb::<f32>::new(frame_count + 16).split();
        let input: Vec<f32> = (0..frame_count)
            .map(|index| {
                let phase = 2.0 * std::f32::consts::PI * 440.0 * index as f32 / 44_100.0;
                0.5 * phase.sin()
            })
            .collect();
        for &sample in &input {
            producer.try_push(sample).expect("ring cukup");
        }

        let capture = RecorderCapture::default();
        capture.session_active.store(true, Ordering::SeqCst);
        capture.stop_requested.store(true, Ordering::SeqCst);
        write_loop(writer, &mut consumer, &capture, u64::MAX, 16).expect("tulis wav");
        assert_eq!(
            capture.samples_written.load(Ordering::SeqCst),
            frame_count as u64
        );

        let reader = WavReader::open(&path).expect("buka wav");
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, 44_100);
        assert_eq!(reader.spec().bits_per_sample, 16);
        assert_eq!(reader.duration() as usize, frame_count);
        // Durasi sesuai: 2 detik pada 44,1 kHz.
        let duration_ms = u64::from(reader.duration()) * 1_000 / 44_100;
        assert_eq!(duration_ms, 2_000);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn writer_respects_max_duration() {
        let path = unique_temp_file("maxdur");
        let spec = WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 24,
            sample_format: SampleFormat::Int,
        };
        let writer = WavWriter::create(&path, spec).expect("buat wav");
        let (mut producer, mut consumer) = HeapRb::<f32>::new(4_096).split();
        for index in 0..2_000 {
            producer
                .try_push((index % 100) as f32 / 200.0)
                .expect("ring cukup");
        }
        let capture = RecorderCapture::default();
        capture.session_active.store(true, Ordering::SeqCst);
        write_loop(writer, &mut consumer, &capture, 1_000, 24).expect("tulis wav");
        let reader = WavReader::open(&path).expect("buka wav");
        assert_eq!(reader.duration(), 1_000);
        assert!(!capture.capturing.load(Ordering::SeqCst));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unique_names_never_overwrite_existing_file() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir =
            std::env::temp_dir().join(format!("openmic-rec-name-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("buat dir");
        let spec = WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let (first_path, first_name, first_writer) =
            create_unique_writer(&dir, spec).expect("pertama");
        first_writer.finalize().expect("finalisasi");
        let (second_path, second_name, second_writer) =
            create_unique_writer(&dir, spec).expect("kedua");
        second_writer.finalize().expect("finalisasi");
        assert_ne!(first_path, second_path);
        assert_ne!(first_name, second_name);
        assert!(first_path.exists() && second_path.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn recorder_rejects_invalid_options_and_missing_input() {
        let recorder = Recorder::default();
        let result = recorder.start(StartRecordingOptions {
            sample_rate: 22_050,
            bit_depth: 16,
            source: RecordingSource::Processed,
            max_duration_seconds: 10,
        });
        assert!(result.is_err());
        let result = recorder.start(StartRecordingOptions {
            sample_rate: 48_000,
            bit_depth: 24,
            source: RecordingSource::Processed,
            max_duration_seconds: 10,
        });
        assert!(result.is_err(), "tanpa stream input harus gagal");
        assert!(!recorder.capture().is_capturing());
    }
}
