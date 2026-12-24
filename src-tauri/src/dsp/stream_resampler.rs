//! Resampler streaming berbasis interpolasi linier untuk pemrosesan per sampel.
//!
//! Dipakai oleh RNNoise (konversi ke/dari 48 kHz) dan perekam (konversi ke
//! 44,1/48 kHz). Semua state berada di stack/struct sehingga aman dipanggil dari
//! callback audio tanpa alokasi heap.

/// Jumlah maksimum sampel output yang bisa dihasilkan satu sampel input.
/// Cukup untuk rasio hingga 16x pada rentang sample rate audio umum.
pub const MAX_OUTPUT_PER_INPUT: usize = 16;

/// Resampler linier stateful dengan fase kontinu.
#[derive(Debug, Clone)]
pub struct StreamResampler {
    step: f64,
    phase: f64,
    previous: f32,
    primed: bool,
}

impl StreamResampler {
    /// Membuat resampler dari `input_rate` ke `output_rate`.
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        let input_rate = f64::from(input_rate.max(1));
        let output_rate = f64::from(output_rate.max(1));
        let step = input_rate / output_rate;
        Self {
            step: if step.is_finite() && step > 0.0 {
                step
            } else {
                1.0
            },
            phase: if step.is_finite() && step > 0.0 {
                step
            } else {
                1.0
            },
            previous: 0.0,
            primed: false,
        }
    }

    /// Mengosongkan state tanpa mengubah rasio.
    pub fn reset(&mut self) {
        self.phase = self.step;
        self.previous = 0.0;
        self.primed = false;
    }

    /// Menambahkan satu sampel input dan menulis sampel output ke `out`.
    ///
    /// Mengembalikan jumlah sampel output yang ditulis (0..=`MAX_OUTPUT_PER_INPUT`).
    pub fn push(&mut self, input: f32, out: &mut [f32; MAX_OUTPUT_PER_INPUT]) -> usize {
        let current = if input.is_finite() { input } else { 0.0 };
        if !self.primed {
            self.previous = current;
            self.primed = true;
        }

        let mut count = 0usize;
        while self.phase <= 1.0 {
            if count < MAX_OUTPUT_PER_INPUT {
                let value = self.previous + (current - self.previous) * self.phase as f32;
                out[count] = if value.is_finite() { value } else { 0.0 };
                count += 1;
            }
            self.phase += self.step;
        }
        self.phase -= 1.0;
        self.previous = current;
        count
    }

    /// Versi offline: memproses seluruh blok menjadi `Vec` baru.
    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        let mut output = Vec::with_capacity(input.len() + input.len() / 8 + 16);
        let mut scratch = [0.0f32; MAX_OUTPUT_PER_INPUT];
        for &sample in input {
            let count = self.push(sample, &mut scratch);
            output.extend_from_slice(&scratch[..count]);
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_rate_passes_samples_unchanged() {
        let mut resampler = StreamResampler::new(48_000, 48_000);
        let input: Vec<f32> = (0..64).map(|index| index as f32 * 0.25).collect();
        let output = resampler.process(&input);
        assert_eq!(output, input);
    }

    #[test]
    fn downsample_reduces_length() {
        let mut resampler = StreamResampler::new(48_000, 44_100);
        let input = vec![1.0f32; 48_000];
        let output = resampler.process(&input);
        let ratio = output.len() as f64 / input.len() as f64;
        let expected = 44_100.0 / 48_000.0;
        assert!(
            (ratio - expected).abs() < 0.01,
            "rasio {ratio} tidak mendekati {expected}"
        );
    }

    #[test]
    fn upsample_doubles_length() {
        let mut resampler = StreamResampler::new(24_000, 48_000);
        let input: Vec<f32> = (0..100).map(|index| index as f32).collect();
        let output = resampler.process(&input);
        assert!(
            (output.len() as i32 - 200).abs() <= 2,
            "panjang {} bukan sekitar 200",
            output.len()
        );
        // Nilai interpolasi tetap dalam rentang input.
        assert!(output.iter().all(|value| (0.0..=99.0).contains(value)));
    }

    #[test]
    fn odd_rates_keep_length_close() {
        let mut resampler = StreamResampler::new(44_100, 48_000);
        let input = vec![0.5f32; 44_100];
        let output = resampler.process(&input);
        let ratio = output.len() as f64 / input.len() as f64;
        assert!((ratio - 48_000.0 / 44_100.0).abs() < 0.01);
    }
}
