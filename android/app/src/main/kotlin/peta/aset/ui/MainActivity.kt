package peta.aset.ui

import android.Manifest
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.LocationOn
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import peta.aset.PetaAsetApp
import peta.aset.data.Repositori

/** Isian formulir yang sedang dibuka. */
data class BukaForm(val asetId: String? = null, val jenis: String? = null, val lat: Double? = null, val lon: Double? = null)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val repo = (application as PetaAsetApp).repo
        setContent {
            MaterialTheme(colorScheme = lightColorScheme(primary = Color(0xFF1565C0), secondary = Color(0xFF2E7D32))) {
                Aplikasi(repo)
            }
        }
    }
}

@Composable
fun Aplikasi(repo: Repositori) {
    var terpasang by remember { mutableStateOf(repo.pengaturan.terpasang) }
    if (!terpasang) {
        LayarPasang(repo) { terpasang = true }
        return
    }

    val mintaIzin = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { }
    LaunchedEffect(Unit) {
        mintaIzin.launch(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION))
    }

    var tab by rememberSaveable { mutableStateOf(0) }
    var form by remember { mutableStateOf<BukaForm?>(null) }

    val f = form
    if (f != null) {
        BackHandler { form = null }
        LayarForm(repo, f) { form = null }
        return
    }

    Scaffold(
        bottomBar = {
            NavigationBar {
                NavigationBarItem(tab == 0, { tab = 0 }, { Icon(Icons.Default.LocationOn, null) }, label = { Text("Peta") })
                NavigationBarItem(tab == 1, { tab = 1 }, { Icon(Icons.AutoMirrored.Filled.List, null) }, label = { Text("Daftar") })
                NavigationBarItem(tab == 2, { tab = 2 }, { Icon(Icons.Default.Refresh, null) }, label = { Text("Sinkron") })
            }
        },
    ) { isi ->
        val m = Modifier.padding(isi)
        when (tab) {
            0 -> LayarPeta(repo, m, onBuka = { form = it })
            1 -> LayarDaftar(repo, m, onBuka = { form = BukaForm(asetId = it) })
            else -> LayarSinkron(repo, m, onLepas = { terpasang = false })
        }
    }
}
