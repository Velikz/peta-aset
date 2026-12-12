package peta.aset.data

import android.content.Context
import androidx.room.withTransaction
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import peta.aset.inti.AsetMasuk
import peta.aset.inti.FotoTertunda
import peta.aset.inti.Gudang
import peta.aset.inti.Hash
import peta.aset.inti.HasilMutasi
import peta.aset.inti.JenisData
import peta.aset.inti.JsonPeta
import peta.aset.inti.KlienServer
import peta.aset.inti.KodeAset
import peta.aset.inti.Mutasi
import peta.aset.inti.MutasiTertunda
import peta.aset.inti.PaketPerubahan
import peta.aset.sinkron.KerjaSinkron
import java.io.File
import java.util.UUID

private const val GAYA_KOSONG =
    """{"version":8,"sources":{},"layers":[{"id":"latar","type":"background","paint":{"background-color":"#dfe6ea"}}]}"""

class Repositori(private val context: Context, val db: BasisPeta, val pengaturan: Pengaturan) {
    private val dao = db.dao()

    val aset: Flow<List<AsetLokal>> = dao.semuaAset()
    val jenis: Flow<List<JenisData>> = dao.semuaJenis().map { daftar ->
        daftar.map { JsonPeta.decodeFromString(JenisData.serializer(), it.json) }
    }
    val jumlahAntrean: Flow<Int> = dao.jumlahAntrean()
    val jumlahFotoTertunda: Flow<Int> = dao.jumlahFotoTertunda()

    fun pantauAset(id: String) = dao.pantauAset(id)
    fun fotoAset(id: String) = dao.fotoAset(id)

    fun klien(): KlienServer? {
        val p = pengaturan
        return if (p.terpasang) KlienServer(p.alamatServer!!, p.token) else null
    }

    /** Memasangkan HP dengan server memakai kode dari QR, lalu menyiapkan penghitung kode aset. */
    suspend fun pasang(alamat: String, kodePasang: String, nama: String) = withContext(Dispatchers.IO) {
        val hasil = KlienServer.pasang(alamat, kodePasang, nama)
        pengaturan.alamatServer = alamat.trimEnd('/')
        pengaturan.token = hasil.token
        pengaturan.kodePerangkat = hasil.kodePerangkat
        pengaturan.namaPerangkat = nama
        runCatching { klien()!!.penghitung() }.getOrNull()?.forEach { (j, n) -> pengaturan.aturUrutMinimal(j, n) }
        KerjaSinkron.jadwalkanBerkala(context)
        KerjaSinkron.mintaSekarang(context)
    }

    /** Melepas HP dari server dan menghapus semua data lokal. */
    suspend fun lepas() = withContext(Dispatchers.IO) {
        KerjaSinkron.batalkan(context)
        db.clearAllTables()
        File(context.filesDir, "foto").deleteRecursively()
        pengaturan.lepas()
    }

    /**
     * Menyimpan aset baru atau perubahan, langsung di HP (tanpa sinyal pun
     * jalan). Perubahan masuk antrean dan dikirim saat ada jaringan.
     */
    suspend fun simpanAset(
        lama: AsetLokal?,
        jenis: JenisData,
        lat: Double,
        lon: Double,
        atribut: JsonObject,
        fotoBaru: List<File>,
    ): AsetLokal = withContext(Dispatchers.IO) {
        val sekarang = System.currentTimeMillis()
        val id = lama?.id ?: UUID.randomUUID().toString()
        val kode = lama?.kode ?: KodeAset.buat(jenis.kode, pengaturan.kodePerangkat ?: "00", pengaturan.urutBerikutnya(jenis.kode))
        val aset = AsetLokal(
            id = id, jenis = jenis.kode, kode = kode, lat = lat, lon = lon,
            atribut = atribut.toString(), rev = lama?.rev ?: 0,
            dibuatPada = lama?.dibuatPada ?: sekarang, diubahPada = sekarang,
            status = StatusAset.MENUNGGU, pesan = null,
        )
        val mutasi = Mutasi(
            id = UUID.randomUUID().toString(), op = "simpan",
            aset = AsetMasuk(
                id = id, jenis = jenis.kode, kode = kode, lat = lat, lon = lon, atribut = atribut,
                dibuatPada = aset.dibuatPada, diubahPada = sekarang, revDasar = aset.rev,
            ),
        )
        val foto = fotoBaru.map { f ->
            FotoLokal(
                id = f.nameWithoutExtension, asetId = id, berkas = f.absolutePath, sha256 = Hash.sha256(f),
                ukuran = f.length(), diterima = 0, selesai = false, dibuatPada = sekarang,
            )
        }
        db.withTransaction {
            dao.simpanAset(aset)
            dao.tambahMutasi(MutasiLokal(mutasi.id, id, JsonPeta.encodeToString(Mutasi.serializer(), mutasi), sekarang))
            foto.forEach { dao.simpanFoto(it) }
        }
        KerjaSinkron.mintaSekarang(context)
        aset
    }

    suspend fun hapusAset(a: AsetLokal) = withContext(Dispatchers.IO) {
        val sekarang = System.currentTimeMillis()
        val mutasi = Mutasi(UUID.randomUUID().toString(), "hapus", AsetMasuk(id = a.id, diubahPada = sekarang))
        db.withTransaction {
            dao.hapusAset(a.id)
            dao.tambahMutasi(MutasiLokal(mutasi.id, a.id, JsonPeta.encodeToString(Mutasi.serializer(), mutasi), sekarang))
        }
        KerjaSinkron.mintaSekarang(context)
    }

    /** Foto dari HP lain diunduh saat pertama kali dilihat. */
    suspend fun berkasFoto(f: FotoLokal): File? = withContext(Dispatchers.IO) {
        f.berkas?.let { File(it) }?.takeIf { it.exists() }?.let { return@withContext it }
        val k = klien() ?: return@withContext null
        val tujuan = File(context.cacheDir, "foto-server/${f.id}.jpg")
        if (!tujuan.exists()) {
            val data = runCatching { k.unduhFoto(f.id) }.getOrNull() ?: return@withContext null
            tujuan.parentFile?.mkdirs()
            tujuan.writeBytes(data)
        }
        tujuan
    }

    /**
     * Gaya peta dasar dari server. Disimpan di HP, supaya peta tetap terbuka
     * saat server tidak terjangkau (ubin yang pernah dilihat ada di cache MapLibre).
     */
    suspend fun gayaPeta(): String = withContext(Dispatchers.IO) {
        val simpanan = File(context.filesDir, "gaya-peta.json")
        val baru = klien()?.let { k ->
            runCatching {
                okhttp3.OkHttpClient().newCall(okhttp3.Request.Builder().url(k.alamatGayaPeta()).build()).execute().use {
                    if (it.isSuccessful) it.body?.string() else null
                }
            }.getOrNull()
        }
        if (baru != null) {
            simpanan.writeText(baru)
            baru
        } else if (simpanan.exists()) {
            simpanan.readText()
        } else {
            GAYA_KOSONG
        }
    }

    fun gudang(): Gudang = GudangRoom()

    /** Penyimpanan Room untuk mesin sinkron di modul inti. */
    private inner class GudangRoom : Gudang {
        override suspend fun antrean(batas: Int): List<MutasiTertunda> =
            dao.antrean(batas).map { MutasiTertunda(JsonPeta.decodeFromString(Mutasi.serializer(), it.json)) }

        override suspend fun catatHasil(hasil: List<HasilMutasi>) = db.withTransaction {
            val mutasi = dao.mutasi(hasil.map { it.id }).associateBy { it.id }
            dao.hapusMutasi(hasil.map { it.id })
            for (h in hasil) {
                val asetId = mutasi[h.id]?.asetId ?: continue
                val a = dao.aset(asetId) ?: continue
                if (h.status == "ditolak") {
                    dao.tandaiAset(a.id, a.rev, StatusAset.DITOLAK, h.pesan)
                } else {
                    val masihAda = dao.jumlahAntreanAset(a.id) > 0
                    dao.tandaiAset(a.id, h.rev ?: a.rev, if (masihAda) StatusAset.MENUNGGU else StatusAset.TERSINKRON, null)
                }
            }
        }

        override suspend fun fotoTertunda(): List<FotoTertunda> = dao.fotoTertunda().map {
            FotoTertunda(it.id, it.asetId, File(it.berkas!!), it.sha256, it.ukuran, it.diterima)
        }

        override suspend fun catatProgresFoto(id: String, diterima: Long, selesai: Boolean) =
            dao.progresFoto(id, diterima, selesai)

        override suspend fun kursor(): Long = dao.meta("kursor")?.toLongOrNull() ?: 0

        override suspend fun terapkan(paket: PaketPerubahan) = db.withTransaction {
            val tertunda = dao.asetDalamAntrean().toSet()
            for (a in paket.aset) {
                // Perubahan di HP yang belum terkirim tidak ditimpa.
                if (a.id in tertunda) continue
                if (a.dihapus) {
                    dao.hapusAset(a.id)
                } else {
                    dao.simpanAset(
                        AsetLokal(
                            id = a.id, jenis = a.jenis, kode = a.kode, lat = a.lat, lon = a.lon,
                            atribut = a.atribut.toString(), rev = a.rev, dibuatPada = a.dibuatPada,
                            diubahPada = a.diubahPada, status = StatusAset.TERSINKRON,
                        ),
                    )
                }
            }
            for (f in paket.foto) {
                if (dao.foto(f.id) == null) {
                    dao.simpanFoto(FotoLokal(f.id, f.asetId, null, f.sha256, f.ukuran, f.ukuran, true, System.currentTimeMillis()))
                }
            }
            for (j in paket.jenis) {
                dao.simpanJenis(JenisLokal(j.kode, JsonPeta.encodeToString(JenisData.serializer(), j), j.urutan, j.aktif))
            }
            dao.simpanMeta(Meta("kursor", paket.sampai.toString()))
        }
    }
}
