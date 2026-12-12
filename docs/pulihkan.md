# Cadangan dan pemulihan

## Isi cadangan

Setiap berkas `peta-aset-TANGGAL.tar.gz` berisi:

- `peta-aset.db`: seluruh data, jenis data, HP terdaftar, catatan konflik,
- `foto/`: semua foto.

Sandi admin dan izin HP ikut tersimpan, jadi HP yang sudah dipasangkan tetap jalan setelah dipulihkan.

## Memulihkan ke STB yang sama atau STB baru

1. Pasang server seperti di [pasang-stb.md](pasang-stb.md) langkah 1–3 (boleh lewati `atur-sandi`).
2. Hentikan server dan pulihkan data:

```sh
sudo systemctl stop peta-aset
cd /var/lib/peta-aset
sudo mv peta-aset.db peta-aset.db.lama 2>/dev/null || true
sudo rm -f peta-aset.db-wal peta-aset.db-shm
sudo tar -xzf /lokasi/peta-aset-20261212-0200.tar.gz
sudo chown -R peta:peta /var/lib/peta-aset
sudo systemctl start peta-aset
```

3. Cek `http://ALAMAT-IP-STB:8080/kesehatan`: jumlah aset dan foto harus sesuai.
4. Berkas peta dasar (`peta/dasar.pmtiles`) tidak ikut cadangan karena bisa dibuat ulang. Salin lagi bila STB baru.
5. Bila alamat IP STB berubah, HP perlu dipasangkan ulang dengan QR.

Data yang dibuat HP setelah waktu cadangan tetap ada di HP masing-masing selama belum
terkirim, dan akan terkirim ke server yang sudah dipulihkan. Data yang sudah terkirim
setelah cadangan dibuat perlu diisi ulang, jadi cadangan harian penting.

## Salinan database saja

```sh
sudo -u peta PETA_DATA=/var/lib/peta-aset peta-aset-server cadangkan /tmp/salinan.db
```

Aman dijalankan saat server sedang berjalan.
