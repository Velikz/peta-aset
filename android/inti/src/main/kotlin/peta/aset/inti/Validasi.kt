package peta.aset.inti

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull

/** Mengubah isian formulir (teks) menjadi nilai JSON sesuai tipe bidang, dan sebaliknya. */
object Validasi {
    /** Nilai teks dari formulir -> JSON. Kosong -> null (bidang tidak diisi). */
    fun keJson(bidang: Bidang, teks: String): JsonElement? {
        val t = teks.trim()
        if (t.isEmpty()) return null
        return when (bidang.tipe) {
            "angka" -> t.replace(',', '.').toDoubleOrNull()?.let { angka ->
                if (angka == Math.floor(angka) && !angka.isInfinite() && kotlin.math.abs(angka) < 1e15) {
                    JsonPrimitive(angka.toLong())
                } else {
                    JsonPrimitive(angka)
                }
            } ?: JsonPrimitive(t) // dibiarkan teks supaya galatnya terlihat saat diperiksa
            "ya_tidak" -> when (t.lowercase()) {
                "ya", "true" -> JsonPrimitive(true)
                "tidak", "false" -> JsonPrimitive(false)
                else -> JsonPrimitive(t)
            }
            else -> JsonPrimitive(t)
        }
    }

    /** JSON -> teks untuk ditampilkan di formulir. */
    fun keTeks(nilai: JsonElement?): String = when {
        nilai == null || nilai is JsonNull -> ""
        nilai is JsonPrimitive && nilai.booleanOrNull != null -> if (nilai.booleanOrNull == true) "ya" else "tidak"
        nilai is JsonPrimitive -> nilai.content
        else -> nilai.toString()
    }

    /** Teks rapi untuk daftar dan detail. */
    fun tampil(nilai: JsonElement?): String = when {
        nilai is JsonPrimitive && nilai.booleanOrNull != null -> if (nilai.booleanOrNull == true) "Ya" else "Tidak"
        else -> keTeks(nilai)
    }

    /** Daftar pesan galat; kosong berarti boleh disimpan. Aturannya sama dengan server. */
    fun periksa(jenis: JenisData, atribut: JsonObject): List<String> {
        val galat = mutableListOf<String>()
        for (b in jenis.bidang) {
            val v = atribut[b.kunci]
            val kosong = v == null || v is JsonNull || (v is JsonPrimitive && v.isString && v.content.isBlank())
            if (kosong) {
                if (b.wajib) galat += "${b.label} wajib diisi"
                continue
            }
            val p = v as? JsonPrimitive
            val cocok = when (b.tipe) {
                "angka" -> p != null && !p.isString && p.doubleOrNull != null
                "ya_tidak" -> p != null && !p.isString && p.booleanOrNull != null
                "pilihan" -> p != null && p.isString && p.content in b.pilihan
                else -> p != null && p.isString
            }
            if (!cocok) {
                galat += when (b.tipe) {
                    "angka" -> "${b.label} harus berupa angka"
                    "pilihan" -> "${b.label} harus salah satu pilihan"
                    "ya_tidak" -> "${b.label} harus ya atau tidak"
                    else -> "${b.label} tidak valid"
                }
            }
        }
        return galat
    }

    fun koordinatSah(lat: Double, lon: Double): Boolean = lat in -90.0..90.0 && lon in -180.0..180.0
}
