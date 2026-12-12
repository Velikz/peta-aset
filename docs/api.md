# API sinkron (untuk pengembang)

Semua jawaban JSON. Galat: `{"galat": "pesan"}` dengan kode HTTP 400/401/404/409/500.
HP memakai header `Authorization: Bearer TOKEN` dari pemasangan.

## Pasang HP

`POST /api/v1/pasang` — `{"kode_pasang": "ABCD2345", "nama_perangkat": "HP Andi"}`
→ `{"perangkat_id", "kode_perangkat": "07", "token"}`.
Kode pasang dibuat admin di web (`POST /admin/api/pasang`), berlaku 15 menit, sekali pakai.
Isi QR: `{"v":1,"url":"http://192.168.1.10:8080","kode":"ABCD2345"}`.

## Data

- `GET /api/v1/jenis-data` — daftar jenis dan templat isian.
- `GET /api/v1/penghitung` — nomor urut terbesar per jenis untuk HP ini, `{"TNG": 45}`.
- `POST /api/v1/kirim` — `{"mutasi":[{"id": UUID, "op": "simpan"|"hapus", "aset": {...}}]}`.
  Setiap mutasi dijawab `diterima`, `duplikat` (id sudah pernah diterima; aman diulang) atau
  `ditolak` beserta `pesan`. Mutasi yang ditolak tidak menghalangi mutasi berikutnya.
  `aset.rev_dasar` adalah revisi yang terakhir dilihat HP; bila server sudah lebih baru dan
  diubah HP lain, perubahan tetap diterapkan (yang terakhir menang) dan dicatat di `konflik`.
- `GET /api/v1/perubahan?sejak=N&batas=500` — aset, foto, dan jenis yang berubah setelah
  nomor urut `N`. Jawaban `sampai` adalah kursor berikutnya; `lagi: true` berarti ambil lagi.

## Foto

- `PUT /api/v1/foto/{id}?aset=ID&sha256=HEX&ukuran=BYTE&mulai=POSISI` — isi: potongan biner
  (maks 2 MB). Bila `mulai` tidak sama dengan posisi yang sudah diterima server, jawaban 409
  berisi `diterima`, dan HP melanjutkan dari sana. Setelah lengkap, hash diperiksa.
- `GET /api/v1/foto/{id}/status` — `{"diterima", "selesai"}`.
- `GET /api/v1/foto/{id}` — berkas JPEG.

## Lain-lain

- `GET /kesehatan` — status server, jumlah aset dan foto.
- `GET /peta/gaya.json` — gaya peta MapLibre (PMTiles lokal bila ada).
- `GET /admin/api/ekspor?format=csv|xlsx|geojson|kml|gpx&jenis=TNG` — ekspor (perlu masuk admin).

Kode lengkap: `server/src/api_hp.rs`, `server/src/api_admin.rs`. Klien Kotlin:
`android/inti/src/main/kotlin/peta/aset/inti/KlienServer.kt`.
