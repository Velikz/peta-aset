package peta.aset.inti

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.RandomAccessFile
import java.security.MessageDigest

/** Antrean perubahan yang belum terkirim. [mutasi] sudah lengkap untuk dikirim. */
data class MutasiTertunda(val mutasi: Mutasi)

/** Foto yang belum selesai diunggah. */
data class FotoTertunda(
    val id: String,
    val asetId: String,
    val berkas: File,
    val sha256: String,
    val ukuran: Long,
    val diterima: Long,
)

/**
 * Penyimpanan lokal di HP. Aplikasi Android memakai Room; uji memakai
 * versi di memori.
 */
interface Gudang {
    suspend fun antrean(batas: Int): List<MutasiTertunda>
    /** Hapus mutasi yang sudah selesai dari antrean, catat rev atau pesan galat. */
    suspend fun catatHasil(hasil: List<HasilMutasi>)
    suspend fun fotoTertunda(): List<FotoTertunda>
    suspend fun catatProgresFoto(id: String, diterima: Long, selesai: Boolean)
    suspend fun kursor(): Long
    /** Terapkan perubahan dari server lalu simpan kursor baru, sebaiknya dalam satu transaksi. */
    suspend fun terapkan(paket: PaketPerubahan)
}

data class Laporan(
    val terkirim: Int = 0,
    val ditolak: List<String> = emptyList(),
    val fotoTerkirim: Int = 0,
    val fotoTertunda: Int = 0,
    val diterima: Int = 0,
)

/**
 * Satu putaran sinkron:
 * 1. kirim antrean mutasi (berulang sampai kosong),
 * 2. unggah foto per potongan, melanjutkan dari posisi terakhir,
 * 3. ambil perubahan dari server sejak kursor terakhir.
 *
 * Aman diulang kapan saja: server mengabaikan mutasi yang sudah pernah diterima.
 */
class Sinkronisasi(
    private val klien: KlienServer,
    private val gudang: Gudang,
    private val ukuranPotongan: Int = 512 * 1024,
) {
    suspend fun jalankan(): Laporan = withContext(Dispatchers.IO) {
        var laporan = kirimAntrean()
        laporan = unggahFoto(laporan)
        tarikPerubahan(laporan)
    }

    private suspend fun kirimAntrean(): Laporan {
        var terkirim = 0
        val ditolak = mutableListOf<String>()
        while (true) {
            val antrean = gudang.antrean(100)
            if (antrean.isEmpty()) break
            val hasil = klien.kirim(antrean.map { it.mutasi })
            gudang.catatHasil(hasil)
            terkirim += hasil.count { it.selesai }
            hasil.filter { it.status == "ditolak" }.forEach { ditolak += it.pesan ?: "Ditolak server" }
            // Bila server tidak menjawab semua (seharusnya tidak terjadi), hentikan supaya tidak berputar.
            if (hasil.size < antrean.size) break
        }
        return Laporan(terkirim = terkirim, ditolak = ditolak)
    }

    private suspend fun unggahFoto(laporan: Laporan): Laporan {
        var selesai = 0
        var tertunda = 0
        for (f in gudang.fotoTertunda()) {
            try {
                if (unggahSatu(f)) selesai++ else tertunda++
            } catch (e: GalatServer) {
                // 409 karena aset belum ada: coba lagi di putaran berikutnya.
                if (e.kode == 409 || e.kode >= 500) tertunda++ else throw e
            }
        }
        return laporan.copy(fotoTerkirim = selesai, fotoTertunda = tertunda)
    }

    /** true bila foto selesai terunggah. */
    private suspend fun unggahSatu(f: FotoTertunda): Boolean {
        if (!f.berkas.exists()) return false
        var mulai = klien.statusFoto(f.id).let { s ->
            if (s.selesai) {
                gudang.catatProgresFoto(f.id, f.ukuran, true)
                return true
            }
            s.diterima
        }
        RandomAccessFile(f.berkas, "r").use { raf ->
            var percobaan = 0
            while (mulai < f.ukuran) {
                val panjang = minOf(ukuranPotongan.toLong(), f.ukuran - mulai).toInt()
                val data = ByteArray(panjang)
                raf.seek(mulai)
                raf.readFully(data)
                val status = try {
                    klien.unggahPotongan(f.id, f.asetId, f.sha256, f.ukuran, mulai, data)
                } catch (e: GalatServer) {
                    val posisi = e.diterima
                    if (e.kode == 409 && posisi != null && percobaan++ < 3) {
                        // Server punya posisi lain (misalnya setelah putus atau hash salah): lanjut dari sana.
                        mulai = posisi
                        continue
                    }
                    throw e
                }
                mulai = status.diterima
                gudang.catatProgresFoto(f.id, mulai, status.selesai)
                if (status.selesai) return true
            }
        }
        return false
    }

    private suspend fun tarikPerubahan(laporan: Laporan): Laporan {
        var sejak = gudang.kursor()
        var diterima = 0
        while (true) {
            val paket = klien.perubahan(sejak)
            gudang.terapkan(paket)
            diterima += paket.aset.size
            if (!paket.lagi || paket.sampai <= sejak) break
            sejak = paket.sampai
        }
        return laporan.copy(diterima = diterima)
    }
}

object Hash {
    fun sha256(berkas: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        berkas.inputStream().use { input ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                md.update(buf, 0, n)
            }
        }
        return md.digest().joinToString("") { "%02x".format(it) }
    }
}
