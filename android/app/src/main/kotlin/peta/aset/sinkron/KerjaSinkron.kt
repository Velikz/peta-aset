package peta.aset.sinkron

import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import peta.aset.PetaAsetApp
import peta.aset.inti.GalatServer
import peta.aset.inti.Sinkronisasi
import java.io.IOException
import java.util.concurrent.TimeUnit

/** Menjalankan satu putaran sinkron di latar belakang saat ada jaringan. */
class KerjaSinkron(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val repo = (applicationContext as PetaAsetApp).repo
        val klien = repo.klien() ?: return Result.success()
        _sedangJalan.value = true
        return try {
            val laporan = Sinkronisasi(klien, repo.gudang()).jalankan()
            repo.pengaturan.terakhirSinkron = System.currentTimeMillis()
            repo.pengaturan.pesanSinkron = when {
                laporan.ditolak.isNotEmpty() -> "${laporan.ditolak.size} perubahan ditolak server. Buka data yang ditandai merah."
                laporan.fotoTertunda > 0 -> "${laporan.fotoTertunda} foto belum terkirim, akan dicoba lagi."
                else -> null
            }
            Result.success()
        } catch (e: GalatServer) {
            if (e.kode == 401) {
                repo.pengaturan.pesanSinkron = "HP ini tidak lagi diizinkan server. Pasangkan ulang dari menu Sinkron."
                Result.failure()
            } else {
                repo.pengaturan.pesanSinkron = "Server menolak: ${e.message}"
                Result.retry()
            }
        } catch (e: IOException) {
            repo.pengaturan.pesanSinkron = "Server belum terjangkau. Data aman di HP dan akan dikirim nanti."
            Result.retry()
        } finally {
            _sedangJalan.value = false
            _versi.value = _versi.value + 1
        }
    }

    companion object {
        private const val NAMA_BERKALA = "sinkron-berkala"
        private const val NAMA_SEKARANG = "sinkron-sekarang"

        private val _sedangJalan = MutableStateFlow(false)
        val sedangJalan: StateFlow<Boolean> = _sedangJalan

        /** Naik setiap putaran selesai, supaya layar membaca ulang pesan sinkron. */
        private val _versi = MutableStateFlow(0)
        val versi: StateFlow<Int> = _versi

        private val adaJaringan = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()

        fun jadwalkanBerkala(context: Context) {
            val kerja = PeriodicWorkRequestBuilder<KerjaSinkron>(15, TimeUnit.MINUTES)
                .setConstraints(adaJaringan)
                .build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(NAMA_BERKALA, ExistingPeriodicWorkPolicy.KEEP, kerja)
        }

        fun mintaSekarang(context: Context) {
            val kerja = OneTimeWorkRequestBuilder<KerjaSinkron>()
                .setConstraints(adaJaringan)
                .setBackoffCriteria(androidx.work.BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
                .build()
            WorkManager.getInstance(context).enqueueUniqueWork(NAMA_SEKARANG, ExistingWorkPolicy.APPEND_OR_REPLACE, kerja)
        }

        fun batalkan(context: Context) {
            val wm = WorkManager.getInstance(context)
            wm.cancelUniqueWork(NAMA_BERKALA)
            wm.cancelUniqueWork(NAMA_SEKARANG)
        }
    }
}
