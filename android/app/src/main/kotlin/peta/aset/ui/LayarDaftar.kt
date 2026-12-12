package peta.aset.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import peta.aset.data.Repositori
import peta.aset.data.StatusAset

@Composable
fun LayarDaftar(repo: Repositori, modifier: Modifier, onBuka: (String) -> Unit) {
    val aset by repo.aset.collectAsStateWithLifecycle(emptyList())
    val jenis by repo.jenis.collectAsStateWithLifecycle(emptyList())
    var cari by rememberSaveable { mutableStateOf("") }
    val namaJenis = jenis.associate { it.kode to it.nama }
    val tersaring = if (cari.isBlank()) aset else aset.filter {
        it.kode.contains(cari, ignoreCase = true) || it.atribut.contains(cari, ignoreCase = true)
    }

    Column(modifier.fillMaxSize()) {
        OutlinedTextField(
            cari, { cari = it },
            leadingIcon = { Icon(Icons.Default.Search, null) },
            label = { Text("Cari kode atau isian") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth().padding(12.dp),
        )
        Text(
            "${tersaring.size} dari ${aset.size} data",
            style = MaterialTheme.typography.labelMedium,
            modifier = Modifier.padding(horizontal = 16.dp),
        )
        LazyColumn(Modifier.fillMaxSize()) {
            items(tersaring, key = { it.id }) { a ->
                val status = when (a.status) {
                    StatusAset.MENUNGGU -> "Belum terkirim"
                    StatusAset.DITOLAK -> "Ditolak server: ${a.pesan ?: ""}"
                    else -> "Tersimpan di server"
                }
                ListItem(
                    headlineContent = { Text(a.kode) },
                    supportingContent = { Text("${namaJenis[a.jenis] ?: a.jenis} · $status") },
                    modifier = Modifier.clickable { onBuka(a.id) },
                )
                HorizontalDivider()
            }
        }
    }
}
