package peta.aset.inti

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class IntiTest {
    private val tiang = JenisData(
        kode = "TNG", nama = "Aset tiang", warna = "#d62728",
        bidang = listOf(
            Bidang("nomor_tiang", "Nomor tiang", "teks", wajib = true),
            Bidang("tinggi_m", "Tinggi (m)", "angka"),
            Bidang("kondisi", "Kondisi", "pilihan", wajib = true, pilihan = listOf("Baik", "Miring")),
            Bidang("perlu_rabas", "Perlu dirabas", "ya_tidak"),
        ),
    )

    @Test
    fun kodeAsetBolakBalik() {
        val k = KodeAset.buat("TNG", "07", 45)
        assertEquals("TNG-07-000045", k)
        assertEquals(KodeAset.Bagian("TNG", "07", 45), KodeAset.urai(k))
        assertNull(KodeAset.urai("TNG-07"))
        assertNull(KodeAset.urai("TNG-07-12"))
    }

    @Test
    fun formulirKeJson() {
        val b = tiang.bidang
        assertEquals(JsonPrimitive(9L), Validasi.keJson(b[1], "9"))
        assertEquals(JsonPrimitive(9.5), Validasi.keJson(b[1], "9,5"))
        assertEquals(JsonPrimitive(true), Validasi.keJson(b[3], "ya"))
        assertNull(Validasi.keJson(b[0], "   "))
        assertEquals("ya", Validasi.keTeks(JsonPrimitive(true)))
        assertEquals("Tidak", Validasi.tampil(JsonPrimitive(false)))
    }

    @Test
    fun periksaSamaDenganServer() {
        val ok = JsonObject(mapOf("nomor_tiang" to JsonPrimitive("T1"), "kondisi" to JsonPrimitive("Baik"), "tinggi_m" to JsonPrimitive(9)))
        assertTrue(Validasi.periksa(tiang, ok).isEmpty())
        val salah = JsonObject(mapOf("kondisi" to JsonPrimitive("Hancur"), "tinggi_m" to JsonPrimitive("tinggi")))
        val g = Validasi.periksa(tiang, salah)
        assertEquals(listOf("Nomor tiang wajib diisi", "Tinggi (m) harus berupa angka", "Kondisi harus salah satu pilihan"), g)
    }

    @Test
    fun isiQr() {
        assertEquals(IsiQr(1, "http://192.168.1.10:8080", "ABCD2345"), IsiQr.urai("""{"v":1,"url":"http://192.168.1.10:8080","kode":"ABCD2345"}"""))
        assertNull(IsiQr.urai("bukan json"))
        assertNull(IsiQr.urai("""{"url":"file:///x","kode":"A"}"""))
    }
}
