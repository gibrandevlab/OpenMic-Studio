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
