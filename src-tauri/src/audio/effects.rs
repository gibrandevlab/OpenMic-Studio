//! State efek yang dibagi antara thread kontrol (UI) dan callback audio.
//!
//! Semua parameter disimpan sebagai atomik agar callback audio dapat membaca
//! snapshot tanpa lock dan tanpa alokasi.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::dsp::dynamics::EffectsParams;

/// Parameter efek dalam bentuk atomik.
#[derive(Debug, Default)]
pub struct SharedEffects {
    hpf_enabled: AtomicBool,
    hpf_frequency_bits: AtomicU32,
    gate_enabled: AtomicBool,
    gate_threshold_bits: AtomicU32,
    gate_attack_bits: AtomicU32,
    gate_release_bits: AtomicU32,
    compressor_enabled: AtomicBool,
    compressor_threshold_bits: AtomicU32,
    compressor_ratio_bits: AtomicU32,
    compressor_attack_bits: AtomicU32,
    compressor_release_bits: AtomicU32,
    compressor_makeup_bits: AtomicU32,
    limiter_enabled: AtomicBool,
    limiter_ceiling_bits: AtomicU32,
}

impl SharedEffects {
    /// Membuat state dari parameter (di-clamp) tertentu.
    pub fn new(params: &EffectsParams) -> Self {
        let shared = Self::default();
        shared.apply(params);
        shared
    }

    /// Menyimpan parameter yang sudah di-clamp dan mengembalikan nilai yang
    /// benar-benar dipakai.
    pub fn apply(&self, params: &EffectsParams) -> EffectsParams {
        let clamped = params.clamped();
        self.hpf_enabled
            .store(clamped.hpf_enabled, Ordering::Relaxed);
        self.hpf_frequency_bits
            .store(clamped.hpf_frequency.to_bits(), Ordering::Relaxed);
        self.gate_enabled
            .store(clamped.gate_enabled, Ordering::Relaxed);
        self.gate_threshold_bits
            .store(clamped.gate_threshold.to_bits(), Ordering::Relaxed);
        self.gate_attack_bits
            .store(clamped.gate_attack.to_bits(), Ordering::Relaxed);
        self.gate_release_bits
            .store(clamped.gate_release.to_bits(), Ordering::Relaxed);
        self.compressor_enabled
            .store(clamped.compressor_enabled, Ordering::Relaxed);
        self.compressor_threshold_bits
            .store(clamped.compressor_threshold.to_bits(), Ordering::Relaxed);
        self.compressor_ratio_bits
            .store(clamped.compressor_ratio.to_bits(), Ordering::Relaxed);
        self.compressor_attack_bits
            .store(clamped.compressor_attack.to_bits(), Ordering::Relaxed);
        self.compressor_release_bits
            .store(clamped.compressor_release.to_bits(), Ordering::Relaxed);
        self.compressor_makeup_bits
            .store(clamped.compressor_makeup.to_bits(), Ordering::Relaxed);
        self.limiter_enabled
            .store(clamped.limiter_enabled, Ordering::Relaxed);
        self.limiter_ceiling_bits
            .store(clamped.limiter_ceiling.to_bits(), Ordering::Relaxed);
        clamped
    }

    /// Membaca snapshot konsisten untuk dipakai satu blok audio.
    pub fn snapshot(&self) -> EffectsParams {
        EffectsParams {
            hpf_enabled: self.hpf_enabled.load(Ordering::Relaxed),
            hpf_frequency: f32::from_bits(self.hpf_frequency_bits.load(Ordering::Relaxed)),
            gate_enabled: self.gate_enabled.load(Ordering::Relaxed),
            gate_threshold: f32::from_bits(self.gate_threshold_bits.load(Ordering::Relaxed)),
            gate_attack: f32::from_bits(self.gate_attack_bits.load(Ordering::Relaxed)),
            gate_release: f32::from_bits(self.gate_release_bits.load(Ordering::Relaxed)),
            compressor_enabled: self.compressor_enabled.load(Ordering::Relaxed),
            compressor_threshold: f32::from_bits(
                self.compressor_threshold_bits.load(Ordering::Relaxed),
            ),
            compressor_ratio: f32::from_bits(self.compressor_ratio_bits.load(Ordering::Relaxed)),
            compressor_attack: f32::from_bits(self.compressor_attack_bits.load(Ordering::Relaxed)),
            compressor_release: f32::from_bits(
                self.compressor_release_bits.load(Ordering::Relaxed),
            ),
            compressor_makeup: f32::from_bits(self.compressor_makeup_bits.load(Ordering::Relaxed)),
            limiter_enabled: self.limiter_enabled.load(Ordering::Relaxed),
            limiter_ceiling: f32::from_bits(self.limiter_ceiling_bits.load(Ordering::Relaxed)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_effects_clamps_and_roundtrips() {
        let shared = SharedEffects::new(&EffectsParams {
            hpf_frequency: 999.0,
            limiter_ceiling: 3.0,
            gate_attack: 0.0,
            ..EffectsParams::default()
        });
        let snapshot = shared.snapshot();
        assert_eq!(snapshot.hpf_frequency, 300.0);
        assert_eq!(snapshot.limiter_ceiling, 0.0);
        assert_eq!(snapshot.gate_attack, 0.1);
        assert_eq!(
            snapshot.compressor_ratio,
            EffectsParams::default().compressor_ratio
        );
    }

    #[test]
    fn shared_effects_defaults_match_effects_params() {
        let shared = SharedEffects::default();
        assert_eq!(
            shared.apply(&EffectsParams::default()),
            EffectsParams::default()
        );
        let snapshot = shared.snapshot();
        assert!(snapshot.hpf_enabled);
        assert!(!snapshot.gate_enabled);
        assert!(!snapshot.compressor_enabled);
        assert!(snapshot.limiter_enabled);
    }
}
