package peta.aset.inti

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/** Format JSON yang sama dengan server (lihat docs/api.md). */
val JsonPeta = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    encodeDefaults = true
}

@Serializable
data class Bidang(
    val kunci: String,
    val label: String,
    val tipe: String,
    val wajib: Boolean = false,
    val pilihan: List<String> = emptyList(),
)

@Serializable
data class JenisData(
    val kode: String,
    val nama: String,
    val warna: String,
    @SerialName("zoom_min") val zoomMin: Double = 0.0,
    val bidang: List<Bidang> = emptyList(),
    val urutan: Long = 0,
    val aktif: Boolean = true,
    @SerialName("diubah_pada") val diubahPada: Long = 0,
)

@Serializable
data class AsetServer(
    val id: String,
    val jenis: String,
    val kode: String,
    val lat: Double,
    val lon: Double,
    val atribut: JsonObject = JsonObject(emptyMap()),
    @SerialName("dibuat_oleh") val dibuatOleh: String = "",
    @SerialName("dibuat_pada") val dibuatPada: Long = 0,
    @SerialName("diubah_oleh") val diubahOleh: String = "",
    @SerialName("diubah_pada") val diubahPada: Long = 0,
    val dihapus: Boolean = false,
    val rev: Long = 1,
)

@Serializable
data class FotoServer(
    val id: String,
    @SerialName("aset_id") val asetId: String,
    val sha256: String,
    val ukuran: Long,
    val dihapus: Boolean = false,
)

@Serializable
data class PaketPerubahan(
    val aset: List<AsetServer> = emptyList(),
    val foto: List<FotoServer> = emptyList(),
    val jenis: List<JenisData> = emptyList(),
    val sampai: Long,
    val lagi: Boolean,
)

@Serializable
data class AsetMasuk(
    val id: String,
    val jenis: String? = null,
    val kode: String? = null,
    val lat: Double? = null,
    val lon: Double? = null,
    val atribut: JsonObject? = null,
    @SerialName("dibuat_pada") val dibuatPada: Long? = null,
    @SerialName("diubah_pada") val diubahPada: Long? = null,
    @SerialName("rev_dasar") val revDasar: Long? = null,
)

@Serializable
data class Mutasi(
    val id: String,
    /** "simpan" atau "hapus". */
    val op: String,
    val aset: AsetMasuk,
)

@Serializable
data class Kiriman(val mutasi: List<Mutasi>)

@Serializable
data class HasilMutasi(
    val id: String,
    /** "diterima", "duplikat", atau "ditolak". */
    val status: String,
    val pesan: String? = null,
    val rev: Long? = null,
) {
    val selesai: Boolean get() = status == "diterima" || status == "duplikat"
}

@Serializable
data class JawabanKirim(val hasil: List<HasilMutasi>)

@Serializable
data class PermintaanPasang(
    @SerialName("kode_pasang") val kodePasang: String,
    @SerialName("nama_perangkat") val namaPerangkat: String,
)

@Serializable
data class HasilPasang(
    @SerialName("perangkat_id") val perangkatId: String,
    @SerialName("kode_perangkat") val kodePerangkat: String,
    val token: String,
)

@Serializable
data class StatusFoto(val diterima: Long, val selesai: Boolean)

/** Isi kode QR yang ditampilkan web PC. */
@Serializable
data class IsiQr(val v: Int = 1, val url: String, val kode: String) {
    companion object {
        fun urai(teks: String): IsiQr? = runCatching { JsonPeta.decodeFromString(serializer(), teks.trim()) }
            .getOrNull()
            ?.takeIf { it.url.startsWith("http://") || it.url.startsWith("https://") }
    }
}
