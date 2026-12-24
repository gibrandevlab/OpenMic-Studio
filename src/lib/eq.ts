import type { EqBandParams } from "../types";

/** Batas frekuensi kurva equalizer (Hz). */
export const EQ_MIN_FREQUENCY = 20;
export const EQ_MAX_FREQUENCY = 20000;

interface Coefficients {
  b0: number;
  b1: number;
  b2: number;
  a1: number;
  a2: number;
}

const IDENTITY: Coefficients = { b0: 1, b1: 0, b2: 0, a1: 0, a2: 0 };

/**
 * Koefisien biquad RBJ untuk satu band. Rumus ini harus sama dengan
 * `src-tauri/src/dsp/eq.rs` agar kurva di UI cocok dengan respons backend.
 */
export function computeCoefficients(
  band: EqBandParams,
  sampleRate = 48000,
): Coefficients {
  if (!Number.isFinite(band.gainDb) || Math.abs(band.gainDb) < 1e-6) {
    return IDENTITY;
  }
  const rate = Math.max(sampleRate, 1);
  const nyquistLimit = Math.max(rate * 0.45, 1);
  const frequency = Math.min(Math.max(band.frequency, 1), nyquistLimit);
  const q = Math.max(band.q, 0.1);
  const omega = (2 * Math.PI * frequency) / rate;
  const sin = Math.sin(omega);
  const cos = Math.cos(omega);
  const alpha = sin / (2 * q);
  const a = 10 ** (band.gainDb / 40);
  const sqrtA = Math.sqrt(a);

  let b0: number;
  let b1: number;
  let b2: number;
  let a0: number;
  let a1: number;
  let a2: number;

  switch (band.filterType) {
    case "lowShelf":
      b0 = a * (a + 1 - (a - 1) * cos + 2 * sqrtA * alpha);
      b1 = 2 * a * (a - 1 - (a + 1) * cos);
      b2 = a * (a + 1 - (a - 1) * cos - 2 * sqrtA * alpha);
      a0 = a + 1 + (a - 1) * cos + 2 * sqrtA * alpha;
      a1 = -2 * (a - 1 + (a + 1) * cos);
      a2 = a + 1 + (a - 1) * cos - 2 * sqrtA * alpha;
      break;
    case "highShelf":
      b0 = a * (a + 1 + (a - 1) * cos + 2 * sqrtA * alpha);
      b1 = -2 * a * (a - 1 + (a + 1) * cos);
      b2 = a * (a + 1 + (a - 1) * cos - 2 * sqrtA * alpha);
      a0 = a + 1 - (a - 1) * cos + 2 * sqrtA * alpha;
      a1 = 2 * (a - 1 - (a + 1) * cos);
      a2 = a + 1 - (a - 1) * cos - 2 * sqrtA * alpha;
      break;
    case "peaking":
    default:
      b0 = 1 + alpha * a;
      b1 = -2 * cos;
      b2 = 1 - alpha * a;
      a0 = 1 + alpha / a;
      a1 = -2 * cos;
      a2 = 1 - alpha / a;
      break;
  }

  if (!Number.isFinite(a0) || Math.abs(a0) < 1e-12) {
    return IDENTITY;
  }
  return { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 };
}

/** Magnitudo linear satu band pada frekuensi tertentu. */
export function bandMagnitude(
  band: EqBandParams,
  frequency: number,
  sampleRate = 48000,
): number {
  if (!Number.isFinite(band.gainDb) || Math.abs(band.gainDb) < 1e-6) {
    return 1;
  }
  const coeffs = computeCoefficients(band, sampleRate);
  const rate = Math.max(sampleRate, 1);
  const clampedFrequency = Math.min(
    Math.max(Number.isFinite(frequency) ? frequency : 0, 0),
    rate * 0.49,
  );
  const omega = (2 * Math.PI * clampedFrequency) / rate;
  const cos = Math.cos(omega);
  const sin = Math.sin(omega);
  const cos2 = Math.cos(2 * omega);
  const sin2 = Math.sin(2 * omega);

  const numeratorReal = coeffs.b0 + coeffs.b1 * cos + coeffs.b2 * cos2;
  const numeratorImaginary = -(coeffs.b1 * sin + coeffs.b2 * sin2);
  const denominatorReal = 1 + coeffs.a1 * cos + coeffs.a2 * cos2;
  const denominatorImaginary = -(coeffs.a1 * sin + coeffs.a2 * sin2);
  const denominator = Math.hypot(denominatorReal, denominatorImaginary);
  if (!Number.isFinite(denominator) || denominator <= 0) {
    return 1;
  }
  return Math.hypot(numeratorReal, numeratorImaginary) / denominator;
}

/** Respons gabungan seluruh band dalam dB. */
export function magnitudeDb(
  bands: EqBandParams[],
  frequency: number,
  sampleRate = 48000,
  enabled = true,
): number {
  if (!enabled) {
    return 0;
  }
  let magnitude = 1;
  for (const band of bands) {
    magnitude *= bandMagnitude(band, frequency, sampleRate);
  }
  return 20 * Math.log10(Math.max(magnitude, 1e-9));
}

/** Posisi ternormalisasi 0..1 untuk frekuensi pada skala log 20 Hz–20 kHz. */
export function frequencyToRatio(frequency: number): number {
  return (
    Math.log(frequency / EQ_MIN_FREQUENCY) /
    Math.log(EQ_MAX_FREQUENCY / EQ_MIN_FREQUENCY)
  );
}

/** Kebalikan dari {@link frequencyToRatio}. */
export function ratioToFrequency(ratio: number): number {
  return (
    EQ_MIN_FREQUENCY *
    (EQ_MAX_FREQUENCY / EQ_MIN_FREQUENCY) ** Math.min(Math.max(ratio, 0), 1)
  );
}
