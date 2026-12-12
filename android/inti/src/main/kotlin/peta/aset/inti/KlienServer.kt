package peta.aset.inti

import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import java.io.IOException
import java.util.concurrent.TimeUnit

/** Galat dari server. [kode] adalah status HTTP; [diterima] diisi pada 409 unggah foto. */
class GalatServer(val kode: Int, pesan: String, val diterima: Long? = null) : IOException(pesan)

/**
 * Klien HTTP ke server STB. Semua fungsi memblokir; panggil dari thread
 * latar (Dispatchers.IO).
 */
class KlienServer(
    alamat: String,
    private val token: String?,
    private val http: OkHttpClient = bawaanHttp(),
) {
    val alamat: String = alamat.trimEnd('/')

    companion object {
        private val JSON = "application/json; charset=utf-8".toMediaType()
        private val BINER = "application/octet-stream".toMediaType()

        fun bawaanHttp(): OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(60, TimeUnit.SECONDS)
            .writeTimeout(60, TimeUnit.SECONDS)
            .retryOnConnectionFailure(true)
            .build()

        /** Memasangkan HP dengan kode dari QR. Tidak perlu token. */
        fun pasang(alamat: String, kodePasang: String, namaPerangkat: String, http: OkHttpClient = bawaanHttp()): HasilPasang =
            KlienServer(alamat, null, http).kirimJson(
                "POST", "/api/v1/pasang",
                JsonPeta.encodeToString(PermintaanPasang.serializer(), PermintaanPasang(kodePasang, namaPerangkat)),
                HasilPasang.serializer(),
            )
    }

    private fun minta(metode: String, jalur: String, isi: okhttp3.RequestBody? = null): Response {
        val b = Request.Builder().url(alamat + jalur).method(metode, isi)
        token?.let { b.header("Authorization", "Bearer $it") }
        return http.newCall(b.build()).execute()
    }

    private fun <T> baca(res: Response, ser: KSerializer<T>): T = res.use {
        val teks = it.body?.string().orEmpty()
        if (!it.isSuccessful) {
            val obj = runCatching { JsonPeta.parseToJsonElement(teks) as JsonObject }.getOrNull()
            val pesan = obj?.get("galat")?.jsonPrimitive?.content ?: "Server menjawab ${it.code}"
            val diterima = obj?.get("diterima")?.jsonPrimitive?.longOrNull
            throw GalatServer(it.code, pesan, diterima)
        }
        JsonPeta.decodeFromString(ser, teks)
    }

    internal fun <T> kirimJson(metode: String, jalur: String, json: String?, ser: KSerializer<T>): T =
        baca(minta(metode, jalur, json?.toRequestBody(JSON)), ser)

    fun jenisData(): List<JenisData> =
        kirimJson("GET", "/api/v1/jenis-data", null, ListSerializer(JenisData.serializer()))

    /** Nomor urut terakhir per jenis untuk HP ini (dipakai setelah pasang ulang). */
    fun penghitung(): Map<String, Long> =
        kirimJson("GET", "/api/v1/penghitung", null, MapSerializer(String.serializer(), Long.serializer()))

    fun kirim(mutasi: List<Mutasi>): List<HasilMutasi> =
        kirimJson("POST", "/api/v1/kirim", JsonPeta.encodeToString(Kiriman.serializer(), Kiriman(mutasi)), JawabanKirim.serializer()).hasil

    fun perubahan(sejak: Long, batas: Int = 500): PaketPerubahan =
        kirimJson("GET", "/api/v1/perubahan?sejak=$sejak&batas=$batas", null, PaketPerubahan.serializer())

    fun statusFoto(id: String): StatusFoto = kirimJson("GET", "/api/v1/foto/$id/status", null, StatusFoto.serializer())

    fun unggahPotongan(id: String, asetId: String, sha256: String, ukuran: Long, mulai: Long, data: ByteArray): StatusFoto =
        baca(
            minta("PUT", "/api/v1/foto/$id?aset=$asetId&sha256=$sha256&ukuran=$ukuran&mulai=$mulai", data.toRequestBody(BINER)),
            StatusFoto.serializer(),
        )

    fun unduhFoto(id: String): ByteArray = minta("GET", "/api/v1/foto/$id").use {
        if (!it.isSuccessful) throw GalatServer(it.code, "Foto tidak bisa diunduh (${it.code})")
        it.body?.bytes() ?: ByteArray(0)
    }

    fun alamatGayaPeta(): String = "$alamat/peta/gaya.json"
}
