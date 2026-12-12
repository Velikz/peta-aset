package peta.aset.ui

import android.os.Build
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.launch
import peta.aset.data.Repositori
import peta.aset.inti.GalatServer
import peta.aset.inti.IsiQr

/** Layar pertama: memasangkan HP dengan server di STB lewat QR dari web PC. */
@Composable
fun LayarPasang(repo: Repositori, onSelesai: () -> Unit) {
    var alamat by rememberSaveable { mutableStateOf("http://") }
    var kode by rememberSaveable { mutableStateOf("") }
    var nama by rememberSaveable { mutableStateOf(Build.MODEL ?: "HP") }
    var pesan by rememberSaveable { mutableStateOf<String?>(null) }
    var sibuk by rememberSaveable { mutableStateOf(false) }
    val lingkup = rememberCoroutineScope()

    fun pasang() {
        sibuk = true
        pesan = null
        lingkup.launch {
            try {
                repo.pasang(alamat.trim(), kode.trim().uppercase(), nama.trim().ifEmpty { "HP" })
                onSelesai()
            } catch (e: GalatServer) {
                pesan = e.message
            } catch (e: Exception) {
                pesan = "Server tidak terjangkau. Pastikan HP satu jaringan dengan STB, lalu coba lagi."
            } finally {
                sibuk = false
            }
        }
    }

    val pindai = androidx.activity.compose.rememberLauncherForActivityResult(ScanContract()) { hasil ->
        val isi = hasil.contents?.let { IsiQr.urai(it) }
        if (isi == null) {
            if (hasil.contents != null) pesan = "QR ini bukan QR pasang Peta Aset."
        } else {
            alamat = isi.url
            kode = isi.kode
            pasang()
        }
    }

    Column(
        Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text("Peta Aset", style = MaterialTheme.typography.headlineMedium)
        Text("Buka web Peta Aset di PC, menu HP lapangan, lalu tekan Buat QR. Pindai QR itu dari sini.")
        OutlinedTextField(nama, { nama = it }, label = { Text("Nama HP ini") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        Button(
            onClick = {
                pindai.launch(
                    ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setPrompt("Arahkan ke QR di layar PC").setBeepEnabled(false),
                )
            },
            enabled = !sibuk,
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Pindai QR") }
        Text("Atau ketik manual:", style = MaterialTheme.typography.labelLarge)
        OutlinedTextField(alamat, { alamat = it }, label = { Text("Alamat server") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(kode, { kode = it }, label = { Text("Kode pasang") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        OutlinedButton(onClick = { pasang() }, enabled = !sibuk && kode.isNotBlank(), modifier = Modifier.fillMaxWidth()) {
            Text(if (sibuk) "Menghubungkan..." else "Pasangkan")
        }
        pesan?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    }
}
