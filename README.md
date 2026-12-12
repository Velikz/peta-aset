# Peta Aset

Prototipe aplikasi pendataan aset lapangan (tiang, pohon, dan jenis lain yang
bisa ditambah sendiri). Terdiri dari tiga bagian dalam satu repositori:

| Bagian | Folder | Teknologi |
|---|---|---|
| Server di STB (B860H, Armbian) | `server/` | Rust, Axum, SQLite |
| Web untuk PC (dilayani server yang sama) | `server/web/` | HTML + JavaScript, MapLibre GL |
| Aplikasi HP lapangan | `android/` | Kotlin, Jetpack Compose, MapLibre, Room, WorkManager |

## Yang sudah bisa

- Jenis data (misal **TNG** tiang, **PHN** pohon) dengan templat isian yang diatur admin dari web PC. Setiap jenis jadi satu lapisan peta.
- Kode aset otomatis per HP, contoh `TNG-07-000045` (jenis, nomor HP, urutan), tidak bentrok walau banyak HP offline.
- HP: isi data tanpa sinyal, ambil foto, posisi GPS, peta berlapis. Data dikirim sendiri saat HP bisa menjangkau server.
- Sinkron: antrean perubahan (aman diulang), ambil perubahan sejak terakhir, unggah foto bersambung (lanjut dari potongan terakhir bila putus).
- Dua HP mengubah data yang sama: yang terakhir menang, dan kejadiannya dicatat di menu **Konflik** di web PC.
- Pasang HP cukup memindai QR dari web PC. Akses HP bisa dicabut.
- Web PC: peta, tabel dengan pencarian, ubah/hapus data, ekspor CSV, Excel, GeoJSON, KML, GPX.
- Peta dasar OpenStreetMap disimpan di STB (berkas PMTiles), jadi tetap jalan tanpa internet.

Belum ada: pemeriksaan berkala (inspeksi), akses dari luar jaringan kantor (Cloudflare Tunnel), HTTPS.

## Panduan

- [Pasang server di STB](docs/pasang-stb.md)
- [Pasang aplikasi di HP](docs/pasang-hp.md)
- [Cadangan dan pemulihan](docs/pulihkan.md)
- [API sinkron](docs/api.md) (untuk pengembang)

## Build otomatis

Setiap kode masuk ke `main`, GitHub Actions menjalankan semua uji lalu membuat:

- `peta-aset-server-aarch64-unknown-linux-gnu` dan `...-armv7-...` (biner STB),
- `peta-aset-apk` (APK Android, bisa dipasang menimpa versi sebelumnya).

Unduh dari tab **Actions** > build terakhir > **Artifacts**. Tag `v0.1.0` dan seterusnya juga membuat halaman Rilis.

## Mengembangkan

```sh
# Server
cd server
cargo test
PETA_DATA=./data cargo run -- atur-sandi
PETA_DATA=./data cargo run           # buka http://localhost:8080

# Logika sinkron Android (tanpa Android SDK)
cd android
./gradlew -p inti test
# Uji dua HP melawan server yang sedang jalan:
PETA_UJI_URL=http://127.0.0.1:8080 PETA_UJI_SANDI=sandi-anda ./gradlew -p inti test --rerun-tasks

# APK (perlu Android SDK)
./gradlew :app:assembleDebug
```

Perubahan struktur database: tambah berkas baru bernomor di `server/migrations/`
(misal `0003_inspeksi.sql`) dan daftarkan di `server/src/db.rs`. Jangan mengubah
berkas migrasi yang sudah dipakai. Di HP, naikkan versi Room dan tambah `Migration`.

## Catatan keamanan prototipe

- Kunci tanda tangan APK (`android/app/kunci-prototipe.jks`) sengaja disimpan di repositori supaya APK dari build otomatis bisa saling menimpa. Sebelum dipakai sungguhan, buat kunci baru dan simpan di GitHub Secrets (`KUNCI_SANDI`, `KUNCI_ALIAS`).
- Lalu lintas HP ke server masih HTTP biasa, jadi hanya untuk jaringan lokal kantor. HTTPS ikut saat Cloudflare Tunnel dipasang.
