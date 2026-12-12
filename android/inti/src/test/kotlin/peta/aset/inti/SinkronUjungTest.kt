package peta.aset.inti

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.junit.Assume.assumeTrue
import java.io.File
import java.util.UUID
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Gudang sederhana di memori, meniru perilaku Room di aplikasi. */
class GudangMemori : Gudang {
    val antrean = mutableListOf<Mutasi>()
    val aset = mutableMapOf<String, AsetServer>()
    val foto = mutableMapOf<String, FotoTertunda>()
    val fotoSelesai = mutableSetOf<String>()
    val fotoServer = mutableMapOf<String, FotoServer>()
    val jenis = mutableMapOf<String, JenisData>()
    val galat = mutableMapOf<String, String>()
    var kursorSekarang = 0L

    override suspend fun antrean(batas: Int) = antrean.take(batas).map { MutasiTertunda(it) }
    override suspend fun catatHasil(hasil: List<HasilMutasi>) {
        for (h in hasil) {
            val m = antrean.firstOrNull { it.id == h.id } ?: continue
            antrean.remove(m)
            if (h.status == "ditolak") galat[m.aset.id] = h.pesan ?: ""
        }
    }
    override suspend fun fotoTertunda() = foto.values.filter { it.id !in fotoSelesai }
    override suspend fun catatProgresFoto(id: String, diterima: Long, selesai: Boolean) {
        foto[id] = foto.getValue(id).copy(diterima = diterima)
        if (selesai) fotoSelesai += id
    }
    override suspend fun kursor() = kursorSekarang
    override suspend fun terapkan(paket: PaketPerubahan) {
        val tertunda = antrean.map { it.aset.id }.toSet()
        paket.aset.filter { it.id !in tertunda }.forEach { if (it.dihapus) aset.remove(it.id) else aset[it.id] = it }
        paket.foto.forEach { fotoServer[it.id] = it }
        paket.jenis.forEach { jenis[it.kode] = it }
        kursorSekarang = paket.sampai
    }
}

/**
 * Uji ujung-ke-ujung terhadap server sungguhan. Jalankan server, lalu:
 *   PETA_UJI_URL=http://127.0.0.1:8080 PETA_UJI_SANDI=... ./gradlew -p inti test
 * Dilewati bila PETA_UJI_URL kosong.
 */
class SinkronUjungTest {
    private val url = System.getenv("PETA_UJI_URL").orEmpty()
    private val sandi = System.getenv("PETA_UJI_SANDI").orEmpty()
    private val http = OkHttpClient()

    private fun kodePasangBaru(): String {
        val json = "application/json".toMediaType()
        val masuk = http.newCall(Request.Builder().url("$url/admin/api/masuk")
            .post("""{"sandi":"$sandi"}""".toRequestBody(json)).build()).execute()
        val cookie = masuk.header("Set-Cookie")!!.substringBefore(';')
        masuk.close()
        val res = http.newCall(Request.Builder().url("$url/admin/api/pasang").header("Cookie", cookie)
            .post(ByteArray(0).toRequestBody(json)).build()).execute()
        val obj = JsonPeta.parseToJsonElement(res.body!!.string()).jsonObject
        return obj["kode"]!!.jsonPrimitive.content
    }

    @Test
    fun duaHpSalingMelihatDataDanFoto() = runBlocking {
        assumeTrue("PETA_UJI_URL kosong, uji ujung dilewati", url.isNotEmpty())
        val p1 = KlienServer.pasang(url, kodePasangBaru(), "HP uji 1")
        val p2 = KlienServer.pasang(url, kodePasangBaru(), "HP uji 2")
        val k1 = KlienServer(url, p1.token)
        val k2 = KlienServer(url, p2.token)
        val g1 = GudangMemori()
        val g2 = GudangMemori()

        // HP 1 menambah tiang (offline) dengan satu foto 1,3 MB, lalu sinkron.
        val idAset = UUID.randomUUID().toString()
        val kode = KodeAset.buat("TNG", p1.kodePerangkat, 1)
        g1.antrean += Mutasi(UUID.randomUUID().toString(), "simpan", AsetMasuk(
            id = idAset, jenis = "TNG", kode = kode, lat = -6.2, lon = 106.8, revDasar = 0,
            atribut = JsonObject(mapOf("nomor_tiang" to JsonPrimitive("T-1"), "kondisi" to JsonPrimitive("Baik"))),
        ))
        val berkas = File.createTempFile("foto", ".jpg").apply { writeBytes(Random(7).nextBytes(1_300_000)); deleteOnExit() }
        val idFoto = UUID.randomUUID().toString()
        g1.foto[idFoto] = FotoTertunda(idFoto, idAset, berkas, Hash.sha256(berkas), berkas.length(), 0)
        // Mutasi tidak sah ikut terkirim: harus ditolak tanpa mengganjal antrean.
        g1.antrean += Mutasi(UUID.randomUUID().toString(), "simpan", AsetMasuk(
            id = UUID.randomUUID().toString(), jenis = "TNG", kode = kode, lat = -6.2, lon = 106.8,
            atribut = JsonObject(mapOf("nomor_tiang" to JsonPrimitive("T-2"), "kondisi" to JsonPrimitive("Baik"))),
        ))

        val lap1 = Sinkronisasi(k1, g1).jalankan()
        assertEquals(1, lap1.terkirim)
        assertEquals(1, lap1.ditolak.size)
        assertEquals(1, lap1.fotoTerkirim)
        assertTrue(g1.antrean.isEmpty())
        assertTrue(g1.jenis.containsKey("TNG") && g1.jenis.containsKey("PHN"))

        // HP 2 menerima tiang dan foto, lalu mengubah kondisinya.
        Sinkronisasi(k2, g2).jalankan()
        val diterima = g2.aset.getValue(idAset)
        assertEquals(kode, diterima.kode)
        assertTrue(g2.fotoServer.containsKey(idFoto))
        assertEquals(berkas.readBytes().toList(), k2.unduhFoto(idFoto).toList())
        g2.antrean += Mutasi(UUID.randomUUID().toString(), "simpan", AsetMasuk(
            id = idAset, jenis = "TNG", kode = kode, lat = diterima.lat, lon = diterima.lon, revDasar = diterima.rev,
            atribut = JsonObject(diterima.atribut + ("kondisi" to JsonPrimitive("Miring"))),
        ))
        Sinkronisasi(k2, g2).jalankan()

        // HP 1 melihat perubahan dari HP 2; penghitung server tahu nomor terakhir HP 1.
        Sinkronisasi(k1, g1).jalankan()
        assertEquals("Miring", g1.aset.getValue(idAset).atribut["kondisi"]!!.jsonPrimitive.content)
        assertEquals(1L, k1.penghitung()["TNG"])

        // Sinkron berulang tanpa perubahan tidak mengirim apa pun.
        val ulang = Sinkronisasi(k1, g1).jalankan()
        assertEquals(Laporan(), ulang)
    }
}
