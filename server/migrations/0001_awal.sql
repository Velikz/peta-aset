-- 0001: tabel dasar. Jangan ubah berkas migrasi yang sudah dirilis;
-- tambahkan berkas baru bernomor berikutnya.

CREATE TABLE pengaturan (
    kunci TEXT PRIMARY KEY,
    nilai TEXT NOT NULL
);

-- Jenis data (Aset tiang, Pohon, ...). Kolom bidang berisi templat isian (JSON).
CREATE TABLE jenis_data (
    kode        TEXT PRIMARY KEY CHECK (length(kode) BETWEEN 2 AND 5 AND kode = upper(kode)),
    nama        TEXT NOT NULL,
    warna       TEXT NOT NULL DEFAULT '#1f77b4',
    zoom_min    REAL NOT NULL DEFAULT 0,
    bidang      TEXT NOT NULL DEFAULT '[]',
    urutan      INTEGER NOT NULL DEFAULT 0,
    aktif       INTEGER NOT NULL DEFAULT 1,
    diubah_pada INTEGER NOT NULL
);

-- HP yang sudah dipasangkan. Token disimpan sebagai hash SHA-256.
CREATE TABLE perangkat (
    id             TEXT PRIMARY KEY,
    nama           TEXT NOT NULL,
    kode           TEXT NOT NULL UNIQUE,
    token_hash     TEXT NOT NULL UNIQUE,
    dibuat_pada    INTEGER NOT NULL,
    terakhir_sinkron INTEGER,
    dicabut        INTEGER NOT NULL DEFAULT 0
);

-- Kode pasang sekali pakai yang ditampilkan sebagai QR di web PC.
CREATE TABLE kode_pasang (
    kode        TEXT PRIMARY KEY,
    kedaluwarsa INTEGER NOT NULL,
    dipakai     INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE aset (
    id          TEXT PRIMARY KEY,           -- UUIDv7 dari HP atau server
    jenis       TEXT NOT NULL REFERENCES jenis_data(kode),
    kode        TEXT NOT NULL UNIQUE,       -- contoh TNG-07-000045
    lat         REAL NOT NULL CHECK (lat BETWEEN -90 AND 90),
    lon         REAL NOT NULL CHECK (lon BETWEEN -180 AND 180),
    atribut     TEXT NOT NULL DEFAULT '{}',
    dibuat_oleh TEXT NOT NULL,              -- id perangkat, atau 'web'
    dibuat_pada INTEGER NOT NULL,
    diubah_oleh TEXT NOT NULL,
    diubah_pada INTEGER NOT NULL,
    dihapus     INTEGER NOT NULL DEFAULT 0,
    rev         INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX aset_jenis ON aset(jenis, dihapus);
CREATE INDEX aset_posisi ON aset(lat, lon);

CREATE TABLE foto (
    id          TEXT PRIMARY KEY,
    aset_id     TEXT NOT NULL REFERENCES aset(id),
    sha256      TEXT NOT NULL,
    ukuran      INTEGER NOT NULL,
    diterima    INTEGER NOT NULL DEFAULT 0,
    selesai     INTEGER NOT NULL DEFAULT 0,
    dibuat_pada INTEGER NOT NULL,
    dihapus     INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX foto_aset ON foto(aset_id);

-- Satu baris per objek: nomor urut perubahan terakhirnya.
-- HP meminta "semua perubahan setelah nomor N".
CREATE TABLE perubahan (
    seq      INTEGER PRIMARY KEY AUTOINCREMENT,
    tabel    TEXT NOT NULL,
    baris_id TEXT NOT NULL,
    UNIQUE (tabel, baris_id)
);

-- Mutasi dari HP yang sudah diproses, supaya kiriman ulang tidak dobel.
CREATE TABLE mutasi_diterima (
    id           TEXT PRIMARY KEY,
    perangkat_id TEXT NOT NULL,
    hasil        TEXT NOT NULL,
    diterima_pada INTEGER NOT NULL
);

-- Catatan bila dua pihak mengubah aset yang sama. Yang terakhir dipakai,
-- versi lama disimpan di sini untuk diperiksa admin.
CREATE TABLE konflik (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    aset_id     TEXT NOT NULL,
    data_lama   TEXT NOT NULL,
    data_baru   TEXT NOT NULL,
    perangkat_id TEXT NOT NULL,
    dicatat_pada INTEGER NOT NULL,
    ditinjau    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE sesi (
    token_hash  TEXT PRIMARY KEY,
    kedaluwarsa INTEGER NOT NULL
);
