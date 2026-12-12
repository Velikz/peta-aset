package peta.aset.data

import android.content.Context
import androidx.room.Dao
import androidx.room.Database
import androidx.room.Entity
import androidx.room.Insert
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.room.Upsert
import kotlinx.coroutines.flow.Flow

/** Status aset di HP. */
object StatusAset {
    const val TERSINKRON = 0
    const val MENUNGGU = 1
    const val DITOLAK = 2
}

@Entity(tableName = "aset")
data class AsetLokal(
    @PrimaryKey val id: String,
    val jenis: String,
    val kode: String,
    val lat: Double,
    val lon: Double,
    /** Atribut dalam JSON. */
    val atribut: String,
    /** Revisi server terakhir yang diketahui (0 = belum pernah sampai server). */
    val rev: Long,
    val dibuatPada: Long,
    val diubahPada: Long,
    val status: Int,
    val pesan: String? = null,
)

@Entity(tableName = "foto")
data class FotoLokal(
    @PrimaryKey val id: String,
    val asetId: String,
    /** Berkas di HP. Kosong untuk foto dari HP lain yang belum diunduh. */
    val berkas: String?,
    val sha256: String,
    val ukuran: Long,
    val diterima: Long,
    val selesai: Boolean,
    val dibuatPada: Long,
)

@Entity(tableName = "antrean")
data class MutasiLokal(
    @PrimaryKey val id: String,
    val asetId: String,
    /** Mutasi lengkap dalam JSON, siap dikirim. */
    val json: String,
    val dibuatPada: Long,
)

@Entity(tableName = "jenis")
data class JenisLokal(
    @PrimaryKey val kode: String,
    val json: String,
    val urutan: Long,
    val aktif: Boolean,
)

@Entity(tableName = "meta")
data class Meta(@PrimaryKey val kunci: String, val nilai: String)

@Dao
interface DaoPeta {
    @Query("SELECT * FROM aset ORDER BY kode")
    fun semuaAset(): Flow<List<AsetLokal>>

    @Query("SELECT * FROM aset WHERE id = :id")
    suspend fun aset(id: String): AsetLokal?

    @Query("SELECT * FROM aset WHERE id = :id")
    fun pantauAset(id: String): Flow<AsetLokal?>

    @Upsert
    suspend fun simpanAset(a: AsetLokal)

    @Upsert
    suspend fun simpanSemuaAset(a: List<AsetLokal>)

    @Query("DELETE FROM aset WHERE id = :id")
    suspend fun hapusAset(id: String)

    @Query("UPDATE aset SET rev = :rev, status = :status, pesan = :pesan WHERE id = :id")
    suspend fun tandaiAset(id: String, rev: Long, status: Int, pesan: String?)

    @Query("SELECT * FROM foto WHERE asetId = :asetId ORDER BY dibuatPada")
    fun fotoAset(asetId: String): Flow<List<FotoLokal>>

    @Query("SELECT * FROM foto WHERE selesai = 0 AND berkas IS NOT NULL ORDER BY dibuatPada")
    suspend fun fotoTertunda(): List<FotoLokal>

    @Query("SELECT COUNT(*) FROM foto WHERE selesai = 0 AND berkas IS NOT NULL")
    fun jumlahFotoTertunda(): Flow<Int>

    @Query("SELECT * FROM foto WHERE id = :id")
    suspend fun foto(id: String): FotoLokal?

    @Upsert
    suspend fun simpanFoto(f: FotoLokal)

    @Query("UPDATE foto SET diterima = :diterima, selesai = :selesai WHERE id = :id")
    suspend fun progresFoto(id: String, diterima: Long, selesai: Boolean)

    @Query("UPDATE foto SET berkas = :berkas WHERE id = :id")
    suspend fun aturBerkasFoto(id: String, berkas: String)

    @Insert
    suspend fun tambahMutasi(m: MutasiLokal)

    @Query("SELECT * FROM antrean ORDER BY dibuatPada LIMIT :batas")
    suspend fun antrean(batas: Int): List<MutasiLokal>

    @Query("SELECT * FROM antrean WHERE id IN (:id)")
    suspend fun mutasi(id: List<String>): List<MutasiLokal>

    @Query("DELETE FROM antrean WHERE id IN (:id)")
    suspend fun hapusMutasi(id: List<String>)

    @Query("SELECT DISTINCT asetId FROM antrean")
    suspend fun asetDalamAntrean(): List<String>

    @Query("SELECT COUNT(*) FROM antrean WHERE asetId = :asetId")
    suspend fun jumlahAntreanAset(asetId: String): Int

    @Query("SELECT COUNT(*) FROM antrean")
    fun jumlahAntrean(): Flow<Int>

    @Query("SELECT * FROM jenis ORDER BY urutan, kode")
    fun semuaJenis(): Flow<List<JenisLokal>>

    @Upsert
    suspend fun simpanJenis(j: JenisLokal)

    @Query("SELECT nilai FROM meta WHERE kunci = :kunci")
    suspend fun meta(kunci: String): String?

    @Upsert
    suspend fun simpanMeta(m: Meta)
}

@Database(
    entities = [AsetLokal::class, FotoLokal::class, MutasiLokal::class, JenisLokal::class, Meta::class],
    version = 1,
    exportSchema = true,
)
abstract class BasisPeta : RoomDatabase() {
    abstract fun dao(): DaoPeta

    companion object {
        fun buat(context: Context): BasisPeta =
            Room.databaseBuilder(context, BasisPeta::class.java, "peta-aset.db")
                // Versi berikutnya: tambahkan Migration bernomor di sini, jangan hapus data.
                .build()
    }
}
