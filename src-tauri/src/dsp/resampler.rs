//! Resampler monitor: membaca sampel input ber-rate input dari ring buffer dan
//! menghasilkannya pada rate output dengan interpolasi linier.
//!
//! Selisih clock input/output dikompensasi dengan menggeser rasio resampling
//! secara perlahan berdasarkan tingkat keterisian ring buffer. Dengan begitu
//! antrean dijaga di sekitar target dan latensi tidak tumbuh tanpa batas.

use ringbuf::traits::Consumer;

/// Target keterisian ring buffer dalam milidetik (pada rate input).
pub const TARGET_FILL_MS: f64 = 20.0;

/// Koreksi rasio maksimum untuk mengompensasi drift clock (±1%).
pub const MAX_DRIFT_CORRECTION: f64 = 0.01;

/// Penguatan proporsional pengendali drift.
pub const DRIFT_GAIN: f64 = 0.02;

/// Hasil satu pemrosesan blok.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResampleReport {
    /// Jumlah frame output yang diisi senyap karena input habis.
    pub underrun_frames: usize,
}

/// Resampler stateful untuk satu stream monitor.
#[derive(Debug, Clone)]
pub struct MonitorResampler {
    input_rate: u32,
    output_rate: u32,
    base_step: f64,
    target_fill: usize,
    prefill_fill: usize,
    step: f64,
    correction: f64,
    position: f64,
    current: f32,
    next: f32,
    primed: bool,
}

impl MonitorResampler {
    /// Membuat resampler untuk rate input dan output yang diberikan.
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        let input_rate = input_rate.max(1);
        let output_rate = output_rate.max(1);
        let base_step = f64::from(input_rate) / f64::from(output_rate);
        let target_fill = ((f64::from(input_rate) * TARGET_FILL_MS) / 1000.0).round() as usize;
        let target_fill = target_fill.max(2);
        Self {
            input_rate,
            output_rate,
            base_step,
            target_fill,
            prefill_fill: target_fill,
            step: base_step,
            correction: 0.0,
            position: 0.0,
            current: 0.0,
            next: 0.0,
            primed: false,
        }
    }

    /// Rate input yang dipakai resampler.
    pub fn input_rate(&self) -> u32 {
        self.input_rate
    }

    /// Rate output yang dipakai resampler.
    pub fn output_rate(&self) -> u32 {
        self.output_rate
    }

    /// Target keterisian ring buffer dalam sampel input.
    pub fn target_fill(&self) -> usize {
        self.target_fill
    }

    /// Langkah resampling efektif saat ini (sampel input per sampel output).
    pub fn step(&self) -> f64 {
        self.step
    }

    /// Koreksi drift relatif yang sedang diterapkan.
    pub fn correction(&self) -> f64 {
        self.correction
    }

    /// Apakah resampler sedang memiliki sampel untuk diinterpolasi.
    pub fn is_primed(&self) -> bool {
        self.primed
    }

    /// Jumlah sampel input yang sedang ditahan untuk interpolasi berikutnya.
    pub fn held_samples(&self) -> usize {
        if self.primed {
            2
        } else {
            0
        }
    }

    /// Menyesuaikan langkah resampling berdasarkan keterisian ring buffer.
    ///
    /// Dipanggil sekali per blok output. Bila isi di atas target (input lebih
    /// cepat), langkah diperbesar; bila di bawah target, langkah diperkecil.
    pub fn update_step(&mut self, fill: usize) {
        let error = (fill as f64 - self.target_fill as f64) / self.target_fill as f64;
        self.correction = (DRIFT_GAIN * error).clamp(-MAX_DRIFT_CORRECTION, MAX_DRIFT_CORRECTION);
        self.step = self.base_step * (1.0 + self.correction);
    }

    /// Mengosongkan state interpolasi tanpa mengubah parameter rate.
    pub fn reset(&mut self) {
        self.step = self.base_step;
        self.correction = 0.0;
        self.position = 0.0;
        self.current = 0.0;
        self.next = 0.0;
        self.primed = false;
    }

    /// Mengisi `out` dengan hasil resampling dari `consumer`.
    ///
    /// Bila input belum mencapai prefill, atau habis di tengah blok, sisa blok
    /// diisi nol. Startup/prefill tidak dihitung sebagai underrun; kekurangan
    /// setelah resampler aktif dihitung di [`ResampleReport`].
    pub fn process<C>(&mut self, consumer: &mut C, out: &mut [f32]) -> ResampleReport
    where
        C: Consumer<Item = f32>,
    {
        if out.is_empty() {
            return ResampleReport::default();
        }

        if !self.primed {
            if consumer.occupied_len() < self.prefill_fill {
                out.fill(0.0);
                return ResampleReport::default();
            }
            let (Some(first), Some(second)) = (consumer.try_pop(), consumer.try_pop()) else {
                out.fill(0.0);
                return ResampleReport::default();
            };
            self.current = first;
            self.next = second;
            self.position = 0.0;
            self.primed = true;
        }

        for (index, slot) in out.iter_mut().enumerate() {
            while self.position >= 1.0 {
                match consumer.try_pop() {
                    Some(sample) => {
                        self.current = self.next;
                        self.next = sample;
                        self.position -= 1.0;
                    }
                    None => {
                        self.primed = false;
                        out[index..].fill(0.0);
                        return ResampleReport {
                            underrun_frames: out.len() - index,
                        };
                    }
                }
            }
            let interpolated = self.current + (self.next - self.current) * self.position as f32;
            *slot = if interpolated.is_finite() {
                interpolated
            } else {
                0.0
            };
            self.position += self.step;
        }

        ResampleReport::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ringbuf::{
        traits::{Observer, Producer, Split},
        HeapRb,
    };

    fn ring(input_rate: u32) -> (ringbuf::HeapProd<f32>, ringbuf::HeapCons<f32>) {
        let capacity = ((input_rate as usize) / 5).max(64);
        let (prod, cons) = HeapRb::<f32>::new(capacity).split();
        (prod, cons)
    }

    fn push_ramp(prod: &mut ringbuf::HeapProd<f32>, start: usize, count: usize) {
        for index in start..start + count {
            prod.try_push(index as f32)
                .expect("kapasitas test cukup untuk ramp");
        }
    }

    #[test]
    fn same_rate_passes_samples_through() {
        let (mut prod, mut cons) = ring(1_000);
        let mut resampler = MonitorResampler::new(1_000, 1_000);
        let target = resampler.target_fill();
        assert_eq!(target, 20);
        push_ramp(&mut prod, 0, target + 5);
        resampler.update_step(target);
        assert_eq!(resampler.step(), 1.0);

        let mut out = [0.0f32; 10];
        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 0);
        assert_eq!(out, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);

        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 0);
        assert_eq!(
            out,
            [10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0]
        );
    }

    #[test]
    fn upsampling_interpolates_between_samples() {
        let (mut prod, mut cons) = ring(48_000);
        let mut resampler = MonitorResampler::new(48_000, 96_000);
        let target = resampler.target_fill();
        push_ramp(&mut prod, 0, target);
        resampler.update_step(target);
        assert_eq!(resampler.step(), 0.5);

        let mut out = [0.0f32; 8];
        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 0);
        assert_eq!(out, [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5]);
    }

    #[test]
    fn downsampling_skips_input_samples() {
        let (mut prod, mut cons) = ring(96_000);
        let mut resampler = MonitorResampler::new(96_000, 48_000);
        let target = resampler.target_fill();
        push_ramp(&mut prod, 0, target);
        resampler.update_step(target);
        assert_eq!(resampler.step(), 2.0);

        let mut out = [0.0f32; 8];
        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 0);
        assert_eq!(out, [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0]);
    }

    #[test]
    fn prefill_returns_silence_without_counting_underrun() {
        let (mut prod, mut cons) = ring(1_000);
        let mut resampler = MonitorResampler::new(1_000, 1_000);
        resampler.update_step(0);
        push_ramp(&mut prod, 0, 5);
        let mut out = [1.0f32; 8];
        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 0);
        assert_eq!(out, [0.0; 8]);
        assert!(!resampler.is_primed());
    }

    #[test]
    fn underrun_fills_remainder_with_silence_and_recovers() {
        let (mut prod, mut cons) = ring(1_000);
        let mut resampler = MonitorResampler::new(1_000, 1_000);
        let target = resampler.target_fill();
        push_ramp(&mut prod, 0, target);
        resampler.update_step(target);

        let mut out = [1.0f32; 10];
        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 0);
        assert_eq!(out, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);

        // Tersisa 9 sampel (11..19) dan state interpolasi menunjuk ke sampel 10.
        // Blok 20 frame akan menghabiskan input setelah 9 frame.
        let mut out = [1.0f32; 20];
        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 11);
        assert_eq!(
            out[..9],
            [10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0]
        );
        assert_eq!(out[9..], [0.0; 11]);
        assert!(!resampler.is_primed());

        push_ramp(&mut prod, 0, target);
        resampler.update_step(target);
        let mut out = [1.0f32; 10];
        let report = resampler.process(&mut cons, &mut out);
        assert_eq!(report.underrun_frames, 0);
        assert_eq!(out, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    }

    struct Simulation {
        max_latency_ms: f64,
        last_latency_ms: f64,
        underruns: usize,
        dropped: usize,
        correction: f64,
    }

    fn simulate(
        input_rate: u32,
        output_rate: u32,
        drift: f64,
        seconds: usize,
        block: usize,
    ) -> Simulation {
        let capacity = (input_rate as usize / 5).max(64);
        let (mut prod, mut cons) = HeapRb::<f32>::new(capacity).split();
        let mut resampler = MonitorResampler::new(input_rate, output_rate);
        let blocks = seconds * (output_rate as usize / block);
        let mut out = vec![0.0f32; block];
        let mut produced = 0.0f64;
        let mut fractional = 0.0f64;
        let mut underruns = 0usize;
        let mut dropped = 0usize;
        let mut max_latency_ms = 0.0f64;
        let mut last_latency_ms = 0.0f64;
        let samples_per_block =
            f64::from(input_rate) * (1.0 + drift) * block as f64 / f64::from(output_rate);

        for _ in 0..blocks {
            let wanted = samples_per_block + fractional;
            let count = wanted.floor() as usize;
            fractional = wanted - count as f64;
            for _ in 0..count {
                if prod.try_push((produced % 48_000.0) as f32).is_err() {
                    dropped += 1;
                }
                produced += 1.0;
            }

            resampler.update_step(cons.occupied_len());
            underruns += resampler.process(&mut cons, &mut out).underrun_frames;
            let buffered = cons.occupied_len() + resampler.held_samples();
            let latency_ms = buffered as f64 * 1000.0 / f64::from(input_rate);
            max_latency_ms = max_latency_ms.max(latency_ms);
            last_latency_ms = latency_ms;
        }

        Simulation {
            max_latency_ms,
            last_latency_ms,
            underruns,
            dropped,
            correction: resampler.correction(),
        }
    }

    #[test]
    fn drift_controller_keeps_fill_and_latency_bounded() {
        // Simulasi 10 menit pada 8 kHz: clock input lebih cepat 1000 ppm.
        let result = simulate(8_000, 8_000, 0.001, 600, 80);
        assert_eq!(
            result.dropped, 0,
            "drift 1000 ppm harus tertangani tanpa drop"
        );
        assert_eq!(
            result.underruns, 0,
            "drift 1000 ppm harus tertangani tanpa underrun"
        );
        assert!(
            result.max_latency_ms < TARGET_FILL_MS + 5.0,
            "latensi maksimum {} ms terlalu tinggi",
            result.max_latency_ms
        );
        assert!(
            result.last_latency_ms < TARGET_FILL_MS + 5.0,
            "latensi akhir {} ms tidak stabil",
            result.last_latency_ms
        );
        assert!(result.correction > 0.0 && result.correction < 0.002);
    }

    #[test]
    fn rate_conversion_with_drift_stays_bounded() {
        // Input 16 kHz + 700 ppm → output 8 kHz selama 2 menit.
        let down = simulate(16_000, 8_000, 0.0007, 120, 80);
        assert_eq!(down.dropped, 0);
        assert_eq!(down.underruns, 0);
        assert!(down.max_latency_ms < TARGET_FILL_MS + 5.0);
        assert!(down.correction > 0.0 && down.correction < 0.002);

        // Input 8 kHz - 400 ppm → output 16 kHz selama 2 menit.
        let up = simulate(8_000, 16_000, -0.0004, 120, 160);
        assert_eq!(up.dropped, 0);
        assert_eq!(up.underruns, 0);
        assert!(up.max_latency_ms < TARGET_FILL_MS + 5.0);
        assert!(up.correction < 0.0 && up.correction > -0.002);
    }
}
