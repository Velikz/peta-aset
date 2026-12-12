package peta.aset.ui

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.RectF
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Place
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.Snackbar
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.expressions.Expression
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.Property
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.Feature
import org.maplibre.geojson.FeatureCollection
import org.maplibre.geojson.Point
import peta.aset.data.AsetLokal
import peta.aset.data.Repositori
import peta.aset.data.StatusAset
import peta.aset.inti.JenisData

fun adaIzinLokasi(context: Context) =
    ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LayarPeta(repo: Repositori, modifier: Modifier, onBuka: (BukaForm) -> Unit) {
    val context = LocalContext.current
    val asetAtauNull by repo.aset.collectAsStateWithLifecycle(null)
    val aset = asetAtauNull ?: emptyList()
    val jenis by repo.jenis.collectAsStateWithLifecycle(emptyList())
    val tampil = remember { mutableStateMapOf<String, Boolean>() }
    var peta by remember { mutableStateOf<MapLibreMap?>(null) }
    var gaya by remember { mutableStateOf<Style?>(null) }
    var sudahArah by remember { mutableStateOf(false) }
    var pilihJenis by remember { mutableStateOf<LatLng?>(null) }
    var pilihJenisGps by remember { mutableStateOf(false) }
    var pesan by remember { mutableStateOf<String?>(null) }
    val lingkup = rememberCoroutineScope()
    val jenisTerkini by rememberUpdatedState(jenis)
    val onBukaTerkini by rememberUpdatedState(onBuka)

    val mapView = remember { MapView(context) }
    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner) {
        var dibuat = false
        val pengamat = LifecycleEventObserver { _, e ->
            when (e) {
                Lifecycle.Event.ON_CREATE -> if (!dibuat) { mapView.onCreate(null); dibuat = true }
                Lifecycle.Event.ON_START -> mapView.onStart()
                Lifecycle.Event.ON_RESUME -> mapView.onResume()
                Lifecycle.Event.ON_PAUSE -> mapView.onPause()
                Lifecycle.Event.ON_STOP -> mapView.onStop()
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(pengamat)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(pengamat)
            if (lifecycleOwner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) mapView.onPause()
            if (lifecycleOwner.lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) mapView.onStop()
            mapView.onDestroy()
        }
    }

    LaunchedEffect(mapView) {
        mapView.getMapAsync { m ->
            peta = m
            m.addOnMapClickListener { titik ->
                val p = m.projection.toScreenLocation(titik)
                val lapis = jenisTerkini.map { "lapis-${it.kode}" }.toTypedArray()
                val f = m.queryRenderedFeatures(RectF(p.x - 24, p.y - 24, p.x + 24, p.y + 24), *lapis).firstOrNull()
                val id = f?.getStringProperty("id")
                if (id != null) onBukaTerkini(BukaForm(asetId = id))
                id != null
            }
            m.addOnMapLongClickListener { titik ->
                pilihJenisGps = false
                pilihJenis = titik
                true
            }
        }
    }

    LaunchedEffect(peta) {
        val m = peta ?: return@LaunchedEffect
        val json = repo.gayaPeta()
        m.setStyle(Style.Builder().fromJson(json)) { gaya = it }
    }

    LaunchedEffect(gaya, aset, jenis, tampil.toMap()) {
        val s = gaya ?: return@LaunchedEffect
        perbaruiLapisan(s, jenis, aset, tampil)
        val m = peta
        if (!sudahArah && m != null && asetAtauNull != null) {
            sudahArah = true
            arahkanAwal(m, aset)
        }
    }

    Box(modifier.fillMaxSize()) {
        AndroidView({ mapView }, Modifier.fillMaxSize())

        Column(Modifier.fillMaxWidth().padding(8.dp)) {
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                jenis.filter { it.aktif }.forEach { j ->
                    FilterChip(
                        selected = tampil[j.kode] != false,
                        onClick = { tampil[j.kode] = tampil[j.kode] == false },
                        label = { Text("${j.nama} (${aset.count { it.jenis == j.kode }})") },
                    )
                }
            }
        }

        Column(
            Modifier.align(Alignment.BottomEnd).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            horizontalAlignment = Alignment.End,
        ) {
            SmallFloatingActionButton(onClick = {
                if (!adaIzinLokasi(context)) {
                    pesan = "Izin lokasi belum diberikan. Buka pengaturan aplikasi untuk mengizinkannya."
                    return@SmallFloatingActionButton
                }
                lingkup.launch {
                    pesan = "Mencari lokasi..."
                    val lok = Lokasi.ambil(context)
                    pesan = if (lok == null) "Lokasi belum didapat. Pastikan GPS menyala." else null
                    if (lok != null) peta?.animateCamera(CameraUpdateFactory.newLatLngZoom(LatLng(lok.latitude, lok.longitude), 17.0))
                }
            }) { Icon(Icons.Default.Place, contentDescription = "Lokasi saya") }
            FloatingActionButton(onClick = {
                pilihJenisGps = true
                pilihJenis = peta?.cameraPosition?.target ?: LatLng(0.0, 0.0)
            }) { Icon(Icons.Default.Add, contentDescription = "Tambah data") }
        }

        pesan?.let { teks ->
            Snackbar(Modifier.align(Alignment.BottomStart).padding(16.dp).padding(end = 72.dp)) { Text(teks) }
            LaunchedEffect(teks) { delay(4000); if (pesan == teks) pesan = null }
        }
    }

    val titik = pilihJenis
    if (titik != null) {
        AlertDialog(
            onDismissRequest = { pilihJenis = null },
            title = { Text("Tambah data") },
            text = {
                Column {
                    Text(
                        if (pilihJenisGps) "Lokasi diambil dari GPS HP. Bisa diubah di formulir."
                        else "Lokasi di titik yang Anda tekan.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    jenis.filter { it.aktif }.forEach { j ->
                        TextButton(onClick = {
                            pilihJenis = null
                            onBuka(
                                if (pilihJenisGps) BukaForm(jenis = j.kode)
                                else BukaForm(jenis = j.kode, lat = titik.latitude, lon = titik.longitude),
                            )
                        }) { Text("${j.nama} (${j.kode})") }
                    }
                    if (jenis.isEmpty()) Text("Jenis data belum diterima dari server. Sinkronkan dulu.")
                }
            },
            confirmButton = {},
            dismissButton = { TextButton(onClick = { pilihJenis = null }) { Text("Batal") } },
        )
    }
}

private fun perbaruiLapisan(s: Style, jenis: List<JenisData>, aset: List<AsetLokal>, tampil: Map<String, Boolean>) {
    for (j in jenis) {
        val idSumber = "sumber-${j.kode}"
        val idLapis = "lapis-${j.kode}"
        val fitur = aset.filter { it.jenis == j.kode }.map { a ->
            Feature.fromGeometry(Point.fromLngLat(a.lon, a.lat)).apply {
                addStringProperty("id", a.id)
                addNumberProperty("status", a.status)
            }
        }
        val kumpulan = FeatureCollection.fromFeatures(fitur)
        val sumber = s.getSourceAs<GeoJsonSource>(idSumber)
        if (sumber == null) {
            s.addSource(GeoJsonSource(idSumber, kumpulan))
            val lapis = CircleLayer(idLapis, idSumber).withProperties(
                PropertyFactory.circleRadius(7f),
                PropertyFactory.circleColor(j.warna),
                PropertyFactory.circleStrokeWidth(2f),
                PropertyFactory.circleStrokeColor(
                    Expression.switchCase(
                        Expression.eq(Expression.get("status"), Expression.literal(StatusAset.MENUNGGU)), Expression.literal("#FF9800"),
                        Expression.eq(Expression.get("status"), Expression.literal(StatusAset.DITOLAK)), Expression.literal("#D50000"),
                        Expression.literal("#FFFFFF"),
                    ),
                ),
            )
            lapis.minZoom = j.zoomMin.toFloat()
            s.addLayer(lapis)
        } else {
            sumber.setGeoJson(kumpulan)
        }
        s.getLayer(idLapis)?.setProperties(
            PropertyFactory.visibility(if (tampil[j.kode] == false || !j.aktif) Property.NONE else Property.VISIBLE),
        )
    }
}

private fun arahkanAwal(m: MapLibreMap, aset: List<AsetLokal>) {
    when {
        aset.isEmpty() -> m.moveCamera(CameraUpdateFactory.newLatLngZoom(LatLng(-2.5, 118.0), 4.0))
        aset.size == 1 -> m.moveCamera(CameraUpdateFactory.newLatLngZoom(LatLng(aset[0].lat, aset[0].lon), 16.0))
        else -> {
            val b = LatLngBounds.Builder()
            aset.forEach { b.include(LatLng(it.lat, it.lon)) }
            runCatching { m.moveCamera(CameraUpdateFactory.newLatLngBounds(b.build(), 80)) }
        }
    }
}
