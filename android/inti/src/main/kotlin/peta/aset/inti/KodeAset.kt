package peta.aset.inti

/** Kode aset: JENIS-PERANGKAT-URUT, misalnya TNG-07-000045. */
object KodeAset {
    fun buat(jenis: String, kodePerangkat: String, urut: Long): String =
        "$jenis-$kodePerangkat-${urut.toString().padStart(6, '0')}"

    data class Bagian(val jenis: String, val perangkat: String, val urut: Long)

    fun urai(kode: String): Bagian? {
        val b = kode.split('-')
        if (b.size != 3 || b[0].isEmpty() || b[1].isEmpty() || b[2].length < 6) return null
        val urut = b[2].toLongOrNull() ?: return null
        return Bagian(b[0], b[1], urut)
    }
}
