import type { EqBandParams, EqPreset } from "../types";

/** Rentang parameter equalizer (sama dengan backend). */
export const EQ_GAIN_RANGE = { min: -12, max: 12, step: 0.5 };
export const EQ_FREQUENCY_RANGE = { min: 20, max: 20000 };
export const EQ_Q_RANGE = { min: 0.1, max: 10, step: 0.05 };

/** Q default per band. */
export const DEFAULT_EQ_Q = 0.707;

/**
 * Delapan band default: low shelf 100 Hz, enam peaking, high shelf 12 kHz.
 * Frekuensi dan jenis band ini dipakai oleh preset Simple.
 */
export const DEFAULT_EQ_BANDS: EqBandParams[] = [
  { filterType: "lowShelf", frequency: 100, gainDb: 0, q: DEFAULT_EQ_Q },
  { filterType: "peaking", frequency: 250, gainDb: 0, q: DEFAULT_EQ_Q },
  { filterType: "peaking", frequency: 500, gainDb: 0, q: DEFAULT_EQ_Q },
  { filterType: "peaking", frequency: 1000, gainDb: 0, q: DEFAULT_EQ_Q },
  { filterType: "peaking", frequency: 2000, gainDb: 0, q: DEFAULT_EQ_Q },
  { filterType: "peaking", frequency: 4000, gainDb: 0, q: DEFAULT_EQ_Q },
  { filterType: "peaking", frequency: 8000, gainDb: 0, q: DEFAULT_EQ_Q },
  { filterType: "highShelf", frequency: 12000, gainDb: 0, q: DEFAULT_EQ_Q },
];

/**
 * Nilai preset Simple. Urutan gain mengikuti DEFAULT_EQ_BANDS
 * (100 Hz, 250 Hz, 500 Hz, 1 kHz, 2 kHz, 4 kHz, 8 kHz, 12 kHz).
 */
export const EQ_PRESETS: EqPreset[] = [
  { value: "original", label: "Original", gains: [0, 0, 0, 0, 0, 0, 0, 0] },
  { value: "vocal", label: "Vocal", gains: [-2, -1, 1, 3, 2, 1, 0, 0] },
  { value: "podcast", label: "Podcast", gains: [-3, -1, 1, 2, 2, 1, 0, -1] },
  { value: "warm", label: "Warm", gains: [2, 1, 1, 0, 0, -1, -1, -1] },
  { value: "deep", label: "Deep", gains: [4, 2, 1, 0, -1, -1, -1, -1] },
  { value: "bright", label: "Bright", gains: [-1, 0, 0, 1, 2, 3, 4, 3] },
  { value: "gaming", label: "Gaming", gains: [2, 1, 0, -1, 0, 2, 3, 2] },
];

export const EQ_DEFAULT_PRESET = "original";
export const EQ_CUSTOM_VALUE = "custom";
export const EQ_CUSTOM_LABEL = "Kustom";

/** Salinan band default agar state UI tidak berbagi referensi. */
export function createDefaultEqBands(): EqBandParams[] {
  return DEFAULT_EQ_BANDS.map((band) => ({ ...band }));
}
