//! Kontrak dasar untuk setiap tahap pemrosesan sinyal.

/// Prosesor audio yang bekerja pada blok sampel mono secara in-place.
///
/// Implementasi tidak boleh mengalokasikan memori di dalam [`Processor::process`]
/// karena metode tersebut dipanggil dari callback audio real-time.
pub trait Processor {
    /// Parameter yang dipakai prosesor ini.
    type Params;

    /// Memproses sampel secara in-place. Tahap yang di-bypass tidak mengubah
    /// sampel sama sekali.
    fn process(&mut self, samples: &mut [f32]);

    /// Mengganti parameter. Implementasi wajib meng-clamp nilai ke rentang yang
    /// didukung dan sebaiknya menghindari perhitungan ulang bila tidak berubah.
    fn set_params(&mut self, params: &Self::Params);

    /// Mengosongkan state internal (riwayat filter, envelope, gain).
    fn reset(&mut self);
}
