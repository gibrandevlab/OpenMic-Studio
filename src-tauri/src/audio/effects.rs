//! State efek yang dibagi antara thread kontrol (UI) dan callback audio.
//!
//! Semua parameter disimpan sebagai atomik agar callback audio dapat membaca
//! snapshot tanpa lock dan tanpa alokasi.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

use crate::dsp::dynamics::EffectsParams;
use crate::dsp::eq::{EqBandParams, EqFilterType, EqParams, EQ_BAND_COUNT};

/// Parameter efek dalam bentuk atomik.
#[derive(Debug, Default)]
pub struct SharedEffects {
    hpf_enabled: AtomicBool,
    hpf_frequency_bits: AtomicU32,
    rnnoise_enabled: AtomicBool,
    rnnoise_mix_bits: AtomicU32,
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
        self.rnnoise_enabled
            .store(clamped.rnnoise_enabled, Ordering::Relaxed);
        self.rnnoise_mix_bits
            .store(clamped.rnnoise_mix.to_bits(), Ordering::Relaxed);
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
            rnnoise_enabled: self.rnnoise_enabled.load(Ordering::Relaxed),
            rnnoise_mix: f32::from_bits(self.rnnoise_mix_bits.load(Ordering::Relaxed)),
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

/// Satu band equalizer dalam bentuk atomik.
#[derive(Debug, Default)]
struct SharedEqBand {
    filter_type: AtomicU8,
    frequency_bits: AtomicU32,
    gain_db_bits: AtomicU32,
    q_bits: AtomicU32,
}

impl SharedEqBand {
    fn apply(&self, band: &EqBandParams) {
        self.filter_type
            .store(band.filter_type.encode(), Ordering::Relaxed);
        self.frequency_bits
            .store(band.frequency.to_bits(), Ordering::Relaxed);
        self.gain_db_bits
            .store(band.gain_db.to_bits(), Ordering::Relaxed);
        self.q_bits.store(band.q.to_bits(), Ordering::Relaxed);
    }

    fn snapshot(&self) -> EqBandParams {
        EqBandParams {
            filter_type: EqFilterType::decode(self.filter_type.load(Ordering::Relaxed)),
            frequency: f32::from_bits(self.frequency_bits.load(Ordering::Relaxed)),
            gain_db: f32::from_bits(self.gain_db_bits.load(Ordering::Relaxed)),
            q: f32::from_bits(self.q_bits.load(Ordering::Relaxed)),
        }
    }
}

/// Parameter equalizer dalam bentuk atomik agar callback audio bebas lock.
#[derive(Debug)]
pub struct SharedEq {
    enabled: AtomicBool,
    bands: [SharedEqBand; EQ_BAND_COUNT],
}

impl SharedEq {
    /// Membuat state dari parameter (di-clamp) tertentu.
    pub fn new(params: &EqParams) -> Self {
        let shared = Self {
            enabled: AtomicBool::new(false),
            bands: std::array::from_fn(|_| SharedEqBand::default()),
        };
        shared.apply(params);
        shared
    }

    /// Menyimpan parameter yang sudah di-clamp dan mengembalikan nilai yang
    /// benar-benar dipakai.
    pub fn apply(&self, params: &EqParams) -> EqParams {
        let clamped = params.clamped();
        self.enabled.store(clamped.enabled, Ordering::Relaxed);
        for (slot, band) in self.bands.iter().zip(clamped.bands.iter()) {
            slot.apply(band);
        }
        clamped
    }

    /// Membaca snapshot konsisten untuk dipakai satu blok audio.
    pub fn snapshot(&self) -> EqParams {
        EqParams {
            enabled: self.enabled.load(Ordering::Relaxed),
            bands: std::array::from_fn(|index| self.bands[index].snapshot()),
        }
    }
}

impl Default for SharedEq {
    fn default() -> Self {
        Self::new(&EqParams::default())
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

    #[test]
    fn shared_eq_clamps_and_roundtrips() {
        let mut bands = EqParams::default().bands;
        bands[0] = EqBandParams {
            filter_type: EqFilterType::Peaking,
            frequency: 99_999.0,
            gain_db: -99.0,
            q: 0.0,
        };
        bands[7].filter_type = EqFilterType::LowShelf;
        let shared = SharedEq::new(&EqParams {
            enabled: false,
            bands,
        });
        let snapshot = shared.snapshot();
        assert!(!snapshot.enabled);
        assert_eq!(snapshot.bands[0].frequency, 20_000.0);
        assert_eq!(snapshot.bands[0].gain_db, -12.0);
        assert_eq!(snapshot.bands[0].q, 0.1);
        assert_eq!(snapshot.bands[0].filter_type, EqFilterType::Peaking);
        assert_eq!(snapshot.bands[7].filter_type, EqFilterType::LowShelf);
    }

    #[test]
    fn shared_eq_defaults_match_eq_params() {
        let shared = SharedEq::default();
        let snapshot = shared.snapshot();
        assert_eq!(snapshot, EqParams::default());
        assert!(snapshot.enabled);
        assert!(snapshot.bands.iter().all(|band| band.gain_db == 0.0));
    }
}
