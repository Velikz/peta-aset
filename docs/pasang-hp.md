# Memasang aplikasi di HP lapangan

Perlu: HP Android 8.0 atau lebih baru, dan HP terhubung ke Wi-Fi yang sama dengan STB saat dipasangkan.

1. Unduh `peta-aset-apk` dari tab **Actions** di GitHub (build terakhir), buka zip-nya, kirim berkas `.apk` ke HP.
2. Buka berkas APK di HP. Bila diminta, izinkan "pasang dari sumber ini".
3. Di PC, buka web Peta Aset, menu **HP lapangan**, isi nama HP, tekan **Buat QR**. QR berlaku 15 menit.
4. Di HP, buka Peta Aset, tekan **Pindai QR**, arahkan ke layar PC. Izinkan kamera dan lokasi.
5. HP langsung mengambil jenis data dan semua data dari server.

## Memakai di lapangan

- **Tambah data**: tombol + di peta (lokasi dari GPS), atau tekan lama di peta (lokasi titik itu). Pilih jenis, isi, ambil foto, Simpan.
- Data tersimpan di HP walau tanpa sinyal. Titik bergaris **oranye** berarti belum terkirim, **merah** berarti ditolak server (buka dan perbaiki).
- Sinkron berjalan sendiri setelah menyimpan dan sekitar tiap 15 menit, selama HP bisa menjangkau STB. Bisa juga ditekan manual di menu **Sinkron**.
- Foto besar dikirim per potongan, jadi bila sinyal putus pengiriman lanjut dari bagian terakhir.

## Mengganti atau kehilangan HP

Di web PC, menu **HP lapangan**, tekan **Cabut** pada HP itu. HP tersebut tidak bisa sinkron lagi.
Data yang sudah terkirim tetap aman di server. Untuk HP pengganti, pasangkan ulang dengan QR baru.

Jangan tekan **Lepas HP dari server** sebelum menu Sinkron menunjukkan 0 perubahan dan 0 foto belum terkirim.
