// Web PC Peta Aset. Tanpa langkah build: cukup HTML, CSS, dan modul JS ini.
import * as maplibregl from './vendor/maplibre-gl.mjs';

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];

const keadaan = { jenis: [], aset: [], peta: null, modeTambah: false, sembunyi: new Set() };

function el(tag, atr = {}, ...anak) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(atr)) {
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (v !== undefined && v !== null && v !== false) e.setAttribute(k, v === true ? '' : v);
  }
  for (const a of anak.flat()) e.append(a instanceof Node ? a : document.createTextNode(a ?? ''));
  return e;
}

async function api(metode, jalur, isi) {
  const r = await fetch(jalur, {
    method: metode,
    headers: isi ? { 'Content-Type': 'application/json' } : {},
    body: isi ? JSON.stringify(isi) : undefined,
    credentials: 'same-origin',
  });
  if (r.status === 401) { tampilMasuk(); throw new Error('Perlu masuk lagi'); }
  if (r.status === 204) return null;
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(data.galat || `Gagal (${r.status})`);
  return data;
}

function nilaiTeks(v) {
  if (v === true) return 'Ya';
  if (v === false) return 'Tidak';
  return v ?? '';
}
const jenisDari = (kode) => keadaan.jenis.find((j) => j.kode === kode);
const waktu = (ms) => (ms ? new Date(ms).toLocaleString('id-ID') : '-');
const gmaps = (a) => `https://www.google.com/maps/search/?api=1&query=${a.lat},${a.lon}`;

// ---------- masuk ----------
function tampilMasuk() { $('#aplikasi').hidden = true; $('#layar-masuk').hidden = false; }

$('#form-masuk').addEventListener('submit', async (e) => {
  e.preventDefault();
  $('#galat-masuk').textContent = '';
  try {
    await api('POST', '/admin/api/masuk', { sandi: e.target.sandi.value });
    e.target.reset();
    await mulai();
  } catch (err) { $('#galat-masuk').textContent = err.message; }
});

$('#tombol-keluar').addEventListener('click', async () => { await api('POST', '/admin/api/keluar'); tampilMasuk(); });

// ---------- tab ----------
$$('nav button').forEach((b) => b.addEventListener('click', () => pilihTab(b.dataset.tab)));
function pilihTab(nama) {
  $$('nav button').forEach((b) => b.classList.toggle('aktif', b.dataset.tab === nama));
  $$('.tab').forEach((t) => (t.hidden = t.id !== `tab-${nama}`));
  if (nama === 'peta') keadaan.peta?.resize();
  if (nama === 'tabel') gambarTabel();
  if (nama === 'jenis') gambarDaftarJenis();
  if (nama === 'perangkat') muatPerangkat();
  if (nama === 'konflik') muatKonflik();
}

// ---------- data ----------
async function muatData() {
  [keadaan.jenis, keadaan.aset] = await Promise.all([api('GET', '/admin/api/jenis-data'), api('GET', '/admin/api/aset')]);
  const pilihan = keadaan.jenis.filter((j) => j.aktif).map((j) => el('option', { value: j.kode }, j.nama));
  $('#jenis-tambah').replaceChildren(...pilihan.map((o) => o.cloneNode(true)));
  const lamaTabel = $('#jenis-tabel').value;
  $('#jenis-tabel').replaceChildren(el('option', { value: '' }, 'Semua jenis'), ...pilihan);
  $('#jenis-tabel').value = lamaTabel;
  gambarLapisan();
  perbaruiPeta();
  if (!$('#tab-tabel').hidden) gambarTabel();
}

// ---------- peta ----------
function siapkanPeta() {
  const protokol = new pmtiles.Protocol();
  maplibregl.addProtocol('pmtiles', protokol.tile);
  keadaan.peta = new maplibregl.Map({
    container: 'peta',
    style: '/peta/gaya.json',
    center: [106.8272, -6.1754],
    zoom: 10,
    attributionControl: { compact: true },
  });
  keadaan.peta.addControl(new maplibregl.NavigationControl(), 'top-right');
  keadaan.peta.addControl(new maplibregl.ScaleControl(), 'bottom-left');
  keadaan.peta.on('load', () => { perbaruiPeta(true); });
  keadaan.peta.on('click', (e) => {
    if (!keadaan.modeTambah) return;
    keadaan.modeTambah = false;
    $('#tombol-tambah').textContent = 'Klik peta untuk menambah';
    keadaan.peta.getCanvas().style.cursor = '';
    bukaAset(null, $('#jenis-tambah').value, e.lngLat);
  });
}

function geojsonJenis(kode) {
  return {
    type: 'FeatureCollection',
    features: keadaan.aset.filter((a) => a.jenis === kode).map((a) => ({
      type: 'Feature', id: undefined,
      geometry: { type: 'Point', coordinates: [a.lon, a.lat] },
      properties: { id: a.id },
    })),
  };
}

function perbaruiPeta(pusatkan = false) {
  const p = keadaan.peta;
  if (!p || !p.isStyleLoaded()) return;
  for (const j of keadaan.jenis) {
    const sumber = `aset-${j.kode}`;
    const data = geojsonJenis(j.kode);
    if (p.getSource(sumber)) {
      p.getSource(sumber).setData(data);
    } else {
      p.addSource(sumber, { type: 'geojson', data, cluster: true, clusterMaxZoom: 15, clusterRadius: 40 });
      p.addLayer({
        id: `${sumber}-kelompok`, type: 'circle', source: sumber, filter: ['has', 'point_count'], minzoom: j.zoom_min,
        paint: { 'circle-color': j.warna, 'circle-opacity': 0.6, 'circle-radius': ['step', ['get', 'point_count'], 12, 20, 16, 100, 22], 'circle-stroke-width': 2, 'circle-stroke-color': '#fff' },
      });
      p.addLayer({
        id: `${sumber}-titik`, type: 'circle', source: sumber, filter: ['!', ['has', 'point_count']], minzoom: j.zoom_min,
        paint: { 'circle-color': j.warna, 'circle-radius': ['interpolate', ['linear'], ['zoom'], 10, 4, 18, 9], 'circle-stroke-width': 1.5, 'circle-stroke-color': '#fff' },
      });
      p.on('click', `${sumber}-titik`, (e) => { if (!keadaan.modeTambah) tampilPopup(e.features[0].properties.id, e.lngLat); });
      p.on('click', `${sumber}-kelompok`, async (e) => {
        const z = await p.getSource(sumber).getClusterExpansionZoom(e.features[0].properties.cluster_id);
        p.easeTo({ center: e.features[0].geometry.coordinates, zoom: z });
      });
      for (const l of [`${sumber}-titik`, `${sumber}-kelompok`]) {
        p.on('mouseenter', l, () => (p.getCanvas().style.cursor = 'pointer'));
        p.on('mouseleave', l, () => (p.getCanvas().style.cursor = keadaan.modeTambah ? 'crosshair' : ''));
      }
    }
    const tampak = keadaan.sembunyi.has(j.kode) ? 'none' : 'visible';
    p.setLayoutProperty(`${sumber}-titik`, 'visibility', tampak);
    p.setLayoutProperty(`${sumber}-kelompok`, 'visibility', tampak);
  }
  if (pusatkan && keadaan.aset.length) {
    const b = new maplibregl.LngLatBounds();
    keadaan.aset.forEach((a) => b.extend([a.lon, a.lat]));
    p.fitBounds(b, { padding: 60, maxZoom: 16, duration: 0 });
  }
}

function gambarLapisan() {
  $('#daftar-lapisan').replaceChildren(...keadaan.jenis.map((j) => {
    const n = keadaan.aset.filter((a) => a.jenis === j.kode).length;
    const kotak = el('input', { type: 'checkbox', onchange: (e) => {
      e.target.checked ? keadaan.sembunyi.delete(j.kode) : keadaan.sembunyi.add(j.kode);
      perbaruiPeta();
    } });
    kotak.checked = !keadaan.sembunyi.has(j.kode);
    return el('label', { class: 'lapisan' }, kotak, el('span', { class: 'titik-warna', style: `background:${j.warna}` }), `${j.nama} (${n})`);
  }));
}

function tampilPopup(id, lngLat) {
  const a = keadaan.aset.find((x) => x.id === id);
  if (!a) return;
  const j = jenisDari(a.jenis);
  const isi = el('div', {},
    el('strong', {}, a.kode), el('div', { class: 'redup' }, j?.nama ?? a.jenis),
    el('table', {}, ...(j?.bidang ?? []).filter((b) => a.atribut[b.kunci] !== undefined && a.atribut[b.kunci] !== '')
      .map((b) => el('tr', {}, el('td', { class: 'redup' }, b.label), el('td', {}, String(nilaiTeks(a.atribut[b.kunci])))))),
    a.foto.length ? el('div', { class: 'popup-foto' }, el('img', { src: `/admin/api/foto/${a.foto[0]}`, loading: 'lazy', alt: 'Foto aset' }),
      a.foto.length > 1 ? el('div', { class: 'redup' }, `+${a.foto.length - 1} foto lain`) : '') : '',
    el('div', { class: 'baris-alat' }, el('button', { onclick: () => bukaAset(a) }, 'Ubah'), el('a', { href: gmaps(a), target: '_blank', rel: 'noopener' }, 'Google Maps')),
  );
  new maplibregl.Popup({ maxWidth: '300px' }).setLngLat(lngLat).setDOMContent(isi).addTo(keadaan.peta);
}

$('#tombol-tambah').addEventListener('click', () => {
  keadaan.modeTambah = !keadaan.modeTambah;
  $('#tombol-tambah').textContent = keadaan.modeTambah ? 'Batal menambah' : 'Klik peta untuk menambah';
  keadaan.peta.getCanvas().style.cursor = keadaan.modeTambah ? 'crosshair' : '';
});

// ---------- dialog aset ----------
let asetDiubah = null;
function inputBidang(b, nilai) {
  const nama = `f_${b.kunci}`;
  let input;
  if (b.tipe === 'pilihan') {
    input = el('select', { name: nama, required: b.wajib }, el('option', { value: '' }, '—'), ...b.pilihan.map((p) => el('option', { value: p }, p)));
    input.value = nilai ?? '';
  } else if (b.tipe === 'ya_tidak') {
    input = el('select', { name: nama, required: b.wajib }, el('option', { value: '' }, '—'), el('option', { value: 'true' }, 'Ya'), el('option', { value: 'false' }, 'Tidak'));
    input.value = nilai === true ? 'true' : nilai === false ? 'false' : '';
  } else if (b.tipe === 'teks_panjang') {
    input = el('textarea', { name: nama, rows: 2, required: b.wajib });
    input.value = nilai ?? '';
  } else {
    input = el('input', { name: nama, required: b.wajib, type: b.tipe === 'angka' ? 'number' : b.tipe === 'tanggal' ? 'date' : 'text', step: b.tipe === 'angka' ? 'any' : undefined });
    input.value = nilai ?? '';
  }
  return el('label', {}, `${b.label}${b.wajib ? ' *' : ''}`, input);
}

function bukaAset(a, kodeJenis, lngLat) {
  asetDiubah = a;
  const j = jenisDari(a ? a.jenis : kodeJenis);
  if (!j) return alert('Pilih jenis data dulu');
  const f = $('#form-aset');
  f.dataset.jenis = j.kode;
  $('#judul-aset').textContent = a ? `${a.kode} · ${j.nama}` : `Tambah ${j.nama}`;
  f.lat.value = a ? a.lat : lngLat.lat.toFixed(7);
  f.lon.value = a ? a.lon : lngLat.lng.toFixed(7);
  $('#isian-aset').replaceChildren(...j.bidang.map((b) => inputBidang(b, a?.atribut[b.kunci])));
  $('#foto-aset').replaceChildren(...(a?.foto ?? []).map((id) => el('a', { href: `/admin/api/foto/${id}`, target: '_blank' }, el('img', { src: `/admin/api/foto/${id}`, loading: 'lazy', alt: 'Foto aset' }))));
  $('#tombol-hapus-aset').hidden = !a;
  $('#tautan-gmaps').hidden = !a;
  if (a) $('#tautan-gmaps').href = gmaps(a);
  $('#galat-aset').textContent = '';
  $('#dialog-aset').showModal();
}

$('#tombol-batal-aset').addEventListener('click', () => $('#dialog-aset').close());

$('#form-aset').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = e.target;
  const j = jenisDari(f.dataset.jenis);
  const atribut = asetDiubah ? { ...asetDiubah.atribut } : {};
  for (const b of j.bidang) {
    const v = f[`f_${b.kunci}`].value;
    if (v === '') { delete atribut[b.kunci]; continue; }
    atribut[b.kunci] = b.tipe === 'angka' ? Number(v) : b.tipe === 'ya_tidak' ? v === 'true' : v;
  }
  const isi = { jenis: j.kode, lat: Number(f.lat.value), lon: Number(f.lon.value), atribut };
  try {
    if (asetDiubah) await api('PUT', `/admin/api/aset/${asetDiubah.id}`, isi);
    else await api('POST', '/admin/api/aset', isi);
    $('#dialog-aset').close();
    await muatData();
  } catch (err) { $('#galat-aset').textContent = err.message; }
});

$('#tombol-hapus-aset').addEventListener('click', async () => {
  if (!asetDiubah || !confirm(`Hapus ${asetDiubah.kode}? HP lapangan juga akan menghapusnya saat sinkron.`)) return;
  try {
    await api('DELETE', `/admin/api/aset/${asetDiubah.id}`);
    $('#dialog-aset').close();
    await muatData();
  } catch (err) { $('#galat-aset').textContent = err.message; }
});

// ---------- tabel ----------
$('#jenis-tabel').addEventListener('change', gambarTabel);
$('#cari-tabel').addEventListener('input', gambarTabel);
$$('[data-ekspor]').forEach((b) => b.addEventListener('click', () => {
  const jenis = $('#jenis-tabel').value;
  location.href = `/admin/api/ekspor?format=${b.dataset.ekspor}${jenis ? `&jenis=${jenis}` : ''}`;
}));

function gambarTabel() {
  const kode = $('#jenis-tabel').value;
  const cari = $('#cari-tabel').value.trim().toLowerCase();
  const jenisTampil = kode ? [jenisDari(kode)] : keadaan.jenis;
  const bidang = [];
  const kunci = new Set();
  jenisTampil.forEach((j) => j?.bidang.forEach((b) => { if (!kunci.has(b.kunci)) { kunci.add(b.kunci); bidang.push(b); } }));
  let baris = keadaan.aset.filter((a) => !kode || a.jenis === kode);
  if (cari) baris = baris.filter((a) => (a.kode + ' ' + Object.values(a.atribut).join(' ')).toLowerCase().includes(cari));
  const kepala = el('tr', {}, el('th', {}, 'Kode'), kode ? '' : el('th', {}, 'Jenis'), ...bidang.map((b) => el('th', {}, b.label)), el('th', {}, 'Foto'), el('th', {}, 'Diubah'));
  const isi = baris.slice(0, 2000).map((a) => el('tr', { onclick: () => bukaAset(a) },
    el('td', {}, a.kode), kode ? '' : el('td', {}, jenisDari(a.jenis)?.nama ?? a.jenis),
    ...bidang.map((b) => el('td', {}, String(nilaiTeks(a.atribut[b.kunci])))),
    el('td', {}, String(a.foto.length)), el('td', {}, waktu(a.diubah_pada))));
  $('#tabel-aset').replaceChildren(el('thead', {}, kepala), el('tbody', {}, ...isi));
  $('#ringkas-tabel').textContent = `${baris.length} data${baris.length > 2000 ? ' (2000 pertama ditampilkan; pakai pencarian atau ekspor)' : ''}`;
}

// ---------- jenis data ----------
const TIPE = { teks: 'Teks', teks_panjang: 'Teks panjang', angka: 'Angka', pilihan: 'Pilihan', tanggal: 'Tanggal', ya_tidak: 'Ya / tidak' };
let jenisDipilih = null;

function gambarDaftarJenis() {
  $('#daftar-jenis').replaceChildren(...keadaan.jenis.map((j) => el('li', {
    class: jenisDipilih === j.kode ? 'aktif' : '', onclick: () => bukaJenis(j),
  }, el('span', { class: 'titik-warna', style: `background:${j.warna}` }), `${j.nama} (${j.kode})${j.aktif ? '' : ' · nonaktif'}`)));
}

function barisBidang(b = { kunci: '', label: '', tipe: 'teks', wajib: false, pilihan: [] }) {
  const tipe = el('select', { name: 'tipe' }, ...Object.entries(TIPE).map(([k, v]) => el('option', { value: k }, v)));
  tipe.value = b.tipe;
  const wajib = el('input', { type: 'checkbox', name: 'wajib' });
  wajib.checked = !!b.wajib;
  const tr = el('tr', {},
    el('td', {}, el('input', { name: 'kunci', value: b.kunci, placeholder: 'nomor_tiang', pattern: '[a-z0-9_]+', required: true })),
    el('td', {}, el('input', { name: 'label', value: b.label, required: true })),
    el('td', {}, tipe), el('td', {}, wajib),
    el('td', {}, el('input', { name: 'pilihan', value: (b.pilihan ?? []).join(', ') })),
    el('td', {}, el('button', { type: 'button', class: 'tipis', title: 'Naikkan', onclick: () => tr.previousElementSibling?.before(tr) }, '↑'),
      el('button', { type: 'button', class: 'tipis', title: 'Hapus isian', onclick: () => tr.remove() }, '✕')));
  return tr;
}

function bukaJenis(j) {
  jenisDipilih = j?.kode ?? null;
  gambarDaftarJenis();
  const f = $('#form-jenis');
  f.hidden = false;
  $('#judul-form-jenis').textContent = j ? `Ubah ${j.nama}` : 'Jenis data baru';
  f.kode.value = j?.kode ?? '';
  f.kode.readOnly = !!j;
  f.nama.value = j?.nama ?? '';
  f.warna.value = j?.warna ?? '#ff7f0e';
  f.zoom_min.value = j?.zoom_min ?? 0;
  f.urutan.value = j?.urutan ?? keadaan.jenis.length + 1;
  f.aktif.checked = j ? j.aktif : true;
  $('#bidang-jenis').replaceChildren(...(j?.bidang ?? []).map(barisBidang));
  $('#pesan-jenis').textContent = '';
}

$('#tombol-jenis-baru').addEventListener('click', () => bukaJenis(null));
$('#tombol-tambah-bidang').addEventListener('click', () => $('#bidang-jenis').append(barisBidang()));
$('#form-jenis').addEventListener('submit', async (e) => {
  e.preventDefault();
  const f = e.target;
  const bidang = [...$('#bidang-jenis').children].map((tr) => {
    const q = (n) => tr.querySelector(`[name=${n}]`);
    return {
      kunci: q('kunci').value.trim(), label: q('label').value.trim(), tipe: q('tipe').value, wajib: q('wajib').checked,
      pilihan: q('pilihan').value.split(',').map((s) => s.trim()).filter(Boolean),
    };
  });
  const isi = {
    kode: f.kode.value.trim().toUpperCase(), nama: f.nama.value.trim(), warna: f.warna.value,
    zoom_min: Number(f.zoom_min.value || 0), urutan: Number(f.urutan.value || 0), aktif: f.aktif.checked,
    bidang, diubah_pada: 0,
  };
  try {
    await api('PUT', `/admin/api/jenis-data/${isi.kode}`, isi);
    jenisDipilih = isi.kode;
    $('#pesan-jenis').textContent = 'Tersimpan. HP akan menerima templat baru saat sinkron berikutnya.';
    await muatData();
    gambarDaftarJenis();
  } catch (err) { $('#pesan-jenis').textContent = err.message; }
});

// ---------- perangkat ----------
let pewaktuQr = null;
$('#tombol-pasang').addEventListener('click', async () => {
  const k = await api('POST', '/admin/api/pasang');
  $('#gambar-qr').innerHTML = k.qr_svg; // SVG dibuat oleh server sendiri
  $('#kode-pasang').textContent = k.kode;
  $('#url-pasang').textContent = k.url;
  $('#kotak-qr').hidden = false;
  clearInterval(pewaktuQr);
  pewaktuQr = setInterval(() => {
    const sisa = Math.max(0, Math.round((k.kedaluwarsa - Date.now()) / 1000));
    $('#sisa-waktu').textContent = sisa ? `Berlaku ${Math.floor(sisa / 60)} menit ${sisa % 60} detik lagi` : 'Kedaluwarsa. Buat kode baru.';
    if (!sisa) { clearInterval(pewaktuQr); $('#gambar-qr').replaceChildren(); }
    if (sisa % 5 === 0) muatPerangkat();
  }, 1000);
});

async function muatPerangkat() {
  const daftar = await api('GET', '/admin/api/perangkat');
  $('#tabel-perangkat').replaceChildren(
    el('thead', {}, el('tr', {}, el('th', {}, 'Kode'), el('th', {}, 'Nama'), el('th', {}, 'Sinkron terakhir'), el('th', {}, ''))),
    el('tbody', {}, ...daftar.map((p) => el('tr', {},
      el('td', {}, p.kode), el('td', {}, p.nama), el('td', {}, waktu(p.terakhir_sinkron)),
      el('td', {}, p.dicabut ? el('span', { class: 'redup' }, 'Dicabut') : el('button', { class: 'bahaya', onclick: async () => {
        if (!confirm(`Cabut akses ${p.nama}? HP itu tidak bisa sinkron lagi sampai dipasangkan ulang.`)) return;
        await api('POST', `/admin/api/perangkat/${p.id}/cabut`);
        muatPerangkat();
      } }, 'Cabut'))))));
}

// ---------- konflik ----------
async function muatKonflik() {
  const daftar = await api('GET', '/admin/api/konflik');
  $('#jumlah-konflik').hidden = !daftar.length;
  $('#jumlah-konflik').textContent = daftar.length;
  if ($('#tab-konflik').hidden) return;
  const ringkas = (d) => Object.entries(d?.atribut ?? {}).map(([k, v]) => `${k}: ${nilaiTeks(v)}`).join('; ');
  $('#tabel-konflik').replaceChildren(
    el('thead', {}, el('tr', {}, el('th', {}, 'Waktu'), el('th', {}, 'Aset'), el('th', {}, 'Dari HP'), el('th', {}, 'Versi tertimpa'), el('th', {}, 'Versi dipakai'))),
    el('tbody', {}, ...daftar.map((k) => el('tr', {},
      el('td', {}, waktu(k.dicatat_pada)), el('td', {}, k.kode ?? k.aset_id), el('td', {}, k.perangkat ?? '-'),
      el('td', {}, ringkas(k.data_lama)), el('td', {}, ringkas(k.data_baru))))));
}

// ---------- mulai ----------
async function mulai() {
  const s = await api('GET', '/admin/api/saya');
  if (!s.masuk) return tampilMasuk();
  $('#layar-masuk').hidden = true;
  $('#aplikasi').hidden = false;
  if (!keadaan.peta) siapkanPeta();
  await muatData();
  muatKonflik();
  const k = await api('GET', '/kesehatan');
  $('#info-server').textContent = `${k.aset} aset · ${k.foto} foto · v${k.versi}`;
}

setInterval(() => { if (!$('#aplikasi').hidden && !$('#dialog-aset').open) muatData().catch(() => {}); }, 60000);
mulai().catch((e) => console.error(e));
