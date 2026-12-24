//! Gain dan volume dengan smoothing satu-pole agar perubahan parameter tidak
//! menimbulkan klik.

/// Batas bawah gain mikrofon dalam dB.
pub const MIN_GAIN_DB: f32 = -24.0;

/// Batas atas gain mikrofon dalam dB.
pub const MAX_GAIN_DB: f32 = 24.0;

/// Gain default (0 dB).
pub const DEFAULT_GAIN_DB: f32 = 0.0;

/// Volume monitor default dalam persen.
pub const DEFAULT_MONITOR_VOLUME_PERCENT: f32 = 80.0;

/// Konstanta waktu smoothing gain/volume.
pub const SMOOTHING_TIME_MS: f32 = 10.0;

/// Membatasi gain ke rentang yang didukung. Nilai tidak finite menjadi default.
pub fn clamp_gain_db(gain_db: f32) -> f32 {
    if gain_db.is_finite() {
        gain_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB)
    } else {
        DEFAULT_GAIN_DB
    }
}

/// Mengubah gain dB ke faktor linier.
pub fn db_to_linear(gain_db: f32) -> f32 {
    10.0f32.powf(clamp_gain_db(gain_db) / 20.0)
}

/// Membatasi volume persen ke `0..=100`. Nilai tidak finite menjadi nol.
pub fn clamp_volume_percent(percent: f32) -> f32 {
    if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

/// Mengubah volume persen ke faktor linier `0.0..=1.0`.
pub fn percent_to_linear(percent: f32) -> f32 {
    clamp_volume_percent(percent) / 100.0
}

/// Koefisien smoothing satu-pole untuk sample rate dan konstanta waktu tertentu.
pub fn smoothing_coefficient(sample_rate: u32, time_ms: f32) -> f32 {
    if sample_rate == 0 || time_ms <= 0.0 || !time_ms.is_finite() {
        return 1.0;
    }
    let samples = sample_rate.max(1) as f32 * time_ms / 1000.0;
    if samples <= 0.0 {
        1.0
    } else {
        1.0 - (-1.0 / samples).exp()
    }
}

/// Penguat yang bergerak mulus menuju target linier.
#[derive(Debug, Clone, Copy)]
pub struct SmoothedGain {
    current: f64,
    target: f64,
    coefficient: f64,
}

impl SmoothedGain {
    /// Membuat penguat dengan nilai awal `initial` pada sample rate tertentu.
    pub fn new(initial: f32, sample_rate: u32, time_ms: f32) -> Self {
        let initial = f64::from(sanitize_gain(initial));
        let coefficient = if sample_rate == 0 || time_ms <= 0.0 || !time_ms.is_finite() {
            1.0
        } else {
            1.0 - (-1.0 / (f64::from(sample_rate) * f64::from(time_ms) / 1000.0)).exp()
        };
        Self {
            current: initial,
            target: initial,
            coefficient,
        }
    }

    /// Mengatur target baru; nilai saat ini tidak langsung melompat.
    pub fn set_target(&mut self, target: f32) {
        self.target = f64::from(sanitize_gain(target));
    }

    /// Memanggil target saat ini.
    pub fn target(&self) -> f32 {
        self.target as f32
    }

    /// Nilai gain saat ini.
    pub fn current(&self) -> f32 {
        self.current as f32
    }

    /// Memajukan satu sampel dan mengembalikan gain yang dipakai.
    pub fn next_sample(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.coefficient;
        self.current as f32
    }

    /// Menyamakan nilai saat ini dengan target (mis. saat stream mulai/hening).
    pub fn snap(&mut self) {
        self.current = self.target;
    }
}

fn sanitize_gain(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "actual {actual}, expected {expected}"
        );
    }

    #[test]
    fn gain_db_conversion_matches_reference_values() {
        assert_close(db_to_linear(0.0), 1.0);
        assert_close(db_to_linear(6.0206), 2.0);
        assert_close(db_to_linear(-6.0206), 0.5);
        assert_close(db_to_linear(24.0), 15.848_932);
        assert_close(db_to_linear(-24.0), 0.063_095_73);
    }

    #[test]
    fn gain_clamps_to_supported_range() {
        assert_eq!(clamp_gain_db(-100.0), MIN_GAIN_DB);
        assert_eq!(clamp_gain_db(100.0), MAX_GAIN_DB);
        assert_eq!(clamp_gain_db(f32::NAN), DEFAULT_GAIN_DB);
        assert_eq!(clamp_gain_db(f32::INFINITY), DEFAULT_GAIN_DB);
    }

    #[test]
    fn volume_percent_maps_to_linear_and_clamps() {
        assert_eq!(clamp_volume_percent(-5.0), 0.0);
        assert_eq!(clamp_volume_percent(150.0), 100.0);
        assert_eq!(clamp_volume_percent(f32::NAN), 0.0);
        assert_close(percent_to_linear(80.0), 0.8f32);
    }

    #[test]
    fn gain_smoothing_is_gradual_and_reaches_target() {
        let mut gain = SmoothedGain::new(1.0, 48_000, SMOOTHING_TIME_MS);
        gain.set_target(db_to_linear(24.0));
        let target = gain.target();

        let first = gain.next_sample();
        assert!(first > 1.0);
        assert!(first < 1.0 + (target - 1.0) * 0.01);

        let mut previous = first;
        for _ in 0..9_999 {
            let next = gain.next_sample();
            assert!(next >= previous, "gain harus naik monoton");
            previous = next;
        }
        assert!((previous - target).abs() < 1e-6);
    }

    #[test]
    fn gain_smoothing_falls_monotonically() {
        let mut gain = SmoothedGain::new(1.0, 48_000, SMOOTHING_TIME_MS);
        gain.set_target(db_to_linear(-24.0));
        let mut previous = gain.current();
        for _ in 0..9_999 {
            let next = gain.next_sample();
            assert!(next <= previous);
            previous = next;
        }
        assert!((previous - gain.target()).abs() < 1e-6);
    }

    #[test]
    fn smoothing_handles_zero_sample_rate_and_snaps() {
        let mut gain = SmoothedGain::new(1.0, 0, SMOOTHING_TIME_MS);
        gain.set_target(2.0);
        assert_eq!(gain.next_sample(), 2.0);
        gain.set_target(0.5);
        gain.snap();
        assert_eq!(gain.current(), 0.5);
    }
}
