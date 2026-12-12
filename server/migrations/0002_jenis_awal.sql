-- 0002: jenis data awal untuk prototipe. Admin bisa mengubahnya di web PC.
INSERT INTO jenis_data (kode, nama, warna, zoom_min, urutan, diubah_pada, bidang) VALUES
('TNG', 'Aset tiang', '#d62728', 0, 1, 0, '[
  {"kunci":"nomor_tiang","label":"Nomor tiang","tipe":"teks","wajib":true},
  {"kunci":"penyulang","label":"Penyulang","tipe":"teks","wajib":false},
  {"kunci":"jenis_tiang","label":"Jenis tiang","tipe":"pilihan","wajib":false,"pilihan":["Beton","Besi","Kayu"]},
  {"kunci":"tinggi_m","label":"Tinggi (m)","tipe":"angka","wajib":false},
  {"kunci":"kondisi","label":"Kondisi","tipe":"pilihan","wajib":true,"pilihan":["Baik","Miring","Retak","Rusak"]},
  {"kunci":"tanggal_pasang","label":"Tanggal pasang","tipe":"tanggal","wajib":false},
  {"kunci":"keterangan","label":"Keterangan","tipe":"teks_panjang","wajib":false}
]'),
('PHN', 'Pohon', '#2ca02c', 14, 2, 0, '[
  {"kunci":"jenis_pohon","label":"Jenis pohon","tipe":"teks","wajib":true},
  {"kunci":"tinggi_m","label":"Tinggi (m)","tipe":"angka","wajib":false},
  {"kunci":"jarak_jaringan_m","label":"Jarak ke jaringan (m)","tipe":"angka","wajib":false},
  {"kunci":"perlu_rabas","label":"Perlu dirabas","tipe":"ya_tidak","wajib":true},
  {"kunci":"aset_terdekat","label":"Kode aset terdekat","tipe":"teks","wajib":false},
  {"kunci":"keterangan","label":"Keterangan","tipe":"teks_panjang","wajib":false}
]');

INSERT INTO perubahan (tabel, baris_id) VALUES ('jenis', 'TNG'), ('jenis', 'PHN');
