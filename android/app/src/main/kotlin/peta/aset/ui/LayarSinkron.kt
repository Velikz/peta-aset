package peta.aset.ui

import android.text.format.DateUtils
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.launch
import peta.aset.data.Repositori
import peta.aset.sinkron.KerjaSinkron

@Composable
fun LayarSinkron(repo: Repositori, modifier: Modifier, onLepas: () -> Unit) {
    val context = LocalContext.current
    val antrean by repo.jumlahAntrean.collectAsStateWithLifecycle(0)
    val foto by repo.jumlahFotoTertunda.collectAsStateWithLifecycle(0)
    val aset by repo.aset.collectAsStateWithLifecycle(emptyList())
    val jalan by KerjaSinkron.sedangJalan.collectAsStateWithLifecycle()
    val versi by KerjaSinkron.versi.collectAsStateWithLifecycle()
    var tanyaLepas by remember { mutableStateOf(false) }
    val lingkup = rememberCoroutineScope()
    val p = repo.pengaturan

    // Dibaca ulang setiap putaran sinkron selesai.
    val terakhir = remember(versi) { p.terakhirSinkron }
    val pesan = remember(versi) { p.pesanSinkron }

    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("Sinkron", style = MaterialTheme.typography.headlineSmall)
        Text("Server: ${p.alamatServer}")
        Text("HP ini: ${p.namaPerangkat} (kode ${p.kodePerangkat})")
        Text("Data di HP: ${aset.size}")
        Text("Perubahan belum terkirim: $antrean")
        Text("Foto belum terkirim: $foto")
        Text(
            if (terakhir == 0L) "Belum pernah sinkron."
            else "Sinkron terakhir: " + DateUtils.getRelativeTimeSpanString(terakhir),
        )
        pesan?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        Button(onClick = { KerjaSinkron.mintaSekarang(context) }, enabled = !jalan, modifier = Modifier.fillMaxWidth()) {
            Text(if (jalan) "Sedang sinkron..." else "Sinkron sekarang")
        }
        Text(
            "Sinkron juga berjalan sendiri setiap kali data disimpan dan sekitar tiap 15 menit, selama HP bisa menjangkau server.",
            style = MaterialTheme.typography.bodySmall,
        )
        OutlinedButton(onClick = { tanyaLepas = true }, modifier = Modifier.fillMaxWidth()) { Text("Lepas HP dari server") }
    }

    if (tanyaLepas) {
        AlertDialog(
            onDismissRequest = { tanyaLepas = false },
            title = { Text("Lepas HP ini?") },
            text = {
                Text(
                    if (antrean > 0 || foto > 0) "Masih ada $antrean perubahan dan $foto foto yang belum terkirim. Semuanya akan hilang dari HP ini."
                    else "Semua data di HP ini dihapus. Data di server tetap aman.",
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    tanyaLepas = false
                    lingkup.launch { repo.lepas(); onLepas() }
                }) { Text("Lepas") }
            },
            dismissButton = { TextButton(onClick = { tanyaLepas = false }) { Text("Batal") } },
        )
    }
}
