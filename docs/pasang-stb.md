# Memasang server di STB B860H (Armbian)

Waktu: sekitar 30 menit. Perlu: STB yang sudah berisi Armbian, flashdisk atau SSD USB
untuk data, dan PC di jaringan yang sama.

## 1. Pilih biner yang cocok

Masuk ke STB lewat SSH, lalu jalankan `uname -m`:

- `aarch64` → pakai `peta-aset-server-aarch64-unknown-linux-gnu`
- `armv7l` → pakai `peta-aset-server-armv7-unknown-linux-gnueabihf`

Unduh dari tab **Actions** (build terakhir, bagian Artifacts) atau halaman Rilis di GitHub.

## 2. Siapkan folder data di USB

Data sebaiknya di USB, bukan memori internal STB, supaya awet dan mudah dipindah.

```sh
sudo mkdir -p /mnt/usb
# ganti sda1 dengan nama USB Anda (cek dengan lsblk)
echo '/dev/sda1 /mnt/usb ext4 defaults,nofail 0 2' | sudo tee -a /etc/fstab
sudo mount -a
sudo mkdir -p /mnt/usb/peta-aset
sudo ln -s /mnt/usb/peta-aset /var/lib/peta-aset
sudo useradd --system --home /var/lib/peta-aset peta
sudo chown -R peta:peta /mnt/usb/peta-aset
```

## 3. Pasang server

```sh
sudo cp peta-aset-server-aarch64-unknown-linux-gnu /usr/local/bin/peta-aset-server
sudo chmod +x /usr/local/bin/peta-aset-server
sudo -u peta PETA_DATA=/var/lib/peta-aset peta-aset-server atur-sandi   # sandi admin web, minimal 8 huruf
sudo cp peta-aset.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now peta-aset
```

Cek: buka `http://ALAMAT-IP-STB:8080` dari PC, masuk dengan sandi tadi.
Status server bisa dilihat di `http://ALAMAT-IP-STB:8080/kesehatan`.

Beri STB alamat IP tetap di router (DHCP reservation), karena HP menyimpan alamat ini.

## 4. Peta dasar tanpa internet

Tanpa berkas peta, server memakai peta OpenStreetMap daring (perlu internet). Untuk
peta yang tersimpan di STB, buat potongan wilayah kerja dengan alat `pmtiles` di PC
(https://github.com/protomaps/go-pmtiles/releases):

```sh
# contoh wilayah: ganti bbox dengan batas wilayah kerja (bujur-min,lintang-min,bujur-maks,lintang-maks)
pmtiles extract https://build.protomaps.com/20261201.pmtiles dasar.pmtiles \
  --bbox=106.6,-6.4,107.1,-6.0 --maxzoom=15
```

Nama berkas build terbaru ada di https://maps.protomaps.com/builds/. Salin hasilnya ke
`/var/lib/peta-aset/peta/dasar.pmtiles` (milik pengguna `peta`). Tidak perlu restart.
Satu kabupaten sampai zoom 15 biasanya puluhan sampai ratusan MB.

## 5. Cadangan harian

```sh
sudo cp cadangkan.sh /usr/local/bin/ && sudo chmod +x /usr/local/bin/cadangkan.sh
sudo crontab -e
# tambahkan baris:
0 2 * * * /usr/local/bin/cadangkan.sh >> /var/log/peta-aset-cadangan.log 2>&1
```

Cadangan ada di `/var/backups/peta-aset` (14 terakhir). Taruh salinan di tempat lain
juga, misal Google Drive lewat `rclone` (lihat komentar di `cadangkan.sh`). Cara memulihkan
ada di [pulihkan.md](pulihkan.md).

## Pengaturan lain

| Variabel | Bawaan | Arti |
|---|---|---|
| `PETA_DATA` | `./data` | Folder database, foto, peta |
| `PETA_ALAMAT` | `0.0.0.0:8080` | Alamat dan port server |
| `PETA_URL` | (kosong) | Alamat publik, misal saat nanti lewat Cloudflare Tunnel |
| `RUST_LOG` | `info` | Banyaknya catatan log (`journalctl -u peta-aset`) |

## Memperbarui server

```sh
sudo systemctl stop peta-aset
sudo cp peta-aset-server-BARU /usr/local/bin/peta-aset-server
sudo systemctl start peta-aset
```

Struktur database diperbarui otomatis saat server mulai. Buat cadangan dulu sebelum memperbarui.
