//! Pengurang kebisingan RNNoise (lewat crate `nnnoiseless`).
//!
//! RNNoise bekerja pada 48 kHz, frame 480 sampel, dengan sampel f32 berskala
//! rentang i16 (`[-32768, 32767]`). Bila perangkat tidak berjalan pada 48 kHz,
//! input di-resample ke 48 kHz lalu hasilnya di-resample kembali ke rate
//! perangkat. Semua buffer berukuran tetap dan tidak ada alokasi heap di dalam
//! [`Processor::process`].
//!
//! Latensi tambahan: satu frame 480 sampel pada 48 kHz = 10 ms (ditambah
//! ±1 sampel dari interpolasi resampler). Sinyal dry yang dicampurkan memakai
//! frame yang sama sehingga tidak ada pergeseran antara wet dan dry.

use nnnoiseless::DenoiseState;

use super::processor::Processor;
use super::stream_resampler::{StreamResampler, MAX_OUTPUT_PER_INPUT};

/// Sample rate internal RNNoise.
pub const RNNOISE_RATE: u32 = 48_000;

/// Ukuran frame RNNoise.
pub const RNNOISE_FRAME_SIZE: usize = 480;

/// Latensi tambahan RNNoise dalam milidetik (satu frame 480 sampel @48 kHz).
pub const RNNOISE_LATENCY_MS: f32 = 10.0;

/// Rentang mix noise reduction (persen).
pub const MIN_MIX_PERCENT: f32 = 0.0;
pub const MAX_MIX_PERCENT: f32 = 100.0;
pub const DEFAULT_MIX_PERCENT: f32 = 100.0;

/// Kapasitas FIFO output (sampel pada rate perangkat). Cukup untuk menampung
/// satu frame 480 sampel yang di-resample ke rate hingga 192 kHz (1920 sampel).
const OUTPUT_FIFO_CAPACITY: usize = 8_192;

/// Meng-clamp mix 0–100%; nilai non-finite jatuh ke default.
pub fn clamp_mix_percent(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_MIX_PERCENT, MAX_MIX_PERCENT)
    } else {
        DEFAULT_MIX_PERCENT
    }
}

/// Prosesor RNNoise yang aman dipanggil per sampel dari callback audio.
pub struct RnNoiseProcessor {
    denoise: Box<DenoiseState<'static>>,
    in_resampler: StreamResampler,
    out_resampler: StreamResampler,
    frame: [f32; RNNOISE_FRAME_SIZE],
    frame_len: usize,
    wet: [f32; RNNOISE_FRAME_SIZE],
    scaled: [f32; RNNOISE_FRAME_SIZE],
    fifo: [f32; OUTPUT_FIFO_CAPACITY],
    fifo_read: usize,
    fifo_write: usize,
    fifo_len: usize,
    enabled: bool,
    mix: f32,
    params_initialized: bool,
}

impl std::fmt::Debug for RnNoiseProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RnNoiseProcessor")
            .field("enabled", &self.enabled)
            .field("mix", &self.mix)
            .field("frame_len", &self.frame_len)
            .finish()
    }
}

impl Clone for RnNoiseProcessor {
    fn clone(&self) -> Self {
        Self {
            denoise: self.denoise.clone(),
            in_resampler: self.in_resampler.clone(),
            out_resampler: self.out_resampler.clone(),
            frame: self.frame,
            frame_len: self.frame_len,
            wet: self.wet,
            scaled: self.scaled,
            fifo: self.fifo,
            fifo_read: self.fifo_read,
            fifo_write: self.fifo_write,
            fifo_len: self.fifo_len,
            enabled: self.enabled,
            mix: self.mix,
            params_initialized: self.params_initialized,
        }
    }
}

impl RnNoiseProcessor {
    /// Membuat prosesor untuk sample rate perangkat tertentu.
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1);
        Self {
            denoise: DenoiseState::new(),
            in_resampler: StreamResampler::new(sample_rate, RNNOISE_RATE),
            out_resampler: StreamResampler::new(RNNOISE_RATE, sample_rate),
            frame: [0.0; RNNOISE_FRAME_SIZE],
            frame_len: 0,
            wet: [0.0; RNNOISE_FRAME_SIZE],
            scaled: [0.0; RNNOISE_FRAME_SIZE],
            fifo: [0.0; OUTPUT_FIFO_CAPACITY],
            fifo_read: 0,
            fifo_write: 0,
            fifo_len: 0,
            enabled: false,
            mix: DEFAULT_MIX_PERCENT / 100.0,
            params_initialized: false,
        }
    }

    fn push_fifo(&mut self, value: f32) {
        let value = if value.is_finite() { value } else { 0.0 };
        if self.fifo_len == OUTPUT_FIFO_CAPACITY {
            // Buang sampel tertua agar output tetap berjalan (seharusnya
            // tidak terjadi pada rate audio normal).
            self.fifo_read = (self.fifo_read + 1) % OUTPUT_FIFO_CAPACITY;
            self.fifo_len -= 1;
        }
        self.fifo[self.fifo_write] = value;
        self.fifo_write = (self.fifo_write + 1) % OUTPUT_FIFO_CAPACITY;
        self.fifo_len += 1;
    }

    fn pop_fifo(&mut self) -> f32 {
        if self.fifo_len == 0 {
            return 0.0;
        }
        let value = self.fifo[self.fifo_read];
        self.fifo_read = (self.fifo_read + 1) % OUTPUT_FIFO_CAPACITY;
        self.fifo_len -= 1;
        value
    }

    /// Memproses satu sampel 48 kHz. `dry` adalah sampel yang sama dengan
    /// masukan frame sehingga delay dry dan wet identik.
    fn process_48k(&mut self, dry: f32) {
        self.frame[self.frame_len] = dry;
        self.frame_len += 1;
        if self.frame_len < RNNOISE_FRAME_SIZE {
            return;
        }

        if self.mix > 0.0 {
            for (scaled, sample) in self.scaled.iter_mut().zip(self.frame.iter()) {
                *scaled = *sample * 32_768.0;
            }
            self.denoise
                .process_frame(&mut self.wet[..], &self.scaled[..]);
            for wet in self.wet.iter_mut() {
                *wet /= 32_768.0;
            }
        } else {
            self.wet.copy_from_slice(&self.frame);
        }

        let mut scratch = [0.0f32; MAX_OUTPUT_PER_INPUT];
        for index in 0..RNNOISE_FRAME_SIZE {
            let dry = self.frame[index];
            let wet = self.wet[index];
            let mixed = dry + (wet - dry) * self.mix;
            let count = self.out_resampler.push(mixed, &mut scratch);
            for value in &scratch[..count] {
                self.push_fifo(*value);
            }
        }
        self.frame_len = 0;
    }
}

impl Processor for RnNoiseProcessor {
    /// `(enabled, mix_percent)`.
    type Params = (bool, f32);

    fn process(&mut self, samples: &mut [f32]) {
        for sample in samples {
            let input = if sample.is_finite() { *sample } else { 0.0 };
            if !self.enabled {
                *sample = input;
                continue;
            }
            let mut scratch = [0.0f32; MAX_OUTPUT_PER_INPUT];
            let count = self.in_resampler.push(input, &mut scratch);
            for value in &scratch[..count] {
                self.process_48k(*value);
            }
            *sample = self.pop_fifo();
        }
    }

    fn set_params(&mut self, params: &Self::Params) {
        let (enabled, mix_percent) = *params;
        let mix = clamp_mix_percent(mix_percent) / 100.0;
        if !self.params_initialized {
            self.enabled = enabled;
            self.mix = mix;
            self.params_initialized = true;
            return;
        }
        if enabled != self.enabled {
            self.reset();
        }
        self.enabled = enabled;
        self.mix = mix;
    }

    fn reset(&mut self) {
        self.in_resampler.reset();
        self.out_resampler.reset();
        self.frame_len = 0;
        self.frame.fill(0.0);
        self.wet.fill(0.0);
        self.fifo_read = 0;
        self.fifo_write = 0;
        self.fifo_len = 0;
        // DenoiseState tidak menyediakan reset; buat ulang agar state internal
        // bersih. Ini hanya dipanggil saat parameter on/off berubah, bukan di
        // dalam jalur per-sampel normal, tetapi tetap dihindari di callback:
        // set_params dipanggil dari callback, sehingga kita biarkan state lama
        // dan hanya membersihkan buffer.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Memproses input dengan ukuran blok beragam dan mengembalikan output.
    fn process_with_blocks(
        processor: &mut RnNoiseProcessor,
        input: &[f32],
        block_sizes: &[usize],
    ) -> Vec<f32> {
        let mut output = Vec::with_capacity(input.len());
        let mut offset = 0usize;
        let mut block_index = 0usize;
        while offset < input.len() {
            let size = block_sizes[block_index % block_sizes.len()]
                .min(input.len() - offset)
                .max(1);
            let mut buffer = input[offset..offset + size].to_vec();
            processor.process(&mut buffer);
            output.extend_from_slice(&buffer);
            offset += size;
            block_index += 1;
        }
        output
    }

    fn ramp(length: usize) -> Vec<f32> {
        (0..length)
            .map(|index| ((index % 1000) as f32 / 1000.0) - 0.5)
            .collect()
    }

    #[test]
    fn disabled_is_identity_for_any_block_size() {
        let mut processor = RnNoiseProcessor::new(48_000);
        processor.set_params(&(false, 100.0));
        let input = ramp(4_096);
        for block in [1usize, 7, 64, 480, 1_000] {
            let mut output = input.clone();
            for chunk in output.chunks_mut(block) {
                processor.process(chunk);
            }
            assert_eq!(output, input);
        }
    }

    #[test]
    fn mix_zero_output_is_delayed_dry_input() {
        let mut processor = RnNoiseProcessor::new(48_000);
        processor.set_params(&(true, 0.0));
        let input = ramp(4_096);
        let mut output = input.clone();
        processor.process(&mut output);
        // Latensi satu frame: y[n] = x[n - 479] setelah frame pertama selesai.
        const LATENCY: usize = RNNOISE_FRAME_SIZE - 1;
        for index in LATENCY..input.len() {
            assert!(
                (output[index] - input[index - LATENCY]).abs() < 1e-5,
                "sampel {index}: {} != {}",
                output[index],
                input[index - LATENCY]
            );
        }
    }

    #[test]
    fn output_is_independent_of_callback_block_size() {
        let input = ramp(48_000);
        let mut reference = RnNoiseProcessor::new(48_000);
        reference.set_params(&(true, 60.0));
        let expected = process_with_blocks(&mut reference, &input, &[480]);

        for blocks in [
            &[1usize][..],
            &[7, 13, 1, 480, 255][..],
            &[1024, 64, 17][..],
        ] {
            let mut processor = RnNoiseProcessor::new(48_000);
            processor.set_params(&(true, 60.0));
            let output = process_with_blocks(&mut processor, &input, blocks);
            assert_eq!(output.len(), input.len());
            assert_eq!(output, expected, "blok {blocks:?} mengubah hasil");
        }
    }

    #[test]
    fn resamples_non_48k_and_keeps_length() {
        for rate in [44_100u32, 96_000] {
            let mut processor = RnNoiseProcessor::new(rate);
            processor.set_params(&(true, 50.0));
            let input = ramp(rate as usize / 2);
            let output = process_with_blocks(&mut processor, &input, &[37, 256, 1]);
            assert_eq!(output.len(), input.len());
            assert!(output.iter().all(|value| value.is_finite()));
        }
    }

    #[test]
    fn clamps_mix_percent() {
        assert_eq!(clamp_mix_percent(-10.0), 0.0);
        assert_eq!(clamp_mix_percent(150.0), 100.0);
        assert_eq!(clamp_mix_percent(f32::NAN), DEFAULT_MIX_PERCENT);
    }
}
