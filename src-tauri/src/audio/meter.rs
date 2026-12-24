//! Perhitungan level meter: peak dan RMS dalam dBFS, peak hold, dan indikator
//! clipping.
//!
//! Modul ini murni (tidak menyentuh cpal/thread) sehingga mudah diuji. Nilai
//! amplitudo yang masuk adalah amplitudo ternormalisasi `[0.0, 1.0+]`; lantai
//! dBFS dibatasi [`FLOOR_DB`] (-60 dB).

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Lantai level dalam dBFS.
pub const FLOOR_DB: f32 = -60.0;

/// Lama nilai puncak ditahan sebelum mengikuti level saat ini.
pub const PEAK_HOLD: Duration = Duration::from_millis(1500);

/// Lama indikator clipping tetap menyala setelah sampel terakhir menyentuh
/// full scale.
pub const CLIP_HOLD: Duration = Duration::from_millis(1500);

/// Ambang amplitudo yang dianggap clipping (mendekati full scale).
pub const CLIP_THRESHOLD: f32 = 0.999;

/// Data meter yang dikirim ke UI lewat event `meter` (±30 FPS).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterPayload {
    pub peak_db: f32,
    pub rms_db: f32,
    pub peak_hold_db: f32,
    pub clipping: bool,
}

impl MeterPayload {
    /// Kondisi hening (semua level di lantai dBFS, tanpa clipping).
    pub const SILENT: Self = Self {
        peak_db: FLOOR_DB,
        rms_db: FLOOR_DB,
        peak_hold_db: FLOOR_DB,
        clipping: false,
    };
}

/// Mengubah amplitudo ternormalisasi menjadi dBFS dengan lantai [`FLOOR_DB`].
///
/// Nilai nol, negatif, NaN, dan tak hingga dipetakan ke lantai. Amplitudo di
/// atas 1.0 menghasilkan dB positif (melewati 0 dBFS) agar clipping terlihat.
pub fn amplitude_to_db(amplitude: f32) -> f32 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return FLOOR_DB;
    }
    let db = 20.0 * amplitude.log10();
    if db < FLOOR_DB {
        FLOOR_DB
    } else {
        db
    }
}

/// Memproses blok level berurutan menjadi pembacaan meter dengan peak hold dan
/// indikator clipping yang ditahan.
#[derive(Debug)]
pub struct MeterProcessor {
    peak_hold_db: f32,
    hold_until: Option<Instant>,
    clip_until: Option<Instant>,
}

impl Default for MeterProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl MeterProcessor {
    pub fn new() -> Self {
        Self {
            peak_hold_db: FLOOR_DB,
            hold_until: None,
            clip_until: None,
        }
    }

    /// Memperbarui meter dengan amplitudo peak/RMS satu blok pada waktu `now`.
    pub fn update(&mut self, peak: f32, rms: f32, clipped: bool, now: Instant) -> MeterPayload {
        let peak_db = amplitude_to_db(peak);
        let rms_db = amplitude_to_db(rms);

        if clipped {
            self.clip_until = Some(now + CLIP_HOLD);
        }
        let clipping = match self.clip_until {
            Some(until) if now < until => true,
            Some(_) => {
                self.clip_until = None;
                false
            }
            None => false,
        };

        // Pertahankan puncak selama PEAK_HOLD setelah puncak terakhir; setelah
        // itu nilai mengikuti level saat ini.
        let hold_expired = self.hold_until.is_none_or(|until| now >= until);
        if peak_db >= self.peak_hold_db || hold_expired {
            self.peak_hold_db = peak_db;
            self.hold_until = Some(now + PEAK_HOLD);
        }

        MeterPayload {
            peak_db,
            rms_db,
            peak_hold_db: self.peak_hold_db,
            clipping,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.01,
            "actual {actual}, expected {expected}"
        );
    }

    #[test]
    fn amplitude_to_db_converts_common_levels() {
        assert_close(amplitude_to_db(1.0), 0.0);
        assert_close(amplitude_to_db(0.5), -6.0206);
        assert_close(amplitude_to_db(0.1), -20.0);
    }

    #[test]
    fn amplitude_to_db_clamps_floor_and_handles_invalid() {
        assert_eq!(amplitude_to_db(0.0), FLOOR_DB);
        assert_eq!(amplitude_to_db(1e-6), FLOOR_DB);
        assert_eq!(amplitude_to_db(-0.5), FLOOR_DB);
        assert_eq!(amplitude_to_db(f32::NAN), FLOOR_DB);
        assert_eq!(amplitude_to_db(f32::INFINITY), FLOOR_DB);
    }

    #[test]
    fn peak_hold_holds_for_one_and_a_half_seconds() {
        let start = Instant::now();
        let mut meter = MeterProcessor::new();

        let first = meter.update(0.5, 0.25, false, start);
        assert_close(first.peak_db, -6.0206);
        assert_close(first.rms_db, -12.0412);
        assert_close(first.peak_hold_db, -6.0206);

        // Masih dalam jendela tahan: puncak lama dipertahankan.
        let held = meter.update(0.01, 0.005, false, start + Duration::from_millis(1400));
        assert_close(held.peak_db, -40.0);
        assert_close(held.peak_hold_db, -6.0206);

        // Lewat 1,5 detik: peak hold mengikuti level saat ini.
        let released = meter.update(0.01, 0.005, false, start + Duration::from_millis(1600));
        assert_close(released.peak_hold_db, -40.0);
    }

    #[test]
    fn peak_hold_rises_to_new_peak_and_restarts_window() {
        let start = Instant::now();
        let mut meter = MeterProcessor::new();

        meter.update(0.25, 0.1, false, start);
        let higher = meter.update(0.5, 0.1, false, start + Duration::from_millis(1000));
        assert_close(higher.peak_hold_db, -6.0206);

        // 1,4 detik setelah puncak baru (2,4 detik dari awal) masih ditahan.
        let held = meter.update(0.0, 0.0, false, start + Duration::from_millis(2400));
        assert_close(held.peak_hold_db, -6.0206);
    }

    #[test]
    fn clipping_latches_and_expires() {
        let start = Instant::now();
        let mut meter = MeterProcessor::new();

        let hit = meter.update(1.0, 0.5, true, start);
        assert!(hit.clipping);
        assert_close(hit.peak_db, 0.0);

        let still = meter.update(0.0, 0.0, false, start + Duration::from_millis(1000));
        assert!(still.clipping);

        let cleared = meter.update(0.0, 0.0, false, start + Duration::from_millis(1600));
        assert!(!cleared.clipping);
        assert_eq!(cleared.peak_db, FLOOR_DB);
        assert_eq!(cleared.rms_db, FLOOR_DB);
    }

    #[test]
    fn payload_serializes_as_camel_case() {
        let payload = MeterPayload {
            peak_db: -6.0,
            rms_db: -12.0,
            peak_hold_db: -3.0,
            clipping: true,
        };
        let value = serde_json::to_value(payload).expect("serialisasi MeterPayload");
        assert_eq!(value["peakDb"], -6.0);
        assert_eq!(value["rmsDb"], -12.0);
        assert_eq!(value["peakHoldDb"], -3.0);
        assert_eq!(value["clipping"], true);
        assert!(value.get("peak_db").is_none());
    }
}
