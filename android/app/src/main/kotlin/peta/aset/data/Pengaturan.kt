package peta.aset.data

import android.content.Context
import androidx.core.content.edit

/** Data pasangan HP-server. Token hanya bisa dibaca aplikasi ini. */
class Pengaturan(context: Context) {
    private val sp = context.getSharedPreferences("peta_aset", Context.MODE_PRIVATE)

    var alamatServer: String?
        get() = sp.getString("alamat", null)
        set(v) = sp.edit { putString("alamat", v) }

    var token: String?
        get() = sp.getString("token", null)
        set(v) = sp.edit { putString("token", v) }

    var kodePerangkat: String?
        get() = sp.getString("kode_perangkat", null)
        set(v) = sp.edit { putString("kode_perangkat", v) }

    var namaPerangkat: String?
        get() = sp.getString("nama_perangkat", null)
        set(v) = sp.edit { putString("nama_perangkat", v) }

    var terakhirSinkron: Long
        get() = sp.getLong("terakhir_sinkron", 0)
        set(v) = sp.edit { putLong("terakhir_sinkron", v) }

    var pesanSinkron: String?
        get() = sp.getString("pesan_sinkron", null)
        set(v) = sp.edit { putString("pesan_sinkron", v) }

    val terpasang: Boolean get() = !alamatServer.isNullOrBlank() && !token.isNullOrBlank() && !kodePerangkat.isNullOrBlank()

    /** Nomor urut berikutnya untuk kode aset jenis ini. */
    @Synchronized
    fun urutBerikutnya(jenis: String): Long {
        val n = sp.getLong("urut_$jenis", 0) + 1
        sp.edit(commit = true) { putLong("urut_$jenis", n) }
        return n
    }

    /** Dipakai setelah pasang: jangan pakai ulang nomor yang sudah ada di server. */
    fun aturUrutMinimal(jenis: String, terakhir: Long) {
        if (sp.getLong("urut_$jenis", 0) < terakhir) sp.edit(commit = true) { putLong("urut_$jenis", terakhir) }
    }

    fun lepas() = sp.edit(commit = true) { clear() }
}
