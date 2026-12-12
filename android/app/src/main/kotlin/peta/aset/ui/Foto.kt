package peta.aset.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import androidx.exifinterface.media.ExifInterface
import java.io.File
import java.util.UUID

/** Mengecilkan foto kamera (sisi terpanjang 1600 px, JPEG 80) dan memutarnya sesuai EXIF. */
object Foto {
    fun folder(context: Context) = File(context.filesDir, "foto").apply { mkdirs() }

    fun berkasKamera(context: Context): File =
        File(context.cacheDir, "kamera").apply { mkdirs() }.let { File(it, "ambil.jpg") }

    fun simpanKecil(context: Context, sumber: File, sisiMaks: Int = 1600): File? {
        if (!sumber.exists() || sumber.length() == 0L) return null
        val ukuran = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(sumber.absolutePath, ukuran)
        var skala = 1
        while (maxOf(ukuran.outWidth, ukuran.outHeight) / (skala * 2) >= sisiMaks) skala *= 2
        val bmp = BitmapFactory.decodeFile(sumber.absolutePath, BitmapFactory.Options().apply { inSampleSize = skala })
            ?: return null
        val putar = when (ExifInterface(sumber.absolutePath).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90f
            ExifInterface.ORIENTATION_ROTATE_180 -> 180f
            ExifInterface.ORIENTATION_ROTATE_270 -> 270f
            else -> 0f
        }
        val terpanjang = maxOf(bmp.width, bmp.height)
        val faktor = if (terpanjang > sisiMaks) sisiMaks.toFloat() / terpanjang else 1f
        val m = Matrix().apply {
            postScale(faktor, faktor)
            postRotate(putar)
        }
        val hasil = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true)
        // Nama berkas = id foto (UUID), dipakai juga di server.
        val tujuan = File(folder(context), "${UUID.randomUUID()}.jpg")
        tujuan.outputStream().use { hasil.compress(Bitmap.CompressFormat.JPEG, 80, it) }
        if (hasil !== bmp) hasil.recycle()
        bmp.recycle()
        sumber.delete()
        return tujuan
    }
}
