package peta.aset.ui

import android.annotation.SuppressLint
import android.content.Context
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.Looper
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.coroutines.resume

/** Mengambil satu posisi GPS. Pemanggil harus sudah punya izin lokasi. */
object Lokasi {
    @SuppressLint("MissingPermission")
    suspend fun ambil(context: Context, batasMs: Long = 20_000): Location? {
        val lm = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
        val penyedia = listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            .filter { runCatching { lm.isProviderEnabled(it) }.getOrDefault(false) }
        if (penyedia.isEmpty()) return null
        val baru = withTimeoutOrNull(batasMs) { satuPosisi(context, lm, penyedia.first()) }
        return baru ?: penyedia.mapNotNull { runCatching { lm.getLastKnownLocation(it) }.getOrNull() }
            .maxByOrNull { it.time }
    }

    @SuppressLint("MissingPermission")
    private suspend fun satuPosisi(context: Context, lm: LocationManager, penyedia: String): Location? =
        suspendCancellableCoroutine { lanjut ->
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val batal = CancellationSignal()
                lanjut.invokeOnCancellation { batal.cancel() }
                lm.getCurrentLocation(penyedia, batal, context.mainExecutor) { lok ->
                    if (lanjut.isActive) lanjut.resume(lok)
                }
            } else {
                val pendengar = object : LocationListener {
                    override fun onLocationChanged(location: Location) {
                        lm.removeUpdates(this)
                        if (lanjut.isActive) lanjut.resume(location)
                    }
                    @Deprecated("Deprecated in Java")
                    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) = Unit
                    override fun onProviderEnabled(provider: String) = Unit
                    override fun onProviderDisabled(provider: String) = Unit
                }
                @Suppress("DEPRECATION")
                lm.requestSingleUpdate(penyedia, pendengar, Looper.getMainLooper())
                lanjut.invokeOnCancellation { lm.removeUpdates(pendengar) }
            }
        }
}
