//! Equalizer 8 band berbasis biquad RBJ: peaking, low shelf, dan high shelf.
//!
//! Semua band bekerja per sampel mono tanpa alokasi heap sehingga aman dipanggil
//! dari callback audio. Perubahan koefisien di-crossfade sekitar 10 ms agar
//! tidak menimbulkan klik. Band dengan gain 0 (atau EQ nonaktif) memakai
//! koefisien identitas sehingga sinyal tidak berubah sama sekali.

use serde::{Deserialize, Serialize};

use super::processor::Processor;

/// Jumlah band equalizer.
pub const EQ_BAND_COUNT: usize = 8;

pub const MIN_EQ_FREQUENCY_HZ: f32 = 20.0;
pub const MAX_EQ_FREQUENCY_HZ: f32 = 20_000.0;
pub const MIN_EQ_GAIN_DB: f32 = -12.0;
pub const MAX_EQ_GAIN_DB: f32 = 12.0;
pub const MIN_EQ_Q: f32 = 0.1;
pub const MAX_EQ_Q: f32 = 10.0;
/// Q default untuk band baru (Butterworth untuk shelf).
pub const DEFAULT_EQ_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

const DEFAULT_EQ_ENABLED: bool = true;

/// Lama crossfade koefisien (ms) saat parameter band berubah.
const COEFF_FADE_MS: f32 = 10.0;

fn sanitize(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

/// Jenis filter per band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EqFilterType {
    Peaking,
    LowShelf,
    HighShelf,
}

impl EqFilterType {
    /// Kode ringkas untuk disimpan di atomik.
    pub fn encode(self) -> u8 {
        match self {
            Self::Peaking => 0,
            Self::LowShelf => 1,
            Self::HighShelf => 2,
        }
    }

    /// Kebalikan dari [`EqFilterType::encode`].
    pub fn decode(value: u8) -> Self {
        match value {
            1 => Self::LowShelf,
            2 => Self::HighShelf,
            _ => Self::Peaking,
        }
    }
}

/// Parameter satu band equalizer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqBandParams {
    pub filter_type: EqFilterType,
    pub frequency: f32,
    pub gain_db: f32,
    pub q: f32,
}

impl EqBandParams {
    /// Clamp ke rentang resmi dengan nilai cadangan untuk nilai non-finite.
    pub fn clamped(self, fallback: EqBandParams) -> Self {
        Self {
            filter_type: self.filter_type,
            frequency: sanitize(
                self.frequency,
                MIN_EQ_FREQUENCY_HZ,
                MAX_EQ_FREQUENCY_HZ,
                fallback.frequency,
            ),
            gain_db: sanitize(self.gain_db, MIN_EQ_GAIN_DB, MAX_EQ_GAIN_DB, 0.0),
            q: sanitize(self.q, MIN_EQ_Q, MAX_EQ_Q, fallback.q),
        }
    }
}

/// Band default: low shelf 100 Hz, enam peaking, high shelf 12 kHz.
pub const DEFAULT_EQ_BANDS: [EqBandParams; EQ_BAND_COUNT] = [
    EqBandParams {
        filter_type: EqFilterType::LowShelf,
        frequency: 100.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
    EqBandParams {
        filter_type: EqFilterType::Peaking,
        frequency: 250.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
    EqBandParams {
        filter_type: EqFilterType::Peaking,
        frequency: 500.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
    EqBandParams {
        filter_type: EqFilterType::Peaking,
        frequency: 1_000.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
    EqBandParams {
        filter_type: EqFilterType::Peaking,
        frequency: 2_000.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
    EqBandParams {
        filter_type: EqFilterType::Peaking,
        frequency: 4_000.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
    EqBandParams {
        filter_type: EqFilterType::Peaking,
        frequency: 8_000.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
    EqBandParams {
        filter_type: EqFilterType::HighShelf,
        frequency: 12_000.0,
        gain_db: 0.0,
        q: DEFAULT_EQ_Q,
    },
];

/// Parameter equalizer lengkap, cocok dengan tipe TypeScript (`camelCase`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqParams {
    pub enabled: bool,
    pub bands: [EqBandParams; EQ_BAND_COUNT],
}

impl Default for EqParams {
    fn default() -> Self {
        Self {
            enabled: DEFAULT_EQ_ENABLED,
            bands: DEFAULT_EQ_BANDS,
        }
    }
}

impl EqParams {
    /// Salinan dengan seluruh band di-clamp ke rentang resmi.
    pub fn clamped(self) -> Self {
        let mut bands = self.bands;
        for (index, band) in bands.iter_mut().enumerate() {
            *band = band.clamped(DEFAULT_EQ_BANDS[index]);
        }
        Self {
            enabled: self.enabled,
            bands,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Coeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Coeffs {
    const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };
}

/// Koefisien biquad RBJ untuk satu band. Gain 0 menghasilkan identitas.
fn compute_coefficients(band: &EqBandParams, sample_rate: u32) -> Coeffs {
    if !band.gain_db.is_finite() || band.gain_db.abs() < 1e-6 {
        return Coeffs::IDENTITY;
    }
    let sample_rate = sample_rate.max(1) as f32;
    let nyquist_limit = (sample_rate * 0.45).max(1.0);
    let frequency = band.frequency.clamp(1.0, nyquist_limit);
    let q = band.q.max(MIN_EQ_Q);

    let omega = 2.0 * std::f32::consts::PI * frequency / sample_rate;
    let (sin_omega, cos_omega) = omega.sin_cos();
    let alpha = sin_omega / (2.0 * q);
    let a = 10.0f32.powf(band.gain_db / 40.0);
    let sqrt_a = a.sqrt();

    let (b0, b1, b2, a0, a1, a2) = match band.filter_type {
        EqFilterType::Peaking => (
            1.0 + alpha * a,
            -2.0 * cos_omega,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos_omega,
            1.0 - alpha / a,
        ),
        EqFilterType::LowShelf => (
            a * ((a + 1.0) - (a - 1.0) * cos_omega + 2.0 * sqrt_a * alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_omega),
            a * ((a + 1.0) - (a - 1.0) * cos_omega - 2.0 * sqrt_a * alpha),
            (a + 1.0) + (a - 1.0) * cos_omega + 2.0 * sqrt_a * alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_omega),
            (a + 1.0) + (a - 1.0) * cos_omega - 2.0 * sqrt_a * alpha,
        ),
        EqFilterType::HighShelf => (
            a * ((a + 1.0) + (a - 1.0) * cos_omega + 2.0 * sqrt_a * alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_omega),
            a * ((a + 1.0) + (a - 1.0) * cos_omega - 2.0 * sqrt_a * alpha),
            (a + 1.0) - (a - 1.0) * cos_omega + 2.0 * sqrt_a * alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_omega),
            (a + 1.0) - (a - 1.0) * cos_omega - 2.0 * sqrt_a * alpha,
        ),
    };

    if !a0.is_finite() || a0.abs() < 1e-12 {
        return Coeffs::IDENTITY;
    }
    Coeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

/// Respons magnitudo gabungan seluruh band pada `frequency` (linear, 1.0 = datar).
///
/// Rumus yang sama dipakai kurva SVG di frontend.
pub fn magnitude_response(params: &EqParams, sample_rate: u32, frequency: f32) -> f32 {
    let params = params.clamped();
    if !params.enabled {
        return 1.0;
    }
    let sample_rate = sample_rate.max(1);
    let nyquist = sample_rate as f32 * 0.49;
    let frequency = if frequency.is_finite() {
        frequency.clamp(0.0, nyquist)
    } else {
        0.0
    };
    let omega = 2.0 * std::f32::consts::PI * frequency / sample_rate as f32;
    let (sin_omega, cos_omega) = omega.sin_cos();
    let z1 = (f64::from(cos_omega), -f64::from(sin_omega));
    let z2 = (z1.0 * z1.0 - z1.1 * z1.1, 2.0 * z1.0 * z1.1);

    let mut magnitude = 1.0f64;
    for band in params.bands.iter() {
        if band.gain_db.abs() < 1e-6 {
            continue;
        }
        let coeffs = compute_coefficients(band, sample_rate);
        let numerator = (
            f64::from(coeffs.b0) + f64::from(coeffs.b1) * z1.0 + f64::from(coeffs.b2) * z2.0,
            f64::from(coeffs.b1) * z1.1 + f64::from(coeffs.b2) * z2.1,
        );
        let denominator = (
            1.0 + f64::from(coeffs.a1) * z1.0 + f64::from(coeffs.a2) * z2.0,
            f64::from(coeffs.a1) * z1.1 + f64::from(coeffs.a2) * z2.1,
        );
        let numerator_magnitude = (numerator.0 * numerator.0 + numerator.1 * numerator.1).sqrt();
        let denominator_magnitude =
            (denominator.0 * denominator.0 + denominator.1 * denominator.1).sqrt();
        if numerator_magnitude.is_finite()
            && denominator_magnitude.is_finite()
            && denominator_magnitude > 0.0
        {
            magnitude *= numerator_magnitude / denominator_magnitude;
        }
    }
    magnitude as f32
}

#[derive(Debug, Clone)]
struct Biquad {
    coeffs: Coeffs,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn new(coeffs: Coeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y = self.coeffs.b0 * x + self.z1;
        self.z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        self.z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Satu band dengan dua biquad paralel saat crossfade koefisien.
#[derive(Debug, Clone)]
struct EqBandFilter {
    active: Biquad,
    previous: Biquad,
    fading: bool,
    fade_pos: u32,
    fade_total: u32,
}

impl EqBandFilter {
    fn new() -> Self {
        let identity = Biquad::new(Coeffs::IDENTITY);
        Self {
            active: identity.clone(),
            previous: identity,
            fading: false,
            fade_pos: 0,
            fade_total: 1,
        }
    }

    fn set_coefficients(&mut self, coeffs: Coeffs, fade_len: u32) {
        if coeffs == self.active.coeffs {
            return;
        }
        // Filter lama lanjut memproses state-nya sementara filter baru mulai
        // dari state yang sama; keluarannya di-crossfade.
        self.previous = self.active.clone();
        self.active.coeffs = coeffs;
        self.fading = true;
        self.fade_pos = 0;
        self.fade_total = fade_len.max(1);
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        if !self.fading {
            return self.active.process(input);
        }
        let old = self.previous.process(input);
        let new = self.active.process(input);
        let position = self.fade_pos;
        self.fade_pos += 1;
        if self.fade_pos >= self.fade_total {
            self.fading = false;
        }
        let mix = position as f32 / self.fade_total as f32;
        old + (new - old) * mix
    }

    fn reset(&mut self) {
        self.active.reset();
        self.previous.reset();
        self.fading = false;
        self.fade_pos = 0;
    }
}

fn fade_length(sample_rate: u32) -> u32 {
    let samples = sample_rate.max(1) as f32 * COEFF_FADE_MS / 1000.0;
    if samples.is_finite() && samples >= 1.0 {
        samples.round() as u32
    } else {
        1
    }
}

/// Rangkaian 8 band equalizer.
#[derive(Debug, Clone)]
pub struct EqProcessor {
    sample_rate: u32,
    bands: [EqBandFilter; EQ_BAND_COUNT],
    params: EqParams,
}

impl EqProcessor {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(1),
            bands: std::array::from_fn(|_| EqBandFilter::new()),
            params: EqParams::default(),
        }
    }

    fn target_coeffs(params: &EqParams, band: &EqBandParams, sample_rate: u32) -> Coeffs {
        if params.enabled {
            compute_coefficients(band, sample_rate)
        } else {
            Coeffs::IDENTITY
        }
    }
}

impl Processor for EqProcessor {
    type Params = EqParams;

    fn process(&mut self, samples: &mut [f32]) {
        for sample in samples {
            let mut value = *sample;
            for band in self.bands.iter_mut() {
                value = band.process(value);
            }
            *sample = value;
        }
    }

    fn set_params(&mut self, params: &Self::Params) {
        let next = params.clamped();
        if next == self.params {
            return;
        }
        let fade_len = fade_length(self.sample_rate);
        for (filter, band) in self.bands.iter_mut().zip(next.bands.iter()) {
            let coeffs = Self::target_coeffs(&next, band, self.sample_rate);
            filter.set_coefficients(coeffs, fade_len);
        }
        self.params = next;
    }

    fn reset(&mut self) {
        for band in self.bands.iter_mut() {
            band.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;

    fn single_band(band: EqBandParams) -> EqParams {
        let mut bands = EqParams::default().bands;
        bands[0] = band;
        EqParams {
            enabled: true,
            bands,
        }
    }

    fn sine(frequency: f32, amplitude: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|index| {
                let phase =
                    2.0 * std::f32::consts::PI * frequency * index as f32 / SAMPLE_RATE as f32;
                amplitude * phase.sin()
            })
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|value| value * value).sum::<f32>() / samples.len() as f32).sqrt()
    }

    #[test]
    fn original_flat_params_do_not_change_signal() {
        let params = EqParams::default();
        let mut eq = EqProcessor::new(SAMPLE_RATE);
        eq.set_params(&params);
        let input: Vec<f32> = (0..4_800)
            .map(|index| 0.7 * (index as f32 * 0.037).sin() + 0.1)
            .collect();
        let mut output = input.clone();
        eq.process(&mut output);
        assert_eq!(output, input, "Original/flat harus identitas persis");

        for frequency in [20.0, 100.0, 1_000.0, 10_000.0, 20_000.0] {
            let magnitude = magnitude_response(&params, SAMPLE_RATE, frequency);
            assert!(
                (magnitude - 1.0).abs() < 1e-6,
                "respons datar pada {frequency} Hz: {magnitude}"
            );
        }
    }

    #[test]
    fn bypass_and_zero_gain_bands_leave_signal_untouched() {
        let bypassed = EqParams {
            enabled: false,
            ..single_band(EqBandParams {
                filter_type: EqFilterType::Peaking,
                frequency: 1_000.0,
                gain_db: 9.0,
                q: 2.0,
            })
        };
        assert_eq!(magnitude_response(&bypassed, SAMPLE_RATE, 1_000.0), 1.0);
        let input = sine(1_000.0, 0.5, 2_000);
        let mut eq = EqProcessor::new(SAMPLE_RATE);
        eq.set_params(&bypassed);
        let mut output = input.clone();
        eq.process(&mut output);
        assert_eq!(output, input);

        // Band dengan gain 0 juga tidak mengubah sinyal walau band lain ada.
        let zero_gain = single_band(EqBandParams {
            filter_type: EqFilterType::HighShelf,
            frequency: 8_000.0,
            gain_db: 0.0,
            q: 1.0,
        });
        let mut eq = EqProcessor::new(SAMPLE_RATE);
        eq.set_params(&zero_gain);
        let mut output = input.clone();
        eq.process(&mut output);
        assert_eq!(output, input);
    }

    #[test]
    fn peaking_band_matches_rbj_frequency_response() {
        let params = single_band(EqBandParams {
            filter_type: EqFilterType::Peaking,
            frequency: 1_000.0,
            gain_db: 6.0,
            q: 2.0,
        });
        let peak = magnitude_response(&params, SAMPLE_RATE, 1_000.0);
        assert!(
            (peak - 10f32.powf(6.0 / 20.0)).abs() < 0.01,
            "puncak peaking {peak}"
        );

        let mut eq = EqProcessor::new(SAMPLE_RATE);
        eq.set_params(&params);
        for frequency in [125.0, 1_000.0, 4_000.0] {
            let expected = magnitude_response(&params, SAMPLE_RATE, frequency);
            let input = sine(frequency, 0.25, SAMPLE_RATE as usize / 2);
            let mut output = input.clone();
            eq.reset();
            eq.process(&mut output);
            let settled = &output[output.len() / 2..];
            let measured = rms(settled) / rms(&input[input.len() / 2..]);
            assert!(
                (measured - expected).abs() < 0.05,
                "respons terukur {measured} vs RBJ {expected} pada {frequency} Hz"
            );
        }
    }

    #[test]
    fn low_and_high_shelf_match_rbj_frequency_response() {
        let low_shelf = single_band(EqBandParams {
            filter_type: EqFilterType::LowShelf,
            frequency: 150.0,
            gain_db: 6.0,
            q: DEFAULT_EQ_Q,
        });
        let boosted = 10f32.powf(6.0 / 20.0);
        let low = magnitude_response(&low_shelf, SAMPLE_RATE, 30.0);
        assert!((low - boosted).abs() < 0.05, "low shelf 30 Hz: {low}");
        let low_high = magnitude_response(&low_shelf, SAMPLE_RATE, 5_000.0);
        assert!((low_high - 1.0).abs() < 0.05, "low shelf 5 kHz: {low_high}");

        let high_shelf = single_band(EqBandParams {
            filter_type: EqFilterType::HighShelf,
            frequency: 5_000.0,
            gain_db: -6.0,
            q: DEFAULT_EQ_Q,
        });
        let cut = 10f32.powf(-6.0 / 20.0);
        let high = magnitude_response(&high_shelf, SAMPLE_RATE, 15_000.0);
        assert!((high - cut).abs() < 0.02, "high shelf 15 kHz: {high}");
        let high_low = magnitude_response(&high_shelf, SAMPLE_RATE, 100.0);
        assert!(
            (high_low - 1.0).abs() < 0.03,
            "high shelf 100 Hz: {high_low}"
        );
    }

    #[test]
    fn clamps_parameters_and_serializes_camel_case() {
        let params = EqParams {
            enabled: true,
            bands: std::array::from_fn(|index| {
                if index == 0 {
                    EqBandParams {
                        filter_type: EqFilterType::Peaking,
                        frequency: 5.0,
                        gain_db: 99.0,
                        q: 99.0,
                    }
                } else if index == 1 {
                    EqBandParams {
                        filter_type: EqFilterType::LowShelf,
                        frequency: f32::NAN,
                        gain_db: f32::NAN,
                        q: -5.0,
                    }
                } else {
                    DEFAULT_EQ_BANDS[index]
                }
            }),
        }
        .clamped();
        assert_eq!(params.bands[0].frequency, MIN_EQ_FREQUENCY_HZ);
        assert_eq!(params.bands[0].gain_db, MAX_EQ_GAIN_DB);
        assert_eq!(params.bands[0].q, MAX_EQ_Q);
        assert_eq!(params.bands[1].frequency, DEFAULT_EQ_BANDS[1].frequency);
        assert_eq!(params.bands[1].gain_db, 0.0);
        assert_eq!(params.bands[1].q, MIN_EQ_Q);

        let value = serde_json::to_value(EqParams::default()).expect("serialisasi EQ");
        assert_eq!(value["enabled"], true);
        assert_eq!(value["bands"][0]["filterType"], "lowShelf");
        assert_eq!(value["bands"][7]["filterType"], "highShelf");
        assert!(value["bands"][0].get("gainDb").is_some());
        assert!(value.get("bands").is_some());
    }

    #[test]
    fn coefficient_change_is_crossfaded_without_click() {
        let mut eq = EqProcessor::new(SAMPLE_RATE);
        eq.set_params(&EqParams::default());
        let tone = sine(100.0, 0.5, 4_800);
        // Potong pada fase yang tidak nol agar lompatan gain terlihat bila
        // koefisien berganti tanpa crossfade.
        let split = 2_412;
        let mut output = Vec::with_capacity(tone.len());
        let mut first = tone[..split].to_vec();
        eq.process(&mut first);
        output.extend_from_slice(&first);

        eq.set_params(&single_band(EqBandParams {
            filter_type: EqFilterType::Peaking,
            frequency: 100.0,
            gain_db: 9.0,
            q: 1.0,
        }));
        let mut second = tone[split..].to_vec();
        eq.process(&mut second);
        output.extend_from_slice(&second);

        let max_step = output
            .windows(2)
            .map(|window| (window[1] - window[0]).abs())
            .fold(0.0f32, f32::max);
        // Tanpa crossfade, lompatan 9 dB (>1.8x) pada sinyal 0.5 memberi step
        // sekitar 0.14; dengan crossfade step tetap di bawah 0.08.
        assert!(
            max_step < 0.08,
            "langkah maksimum {max_step} menandakan klik"
        );
    }
}
