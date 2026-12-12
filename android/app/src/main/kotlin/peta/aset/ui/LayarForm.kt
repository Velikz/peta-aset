package peta.aset.ui

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import peta.aset.data.AsetLokal
import peta.aset.data.FotoLokal
import peta.aset.data.Repositori
import peta.aset.data.StatusAset
import peta.aset.inti.Bidang
import peta.aset.inti.JsonPeta
import peta.aset.inti.Validasi
import java.io.File
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LayarForm(repo: Repositori, buka: BukaForm, onTutup: () -> Unit) {
    val context = LocalContext.current
    val lingkup = rememberCoroutineScope()
    val semuaJenis by repo.jenis.collectAsStateWithLifecycle(emptyList())

    var lama by remember { mutableStateOf<AsetLokal?>(null) }
    var dimuat by remember { mutableStateOf(buka.asetId == null) }
    val isian = remember { mutableStateMapOf<String, String>() }
    var lat by remember { mutableStateOf(buka.lat?.let { fmt(it) } ?: "") }
    var lon by remember { mutableStateOf(buka.lon?.let { fmt(it) } ?: "") }
    val fotoBaru = remember { mutableStateListOf<File>() }
    var galat by remember { mutableStateOf<List<String>>(emptyList()) }
    var pesan by remember { mutableStateOf<String?>(null) }
    var sibuk by remember { mutableStateOf(false) }
    var tanyaHapus by remember { mutableStateOf(false) }

    LaunchedEffect(buka.asetId) {
        val id = buka.asetId ?: return@LaunchedEffect
        val a = repo.db.dao().aset(id)
        if (a == null) {
            onTutup()
            return@LaunchedEffect
        }
        lama = a
        lat = fmt(a.lat)
        lon = fmt(a.lon)
        val atribut = JsonPeta.parseToJsonElement(a.atribut) as JsonObject
        atribut.forEach { (k, v) -> isian[k] = Validasi.keTeks(v) }
        dimuat = true
    }

    val kodeJenis = lama?.jenis ?: buka.jenis
    val jenis = semuaJenis.firstOrNull { it.kode == kodeJenis }
    val aliranFoto = remember(lama?.id) { lama?.let { repo.fotoAset(it.id) } ?: flowOf(emptyList()) }
    val fotoLama by aliranFoto.collectAsStateWithLifecycle(emptyList())

    fun ambilGps() {
        if (!adaIzinLokasi(context)) {
            pesan = "Izin lokasi belum diberikan."
            return
        }
        lingkup.launch {
            pesan = "Mencari lokasi GPS..."
            val lok = Lokasi.ambil(context)
            if (lok == null) {
                pesan = "Lokasi belum didapat. Pastikan GPS menyala, atau isi koordinat manual."
            } else {
                lat = fmt(lok.latitude)
                lon = fmt(lok.longitude)
                pesan = "Akurasi sekitar ${lok.accuracy.toInt()} m"
            }
        }
    }
    LaunchedEffect(Unit) { if (buka.asetId == null && buka.lat == null) ambilGps() }

    val kamera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { berhasil ->
        if (berhasil) {
            lingkup.launch {
                val f = withContext(Dispatchers.IO) { Foto.simpanKecil(context, Foto.berkasKamera(context)) }
                if (f != null) fotoBaru += f else pesan = "Foto gagal disimpan."
            }
        }
    }
    fun bukaKamera() {
        val berkas = Foto.berkasKamera(context)
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.berkas", berkas)
        kamera.launch(uri)
    }
    val izinKamera = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { boleh ->
        if (boleh) bukaKamera() else pesan = "Izin kamera ditolak."
    }

    fun tutup() {
        fotoBaru.forEach { it.delete() }
        onTutup()
    }

    fun simpan() {
        val j = jenis ?: return
        val atribut = JsonObject(
            j.bidang.mapNotNull { b -> Validasi.keJson(b, isian[b.kunci].orEmpty())?.let { b.kunci to it } }.toMap<String, JsonElement>(),
        )
        val la = lat.replace(',', '.').toDoubleOrNull()
        val lo = lon.replace(',', '.').toDoubleOrNull()
        val g = Validasi.periksa(j, atribut).toMutableList()
        if (la == null || lo == null || !Validasi.koordinatSah(la, lo)) g += "Koordinat belum benar"
        galat = g
        if (g.isNotEmpty()) return
        sibuk = true
        lingkup.launch {
            repo.simpanAset(lama, j, la!!, lo!!, atribut, fotoBaru.toList())
            fotoBaru.clear()
            sibuk = false
            onTutup()
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(lama?.kode ?: "Data baru: ${jenis?.nama ?: ""}") },
                navigationIcon = { IconButton(onClick = { tutup() }) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Kembali") } },
                actions = {
                    if (lama != null) IconButton(onClick = { tanyaHapus = true }) { Icon(Icons.Default.Delete, "Hapus") }
                },
            )
        },
    ) { isi ->
        if (!dimuat) return@Scaffold
        if (jenis == null) {
            Text("Jenis data \"$kodeJenis\" belum ada di HP. Sinkronkan dulu.", Modifier.padding(isi).padding(20.dp))
            return@Scaffold
        }
        Column(
            Modifier.padding(isi).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            lama?.takeIf { it.status == StatusAset.DITOLAK }?.let {
                Text("Ditolak server: ${it.pesan ?: ""}. Perbaiki lalu simpan lagi.", color = MaterialTheme.colorScheme.error)
            }
            Text("Lokasi", style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(lat, { lat = it }, label = { Text("Lintang") }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.weight(1f))
                OutlinedTextField(lon, { lon = it }, label = { Text("Bujur") }, singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.weight(1f))
            }
            OutlinedButton(onClick = { ambilGps() }) { Text("Pakai lokasi GPS sekarang") }
            pesan?.let { Text(it, style = MaterialTheme.typography.bodySmall) }

            jenis.bidang.forEach { b -> IsianBidang(b, isian[b.kunci].orEmpty()) { isian[b.kunci] = it } }

            Text("Foto", style = MaterialTheme.typography.titleSmall)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                fotoLama.forEach { f -> GambarFoto(repo, f) }
                fotoBaru.forEach { f -> GambarBerkas(f) }
            }
            OutlinedButton(onClick = {
                if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) bukaKamera()
                else izinKamera.launch(Manifest.permission.CAMERA)
            }) { Text("Ambil foto") }

            galat.forEach { Text(it, color = MaterialTheme.colorScheme.error) }
            Button(onClick = { simpan() }, enabled = !sibuk, modifier = Modifier.fillMaxWidth()) {
                Text(if (sibuk) "Menyimpan..." else "Simpan")
            }
            Text(
                "Data tersimpan di HP dan dikirim ke server saat terhubung.",
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }

    if (tanyaHapus) {
        AlertDialog(
            onDismissRequest = { tanyaHapus = false },
            title = { Text("Hapus ${lama?.kode}?") },
            text = { Text("Data ini juga akan dihapus dari server saat sinkron.") },
            confirmButton = {
                TextButton(onClick = {
                    tanyaHapus = false
                    lama?.let { a -> lingkup.launch { repo.hapusAset(a); onTutup() } }
                }) { Text("Hapus") }
            },
            dismissButton = { TextButton(onClick = { tanyaHapus = false }) { Text("Batal") } },
        )
    }
}

private fun fmt(v: Double) = String.format(Locale.US, "%.6f", v)

@Composable
private fun IsianBidang(b: Bidang, nilai: String, ubah: (String) -> Unit) {
    val label = if (b.wajib) "${b.label} *" else b.label
    when (b.tipe) {
        "pilihan" -> {
            var buka by remember { mutableStateOf(false) }
            Box(Modifier.fillMaxWidth()) {
                OutlinedTextField(nilai, {}, label = { Text(label) }, readOnly = true, singleLine = true, modifier = Modifier.fillMaxWidth())
                Box(Modifier.matchParentSize().clickable { buka = true })
                DropdownMenu(expanded = buka, onDismissRequest = { buka = false }) {
                    DropdownMenuItem(text = { Text("(kosong)") }, onClick = { ubah(""); buka = false })
                    b.pilihan.forEach { p -> DropdownMenuItem(text = { Text(p) }, onClick = { ubah(p); buka = false }) }
                }
            }
        }
        "ya_tidak" -> Column {
            Text(label, style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(selected = nilai == "ya", onClick = { ubah(if (nilai == "ya") "" else "ya") }, label = { Text("Ya") })
                FilterChip(selected = nilai == "tidak", onClick = { ubah(if (nilai == "tidak") "" else "tidak") }, label = { Text("Tidak") })
            }
        }
        "angka" -> OutlinedTextField(nilai, ubah, label = { Text(label) }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal), modifier = Modifier.fillMaxWidth())
        "tanggal" -> OutlinedTextField(nilai, ubah, label = { Text(label) }, singleLine = true,
            placeholder = { Text("TTTT-BB-HH, misal 2026-12-12") }, modifier = Modifier.fillMaxWidth())
        "teks_panjang" -> OutlinedTextField(nilai, ubah, label = { Text(label) }, minLines = 3, modifier = Modifier.fillMaxWidth())
        else -> OutlinedTextField(nilai, ubah, label = { Text(label) }, singleLine = true, modifier = Modifier.fillMaxWidth())
    }
}

@Composable
private fun GambarFoto(repo: Repositori, f: FotoLokal) {
    val gambar by produceState<ImageBitmap?>(null, f.id) {
        value = repo.berkasFoto(f)?.let { muatKecil(it) }
    }
    KotakGambar(gambar, if (!f.selesai) "belum terkirim" else null)
}

@Composable
private fun GambarBerkas(berkas: File) {
    val gambar by produceState<ImageBitmap?>(null, berkas) { value = muatKecil(berkas) }
    KotakGambar(gambar, "baru")
}

@Composable
private fun KotakGambar(gambar: ImageBitmap?, catatan: String?) {
    Column {
        Box(Modifier.size(110.dp)) {
            if (gambar != null) {
                Image(gambar, null, contentScale = ContentScale.Crop, modifier = Modifier.fillMaxSize())
            } else {
                Text("...", Modifier.padding(8.dp))
            }
        }
        catatan?.let { Text(it, style = MaterialTheme.typography.labelSmall) }
    }
}

private suspend fun muatKecil(berkas: File): ImageBitmap? = withContext(Dispatchers.IO) {
    val o = BitmapFactory.Options().apply { inSampleSize = 4 }
    BitmapFactory.decodeFile(berkas.absolutePath, o)?.asImageBitmap()
}
