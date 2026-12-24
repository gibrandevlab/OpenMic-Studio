//! Pemrosesan dinamis: high-pass filter, noise gate, compressor, dan limiter.
//!
//! Semua tahap bekerja per sampel mono dan tidak mengalokasikan memori, sehingga
//! aman dipanggil dari callback audio. Parameter di-clamp ke rentang UI dan
//! nilai non-finite jatuh ke default.

use serde::{Deserialize, Serialize};

use super::eq::{EqParams, EqProcessor};
use super::processor::Processor;
use super::rnnoise::{clamp_mix_percent, RnNoiseProcessor};

/// Rentang frekuensi HPF dalam Hz.
pub const MIN_HPF_HZ: f32 = 40.0;
pub const MAX_HPF_HZ: f32 = 300.0;
pub const DEFAULT_HPF_HZ: f32 = 80.0;

/// Q Butterworth untuk HPF orde dua.
pub const HPF_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Rentang noise gate.
pub const MIN_GATE_THRESHOLD_DB: f32 = -80.0;
pub const MAX_GATE_THRESHOLD_DB: f32 = 0.0;
pub const DEFAULT_GATE_THRESHOLD_DB: f32 = -45.0;
pub const MIN_GATE_ATTACK_MS: f32 = 0.1;
pub const MAX_GATE_ATTACK_MS: f32 = 100.0;
pub const DEFAULT_GATE_ATTACK_MS: f32 = 5.0;
pub const MIN_GATE_RELEASE_MS: f32 = 10.0;
pub const MAX_GATE_RELEASE_MS: f32 = 1000.0;
pub const DEFAULT_GATE_RELEASE_MS: f32 = 100.0;

/// Rentang compressor.
pub const MIN_COMPRESSOR_THRESHOLD_DB: f32 = -60.0;
pub const MAX_COMPRESSOR_THRESHOLD_DB: f32 = 0.0;
pub const DEFAULT_COMPRESSOR_THRESHOLD_DB: f32 = -18.0;
pub const MIN_COMPRESSOR_RATIO: f32 = 1.0;
pub const MAX_COMPRESSOR_RATIO: f32 = 20.0;
pub const DEFAULT_COMPRESSOR_RATIO: f32 = 3.0;
pub const MIN_COMPRESSOR_ATTACK_MS: f32 = 0.1;
pub const MAX_COMPRESSOR_ATTACK_MS: f32 = 100.0;
pub const DEFAULT_COMPRESSOR_ATTACK_MS: f32 = 10.0;
pub const MIN_COMPRESSOR_RELEASE_MS: f32 = 10.0;
pub const MAX_COMPRESSOR_RELEASE_MS: f32 = 1000.0;
pub const DEFAULT_COMPRESSOR_RELEASE_MS: f32 = 100.0;
pub const MIN_COMPRESSOR_MAKEUP_DB: f32 = 0.0;
pub const MAX_COMPRESSOR_MAKEUP_DB: f32 = 24.0;
pub const DEFAULT_COMPRESSOR_MAKEUP_DB: f32 = 0.0;

/// Rentang limiter.
pub const MIN_LIMITER_CEILING_DB: f32 = -12.0;
pub const MAX_LIMITER_CEILING_DB: f32 = 0.0;
pub const DEFAULT_LIMITER_CEILING_DB: f32 = -1.0;

/// Rentang noise reduction (RNNoise).
pub const MIN_RNNOISE_MIX: f32 = 0.0;
pub const MAX_RNNOISE_MIX: f32 = 100.0;
pub const DEFAULT_RNNOISE_MIX: f32 = 100.0;

/// Konstanta waktu release limiter (tidak terekspos di UI).
const LIMITER_RELEASE_MS: f32 = 50.0;

const DEFAULT_HPF_ENABLED: bool = true;
const DEFAULT_RNNOISE_ENABLED: bool = false;
const DEFAULT_GATE_ENABLED: bool = false;
const DEFAULT_COMPRESSOR_ENABLED: bool = false;
const DEFAULT_LIMITER_ENABLED: bool = true;

fn sanitize(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

/// Parameter seluruh rantai efek, cocok dengan tipe TypeScript (`camelCase`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectsParams {
    pub hpf_enabled: bool,
    pub hpf_frequency: f32,
    pub rnnoise_enabled: bool,
    pub rnnoise_mix: f32,
    pub gate_enabled: bool,
    pub gate_threshold: f32,
    pub gate_attack: f32,
    pub gate_release: f32,
    pub compressor_enabled: bool,
    pub compressor_threshold: f32,
    pub compressor_ratio: f32,
    pub compressor_attack: f32,
    pub compressor_release: f32,
    pub compressor_makeup: f32,
    pub limiter_enabled: bool,
    pub limiter_ceiling: f32,
}

impl Default for EffectsParams {
    fn default() -> Self {
        Self {
            hpf_enabled: DEFAULT_HPF_ENABLED,
            hpf_frequency: DEFAULT_HPF_HZ,
            rnnoise_enabled: DEFAULT_RNNOISE_ENABLED,
            rnnoise_mix: DEFAULT_RNNOISE_MIX,
            gate_enabled: DEFAULT_GATE_ENABLED,
            gate_threshold: DEFAULT_GATE_THRESHOLD_DB,
            gate_attack: DEFAULT_GATE_ATTACK_MS,
            gate_release: DEFAULT_GATE_RELEASE_MS,
            compressor_enabled: DEFAULT_COMPRESSOR_ENABLED,
            compressor_threshold: DEFAULT_COMPRESSOR_THRESHOLD_DB,
            compressor_ratio: DEFAULT_COMPRESSOR_RATIO,
            compressor_attack: DEFAULT_COMPRESSOR_ATTACK_MS,
            compressor_release: DEFAULT_COMPRESSOR_RELEASE_MS,
            compressor_makeup: DEFAULT_COMPRESSOR_MAKEUP_DB,
            limiter_enabled: DEFAULT_LIMITER_ENABLED,
            limiter_ceiling: DEFAULT_LIMITER_CEILING_DB,
        }
    }
}

impl EffectsParams {
    /// Mengembalikan salinan dengan semua nilai di-clamp ke rentang resmi.
    pub fn clamped(self) -> Self {
        Self {
            hpf_enabled: self.hpf_enabled,
            hpf_frequency: clamp_hpf_frequency(self.hpf_frequency),
            rnnoise_enabled: self.rnnoise_enabled,
            rnnoise_mix: clamp_mix_percent(self.rnnoise_mix),
            gate_enabled: self.gate_enabled,
            gate_threshold: clamp_gate_threshold(self.gate_threshold),
            gate_attack: clamp_gate_attack(self.gate_attack),
            gate_release: clamp_gate_release(self.gate_release),
            compressor_enabled: self.compressor_enabled,
            compressor_threshold: clamp_compressor_threshold(self.compressor_threshold),
            compressor_ratio: clamp_compressor_ratio(self.compressor_ratio),
            compressor_attack: clamp_compressor_attack(self.compressor_attack),
            compressor_release: clamp_compressor_release(self.compressor_release),
            compressor_makeup: clamp_compressor_makeup(self.compressor_makeup),
            limiter_enabled: self.limiter_enabled,
            limiter_ceiling: clamp_limiter_ceiling(self.limiter_ceiling),
        }
    }
}

pub fn clamp_hpf_frequency(value: f32) -> f32 {
    sanitize(value, MIN_HPF_HZ, MAX_HPF_HZ, DEFAULT_HPF_HZ)
}

pub fn clamp_gate_threshold(value: f32) -> f32 {
    sanitize(
        value,
        MIN_GATE_THRESHOLD_DB,
        MAX_GATE_THRESHOLD_DB,
        DEFAULT_GATE_THRESHOLD_DB,
    )
}

pub fn clamp_gate_attack(value: f32) -> f32 {
    sanitize(
        value,
        MIN_GATE_ATTACK_MS,
        MAX_GATE_ATTACK_MS,
        DEFAULT_GATE_ATTACK_MS,
    )
}

pub fn clamp_gate_release(value: f32) -> f32 {
    sanitize(
        value,
        MIN_GATE_RELEASE_MS,
        MAX_GATE_RELEASE_MS,
        DEFAULT_GATE_RELEASE_MS,
    )
}

pub fn clamp_compressor_threshold(value: f32) -> f32 {
    sanitize(
        value,
        MIN_COMPRESSOR_THRESHOLD_DB,
        MAX_COMPRESSOR_THRESHOLD_DB,
        DEFAULT_COMPRESSOR_THRESHOLD_DB,
    )
}

pub fn clamp_compressor_ratio(value: f32) -> f32 {
    sanitize(
        value,
        MIN_COMPRESSOR_RATIO,
        MAX_COMPRESSOR_RATIO,
        DEFAULT_COMPRESSOR_RATIO,
    )
}

pub fn clamp_compressor_attack(value: f32) -> f32 {
    sanitize(
        value,
        MIN_COMPRESSOR_ATTACK_MS,
        MAX_COMPRESSOR_ATTACK_MS,
        DEFAULT_COMPRESSOR_ATTACK_MS,
    )
}

pub fn clamp_compressor_release(value: f32) -> f32 {
    sanitize(
        value,
        MIN_COMPRESSOR_RELEASE_MS,
        MAX_COMPRESSOR_RELEASE_MS,
        DEFAULT_COMPRESSOR_RELEASE_MS,
    )
}

pub fn clamp_compressor_makeup(value: f32) -> f32 {
    sanitize(
        value,
        MIN_COMPRESSOR_MAKEUP_DB,
        MAX_COMPRESSOR_MAKEUP_DB,
        DEFAULT_COMPRESSOR_MAKEUP_DB,
    )
}

pub fn clamp_limiter_ceiling(value: f32) -> f32 {
    sanitize(
        value,
        MIN_LIMITER_CEILING_DB,
        MAX_LIMITER_CEILING_DB,
        DEFAULT_LIMITER_CEILING_DB,
    )
}

fn db_to_linear(db: f32) -> f32 {
    10.0f32.powf(db / 20.0)
}

/// Koefisien smoothing satu-pole untuk sample rate dan konstanta waktu (ms).
fn time_coefficient(sample_rate: u32, time_ms: f32) -> f32 {
    if sample_rate == 0 || time_ms <= 0.0 || !time_ms.is_finite() {
        return 1.0;
    }
    let samples = f64::from(sample_rate) * f64::from(time_ms) / 1000.0;
    if samples <= 0.0 {
        1.0
    } else {
        (1.0 - (-1.0 / samples).exp()) as f32
    }
}

/// State filter high-pass orde dua (RBJ, Butterworth).
#[derive(Debug, Clone)]
pub struct HighPassFilter {
    sample_rate: u32,
    frequency: f32,
    enabled: bool,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl HighPassFilter {
    pub fn new(sample_rate: u32) -> Self {
        let mut filter = Self {
            sample_rate: sample_rate.max(1),
            frequency: DEFAULT_HPF_HZ,
            enabled: DEFAULT_HPF_ENABLED,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.update_coefficients();
        filter
    }

    fn update_coefficients(&mut self) {
        // Jaga cutoff tetap di bawah Nyquist agar koefisien selalu valid.
        let nyquist_limit = self.sample_rate as f32 * 0.45;
        let frequency = self.frequency.clamp(1.0, nyquist_limit.max(1.0));
        let w0 = 2.0 * std::f32::consts::PI * frequency / self.sample_rate as f32;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * HPF_Q);
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cos_w0) / 2.0) / a0;
        self.b1 = (-(1.0 + cos_w0)) / a0;
        self.b2 = ((1.0 + cos_w0) / 2.0) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
}

impl Processor for HighPassFilter {
    type Params = (bool, f32);

    fn process(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        for sample in samples {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            let y = self.b0 * x + self.z1;
            self.z1 = self.b1 * x - self.a1 * y + self.z2;
            self.z2 = self.b2 * x - self.a2 * y;
            if y.is_finite() {
                *sample = y;
            } else {
                self.z1 = 0.0;
                self.z2 = 0.0;
                *sample = 0.0;
            }
        }
    }

    fn set_params(&mut self, params: &Self::Params) {
        let (enabled, frequency_hz) = *params;
        let frequency = clamp_hpf_frequency(frequency_hz);
        if enabled != self.enabled {
            self.reset();
        }
        self.enabled = enabled;
        if (frequency - self.frequency).abs() > f32::EPSILON {
            self.frequency = frequency;
            self.update_coefficients();
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// State noise gate dengan detektor envelope dan smoothing gain.
#[derive(Debug, Clone)]
pub struct NoiseGate {
    sample_rate: u32,
    threshold_lin: f32,
    attack_coeff: f32,
    release_coeff: f32,
    enabled: bool,
    env: f32,
    gain: f32,
    params: (f32, f32, f32),
}

impl NoiseGate {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1);
        let mut gate = Self {
            sample_rate,
            threshold_lin: 0.0,
            attack_coeff: time_coefficient(sample_rate, DEFAULT_GATE_ATTACK_MS),
            release_coeff: time_coefficient(sample_rate, DEFAULT_GATE_RELEASE_MS),
            enabled: DEFAULT_GATE_ENABLED,
            env: 0.0,
            gain: 0.0,
            params: (f32::NAN, f32::NAN, f32::NAN),
        };
        gate.set_params(&(
            DEFAULT_GATE_ENABLED,
            DEFAULT_GATE_THRESHOLD_DB,
            DEFAULT_GATE_ATTACK_MS,
            DEFAULT_GATE_RELEASE_MS,
        ));
        gate
    }
}

impl Processor for NoiseGate {
    type Params = (bool, f32, f32, f32);

    fn process(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        for sample in samples {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            let rectified = x.abs();
            let env_coeff = if rectified > self.env {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.env += (rectified - self.env) * env_coeff;
            let target = if self.env >= self.threshold_lin {
                1.0
            } else {
                0.0
            };
            let gain_coeff = if target > self.gain {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.gain += (target - self.gain) * gain_coeff;
            let y = x * self.gain;
            *sample = if y.is_finite() { y } else { 0.0 };
        }
    }

    fn set_params(&mut self, params: &Self::Params) {
        let (enabled, threshold_db, attack_ms, release_ms) = *params;
        let threshold_db = clamp_gate_threshold(threshold_db);
        let attack_ms = clamp_gate_attack(attack_ms);
        let release_ms = clamp_gate_release(release_ms);
        let next = (threshold_db, attack_ms, release_ms);
        if enabled == self.enabled && next == self.params {
            return;
        }
        if enabled != self.enabled {
            self.reset();
        }
        self.enabled = enabled;
        self.threshold_lin = db_to_linear(threshold_db);
        self.attack_coeff = time_coefficient(self.sample_rate, attack_ms);
        self.release_coeff = time_coefficient(self.sample_rate, release_ms);
        self.params = next;
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.gain = 0.0;
    }
}

/// State compressor feed-forward dengan detektor peak dan makeup gain.
#[derive(Debug, Clone)]
pub struct Compressor {
    sample_rate: u32,
    threshold_db: f32,
    ratio: f32,
    makeup_lin: f32,
    attack_coeff: f32,
    release_coeff: f32,
    enabled: bool,
    env: f32,
    gain: f32,
    params: (f32, f32, f32, f32, f32),
}

impl Compressor {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1);
        Self {
            sample_rate,
            threshold_db: DEFAULT_COMPRESSOR_THRESHOLD_DB,
            ratio: DEFAULT_COMPRESSOR_RATIO,
            makeup_lin: db_to_linear(DEFAULT_COMPRESSOR_MAKEUP_DB),
            attack_coeff: time_coefficient(sample_rate, DEFAULT_COMPRESSOR_ATTACK_MS),
            release_coeff: time_coefficient(sample_rate, DEFAULT_COMPRESSOR_RELEASE_MS),
            enabled: DEFAULT_COMPRESSOR_ENABLED,
            env: 0.0,
            gain: 1.0,
            params: (
                DEFAULT_COMPRESSOR_THRESHOLD_DB,
                DEFAULT_COMPRESSOR_RATIO,
                DEFAULT_COMPRESSOR_ATTACK_MS,
                DEFAULT_COMPRESSOR_RELEASE_MS,
                DEFAULT_COMPRESSOR_MAKEUP_DB,
            ),
        }
    }

    fn desired_gain(&self, env: f32) -> f32 {
        if env <= 0.0 {
            return self.makeup_lin;
        }
        let level_db = 20.0 * env.log10();
        let reduction_db = if level_db > self.threshold_db {
            (self.threshold_db - level_db) * (1.0 - 1.0 / self.ratio)
        } else {
            0.0
        };
        self.makeup_lin * db_to_linear(reduction_db)
    }
}

impl Processor for Compressor {
    type Params = (bool, f32, f32, f32, f32, f32);

    fn process(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        for sample in samples {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            let rectified = x.abs();
            let env_coeff = if rectified > self.env {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.env += (rectified - self.env) * env_coeff;
            let desired = self.desired_gain(self.env);
            let gain_coeff = if desired < self.gain {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.gain += (desired - self.gain) * gain_coeff;
            let y = x * self.gain;
            *sample = if y.is_finite() { y } else { 0.0 };
        }
    }

    fn set_params(&mut self, params: &Self::Params) {
        let (enabled, threshold_db, ratio, attack_ms, release_ms, makeup_db) = *params;
        let threshold_db = clamp_compressor_threshold(threshold_db);
        let ratio = clamp_compressor_ratio(ratio);
        let attack_ms = clamp_compressor_attack(attack_ms);
        let release_ms = clamp_compressor_release(release_ms);
        let makeup_db = clamp_compressor_makeup(makeup_db);
        let next = (threshold_db, ratio, attack_ms, release_ms, makeup_db);
        if enabled == self.enabled && next == self.params {
            return;
        }
        if enabled != self.enabled {
            self.reset();
        }
        self.enabled = enabled;
        self.threshold_db = threshold_db;
        self.ratio = ratio;
        self.makeup_lin = db_to_linear(makeup_db);
        self.attack_coeff = time_coefficient(self.sample_rate, attack_ms);
        self.release_coeff = time_coefficient(self.sample_rate, release_ms);
        self.params = next;
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.gain = 1.0;
    }
}

/// Limiter dengan attack instan dan release tetap; output dijamin tidak
/// melebihi ceiling.
#[derive(Debug, Clone)]
pub struct Limiter {
    ceiling_lin: f32,
    release_coeff: f32,
    enabled: bool,
    gain: f32,
}

impl Limiter {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            ceiling_lin: db_to_linear(DEFAULT_LIMITER_CEILING_DB),
            release_coeff: time_coefficient(sample_rate, LIMITER_RELEASE_MS),
            enabled: DEFAULT_LIMITER_ENABLED,
            gain: 1.0,
        }
    }
}

impl Processor for Limiter {
    type Params = (bool, f32);

    fn process(&mut self, samples: &mut [f32]) {
        if !self.enabled {
            return;
        }
        for sample in samples {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            let peak = x.abs();
            let target = if peak > self.ceiling_lin && peak > 0.0 {
                self.ceiling_lin / peak
            } else {
                1.0
            };
            if target < self.gain {
                self.gain = target;
            } else {
                self.gain += (target - self.gain) * self.release_coeff;
            }
            let y = x * self.gain;
            *sample = if y.is_finite() { y } else { 0.0 };
        }
    }

    fn set_params(&mut self, params: &Self::Params) {
        let (enabled, ceiling_db) = *params;
        let ceiling_db = clamp_limiter_ceiling(ceiling_db);
        if enabled != self.enabled {
            self.reset();
        }
        self.enabled = enabled;
        self.ceiling_lin = db_to_linear(ceiling_db);
    }

    fn reset(&mut self) {
        self.gain = 1.0;
    }
}

/// Rantai efek sesuai urutan sampel: HPF → RNNoise → gate → EQ → compressor → limiter.
#[derive(Debug, Clone)]
pub struct DynamicsChain {
    hpf: HighPassFilter,
    rnnoise: RnNoiseProcessor,
    gate: NoiseGate,
    eq: EqProcessor,
    compressor: Compressor,
    limiter: Limiter,
}

impl DynamicsChain {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1);
        Self {
            hpf: HighPassFilter::new(sample_rate),
            rnnoise: RnNoiseProcessor::new(sample_rate),
            gate: NoiseGate::new(sample_rate),
            eq: EqProcessor::new(sample_rate),
            compressor: Compressor::new(sample_rate),
            limiter: Limiter::new(sample_rate),
        }
    }

    pub fn set_effects(&mut self, params: &EffectsParams) {
        let params = params.clamped();
        self.hpf
            .set_params(&(params.hpf_enabled, params.hpf_frequency));
        self.rnnoise
            .set_params(&(params.rnnoise_enabled, params.rnnoise_mix));
        self.gate.set_params(&(
            params.gate_enabled,
            params.gate_threshold,
            params.gate_attack,
            params.gate_release,
        ));
        self.compressor.set_params(&(
            params.compressor_enabled,
            params.compressor_threshold,
            params.compressor_ratio,
            params.compressor_attack,
            params.compressor_release,
            params.compressor_makeup,
        ));
        self.limiter
            .set_params(&(params.limiter_enabled, params.limiter_ceiling));
    }

    /// Mengatur parameter equalizer yang berada di antara gate dan compressor.
    pub fn set_eq(&mut self, params: &EqParams) {
        self.eq.set_params(params);
    }
}

impl Processor for DynamicsChain {
    type Params = EffectsParams;

    fn process(&mut self, samples: &mut [f32]) {
        Processor::process(&mut self.hpf, samples);
        Processor::process(&mut self.rnnoise, samples);
        Processor::process(&mut self.gate, samples);
        Processor::process(&mut self.eq, samples);
        Processor::process(&mut self.compressor, samples);
        Processor::process(&mut self.limiter, samples);
    }

    fn set_params(&mut self, params: &Self::Params) {
        self.set_effects(params);
    }

    fn reset(&mut self) {
        Processor::reset(&mut self.hpf);
        Processor::reset(&mut self.rnnoise);
        Processor::reset(&mut self.gate);
        Processor::reset(&mut self.eq);
        Processor::reset(&mut self.compressor);
        Processor::reset(&mut self.limiter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;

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
    fn clamps_all_parameters_to_supported_ranges() {
        let params = EffectsParams {
            hpf_frequency: 1_000.0,
            gate_threshold: -200.0,
            gate_attack: 0.0,
            gate_release: 5_000.0,
            compressor_threshold: 10.0,
            compressor_ratio: 100.0,
            compressor_attack: 0.0,
            compressor_release: 0.0,
            compressor_makeup: 99.0,
            limiter_ceiling: 3.0,
            ..EffectsParams::default()
        }
        .clamped();
        assert_eq!(params.hpf_frequency, MAX_HPF_HZ);
        assert_eq!(params.gate_threshold, MIN_GATE_THRESHOLD_DB);
        assert_eq!(params.gate_attack, MIN_GATE_ATTACK_MS);
        assert_eq!(params.gate_release, MAX_GATE_RELEASE_MS);
        assert_eq!(params.compressor_threshold, MAX_COMPRESSOR_THRESHOLD_DB);
        assert_eq!(params.compressor_ratio, MAX_COMPRESSOR_RATIO);
        assert_eq!(params.compressor_attack, MIN_COMPRESSOR_ATTACK_MS);
        assert_eq!(params.compressor_release, MIN_COMPRESSOR_RELEASE_MS);
        assert_eq!(params.compressor_makeup, MAX_COMPRESSOR_MAKEUP_DB);
        assert_eq!(params.limiter_ceiling, MAX_LIMITER_CEILING_DB);

        let non_finite = EffectsParams {
            hpf_frequency: f32::NAN,
            gate_threshold: f32::INFINITY,
            compressor_ratio: f32::NAN,
            limiter_ceiling: f32::NEG_INFINITY,
            ..EffectsParams::default()
        }
        .clamped();
        assert_eq!(non_finite.hpf_frequency, DEFAULT_HPF_HZ);
        assert_eq!(non_finite.gate_threshold, DEFAULT_GATE_THRESHOLD_DB);
        assert_eq!(non_finite.compressor_ratio, DEFAULT_COMPRESSOR_RATIO);
        assert_eq!(non_finite.limiter_ceiling, DEFAULT_LIMITER_CEILING_DB);
    }

    #[test]
    fn effects_params_serialize_as_camel_case() {
        let value = serde_json::to_value(EffectsParams::default()).expect("serialisasi efek");
        assert_eq!(value["hpfEnabled"], true);
        assert_eq!(value["hpfFrequency"], DEFAULT_HPF_HZ);
        assert_eq!(value["rnnoiseEnabled"], false);
        assert_eq!(value["rnnoiseMix"], DEFAULT_RNNOISE_MIX);
        assert_eq!(value["gateThreshold"], DEFAULT_GATE_THRESHOLD_DB);
        assert_eq!(value["gateAttack"], DEFAULT_GATE_ATTACK_MS);
        assert_eq!(value["gateRelease"], DEFAULT_GATE_RELEASE_MS);
        assert_eq!(value["compressorRatio"], DEFAULT_COMPRESSOR_RATIO);
        assert_eq!(value["compressorMakeup"], DEFAULT_COMPRESSOR_MAKEUP_DB);
        assert_eq!(value["limiterCeiling"], DEFAULT_LIMITER_CEILING_DB);
        assert!(value.get("hpf_frequency").is_none());
    }

    #[test]
    fn high_pass_filter_attenuates_30_hz() {
        let mut hpf = HighPassFilter::new(SAMPLE_RATE);
        hpf.set_params(&(true, DEFAULT_HPF_HZ));
        let input = sine(30.0, 0.5, SAMPLE_RATE as usize);
        let mut output = input.clone();
        hpf.process(&mut output);
        // Buang transien awal filter.
        let settled = &output[SAMPLE_RATE as usize / 2..];
        let ratio = rms(settled) / rms(&input[SAMPLE_RATE as usize / 2..]);
        assert!(ratio < 0.3, "HPF harus meredam 30 Hz, rasio RMS {ratio}");
    }

    #[test]
    fn high_pass_filter_passes_1_khz() {
        let mut hpf = HighPassFilter::new(SAMPLE_RATE);
        hpf.set_params(&(true, DEFAULT_HPF_HZ));
        let input = sine(1_000.0, 0.5, SAMPLE_RATE as usize);
        let mut output = input.clone();
        hpf.process(&mut output);
        let settled = &output[SAMPLE_RATE as usize / 2..];
        let ratio = rms(settled) / rms(&input[SAMPLE_RATE as usize / 2..]);
        assert!(
            (ratio - 1.0).abs() < 0.02,
            "HPF harus melewatkan 1 kHz, rasio RMS {ratio}"
        );
    }

    #[test]
    fn high_pass_filter_bypass_leaves_samples_untouched() {
        let mut hpf = HighPassFilter::new(SAMPLE_RATE);
        hpf.set_params(&(false, DEFAULT_HPF_HZ));
        let input = sine(30.0, 0.5, 1_000);
        let mut output = input.clone();
        hpf.process(&mut output);
        assert_eq!(output, input);
    }

    #[test]
    fn noise_gate_closes_below_threshold() {
        let mut gate = NoiseGate::new(SAMPLE_RATE);
        gate.set_params(&(true, -20.0, 1.0, 10.0));
        // Sinyal -34 dBFS jauh di bawah ambang -20 dBFS.
        let mut output = sine(1_000.0, 0.02, SAMPLE_RATE as usize / 2);
        gate.process(&mut output);
        let tail = &output[output.len() - 1_000..];
        let peak = tail.iter().fold(0.0f32, |acc, value| acc.max(value.abs()));
        assert!(peak < 1e-3, "gate harus menutup, puncak sisa {peak}");
    }

    #[test]
    fn noise_gate_opens_for_signal_above_threshold() {
        let mut gate = NoiseGate::new(SAMPLE_RATE);
        gate.set_params(&(true, -20.0, 1.0, 10.0));
        let input = sine(1_000.0, 0.5, SAMPLE_RATE as usize / 10);
        let mut output = input.clone();
        gate.process(&mut output);
        let tail = &output[output.len() / 2..];
        let ratio = rms(tail) / rms(&input[input.len() / 2..]);
        assert!(ratio > 0.9, "gate harus terbuka, rasio RMS {ratio}");

        // Setelah sinyal turun di bawah ambang, gate menutup kembali.
        let mut quiet = sine(1_000.0, 0.02, SAMPLE_RATE as usize / 2);
        gate.process(&mut quiet);
        let tail = &quiet[quiet.len() - 1_000..];
        let peak = tail.iter().fold(0.0f32, |acc, value| acc.max(value.abs()));
        assert!(peak < 1e-3, "gate harus menutup lagi, puncak sisa {peak}");
    }

    #[test]
    fn compressor_reduces_gain_above_threshold() {
        let mut compressor = Compressor::new(SAMPLE_RATE);
        compressor.set_params(&(true, -20.0, 4.0, 5.0, 50.0, 0.0));
        let input = sine(1_000.0, 1.0, SAMPLE_RATE as usize);
        let mut output = input.clone();
        compressor.process(&mut output);
        let settled = &output[SAMPLE_RATE as usize / 2..];
        let ratio = rms(settled) / rms(&input[SAMPLE_RATE as usize / 2..]);
        // Input 0 dBFS, threshold -20 dB, rasio 4:1 → sekitar -15 dBFS (-0.75).
        let expected = 10.0f32.powf(-15.0 / 20.0);
        assert!(
            (ratio - expected).abs() < 0.05,
            "rasio kompresi {ratio}, perkiraan {expected}"
        );
    }

    #[test]
    fn limiter_never_exceeds_ceiling() {
        let mut limiter = Limiter::new(SAMPLE_RATE);
        limiter.set_params(&(true, -6.0));
        let ceiling = db_to_linear(-6.0);
        let mut output = sine(1_000.0, 1.5, SAMPLE_RATE as usize / 10);
        limiter.process(&mut output);
        let peak = output
            .iter()
            .fold(0.0f32, |acc, value| acc.max(value.abs()));
        assert!(
            peak <= ceiling + 1e-6,
            "puncak {peak} melebihi ceiling {ceiling}"
        );
    }

    #[test]
    fn chain_respects_limiter_ceiling_and_bypass() {
        let params = EffectsParams {
            limiter_ceiling: -3.0,
            ..EffectsParams::default()
        };
        let ceiling = db_to_linear(-3.0);
        let mut chain = DynamicsChain::new(SAMPLE_RATE);
        chain.set_params(&params);
        let mut output = sine(200.0, 2.0, SAMPLE_RATE as usize / 4);
        chain.process(&mut output);
        let peak = output
            .iter()
            .fold(0.0f32, |acc, value| acc.max(value.abs()));
        assert!(peak <= ceiling + 1e-6, "puncak {peak} > ceiling {ceiling}");

        // Semua tahap di-bypass → sampel tidak berubah.
        let bypassed = EffectsParams {
            hpf_enabled: false,
            rnnoise_enabled: false,
            gate_enabled: false,
            compressor_enabled: false,
            limiter_enabled: false,
            ..EffectsParams::default()
        };
        let mut chain = DynamicsChain::new(SAMPLE_RATE);
        chain.set_params(&bypassed);
        let input = sine(100.0, 1.5, 2_000);
        let mut output = input.clone();
        chain.process(&mut output);
        assert_eq!(output, input);
    }
}
