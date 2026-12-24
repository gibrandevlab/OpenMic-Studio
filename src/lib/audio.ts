/** Pilih sample rate yang paling umum untuk ditampilkan, dengan fallback ke yang tertinggi. */
export function pickSampleRate(sampleRates: number[]): number {
  if (sampleRates.includes(48000)) {
    return 48000;
  }
  if (sampleRates.includes(44100)) {
    return 44100;
  }
  return sampleRates.length > 0 ? Math.max(...sampleRates) : 48000;
}

const HEADPHONE_PATTERN =
  /headphone|headset|earphone|earbud|airpods|in-ear|kepala|telinga/i;

/**
 * Tebakan berbasis nama perangkat: apakah output kemungkinan headphone?
 * Sistem tidak menyediakan flag "headphone" yang portabel, jadi nama tanpa
 * kata kunci headphone dianggap speaker dan memicu peringatan feedback.
 */
export function looksLikeHeadphones(name: string | undefined): boolean {
  return name !== undefined && HEADPHONE_PATTERN.test(name);
}
