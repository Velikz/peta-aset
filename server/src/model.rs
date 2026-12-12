use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::galat::Galat;

pub const TIPE_BIDANG: &[&str] = &[
    "teks",
    "teks_panjang",
    "angka",
    "pilihan",
    "tanggal",
    "ya_tidak",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bidang {
    pub kunci: String,
    pub label: String,
    pub tipe: String,
    #[serde(default)]
    pub wajib: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pilihan: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JenisData {
    pub kode: String,
    pub nama: String,
    pub warna: String,
    pub zoom_min: f64,
    pub bidang: Vec<Bidang>,
    pub urutan: i64,
    pub aktif: bool,
    pub diubah_pada: i64,
}

impl JenisData {
    pub const KOLOM: &'static str = "kode, nama, warna, zoom_min, bidang, urutan, aktif, diubah_pada";

    pub fn dari_baris(r: &Row) -> rusqlite::Result<Self> {
        let bidang: String = r.get(4)?;
        Ok(JenisData {
            kode: r.get(0)?,
            nama: r.get(1)?,
            warna: r.get(2)?,
            zoom_min: r.get(3)?,
            bidang: serde_json::from_str(&bidang).unwrap_or_default(),
            urutan: r.get(5)?,
            aktif: r.get::<_, i64>(6)? != 0,
            diubah_pada: r.get(7)?,
        })
    }

    pub fn semua(c: &Connection, hanya_aktif: bool) -> Result<Vec<Self>, Galat> {
        let sql = format!(
            "SELECT {} FROM jenis_data {} ORDER BY urutan, kode",
            Self::KOLOM,
            if hanya_aktif { "WHERE aktif = 1" } else { "" }
        );
        let mut st = c.prepare(&sql)?;
        let v = st.query_map([], Self::dari_baris)?.collect::<Result<_, _>>()?;
        Ok(v)
    }

    pub fn ambil(c: &Connection, kode: &str) -> Result<Option<Self>, Galat> {
        let sql = format!("SELECT {} FROM jenis_data WHERE kode = ?1", Self::KOLOM);
        Ok(c.query_row(&sql, [kode], Self::dari_baris).optional()?)
    }

    /// Memeriksa templat isian yang dikirim admin.
    pub fn periksa(&self) -> Result<(), Galat> {
        if !(2..=5).contains(&self.kode.len())
            || !self.kode.chars().all(|c| c.is_ascii_uppercase())
        {
            return Err(Galat::salah("Kode jenis harus 2 sampai 5 huruf besar, misalnya TNG"));
        }
        if self.nama.trim().is_empty() {
            return Err(Galat::salah("Nama jenis data wajib diisi"));
        }
        let mut kunci = std::collections::HashSet::new();
        for b in &self.bidang {
            if b.kunci.is_empty()
                || !b
                    .kunci
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            {
                return Err(Galat::salah(format!(
                    "Kunci bidang \"{}\" hanya boleh huruf kecil, angka, dan _",
                    b.kunci
                )));
            }
            if !kunci.insert(b.kunci.as_str()) {
                return Err(Galat::salah(format!("Kunci bidang \"{}\" dobel", b.kunci)));
            }
            if !TIPE_BIDANG.contains(&b.tipe.as_str()) {
                return Err(Galat::salah(format!("Tipe bidang \"{}\" tidak dikenal", b.tipe)));
            }
            if b.tipe == "pilihan" && b.pilihan.is_empty() {
                return Err(Galat::salah(format!("Bidang \"{}\" perlu daftar pilihan", b.label)));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aset {
    pub id: String,
    pub jenis: String,
    pub kode: String,
    pub lat: f64,
    pub lon: f64,
    pub atribut: Value,
    pub dibuat_oleh: String,
    pub dibuat_pada: i64,
    pub diubah_oleh: String,
    pub diubah_pada: i64,
    pub dihapus: bool,
    pub rev: i64,
}

impl Aset {
    pub const KOLOM: &'static str = "id, jenis, kode, lat, lon, atribut, dibuat_oleh, dibuat_pada, diubah_oleh, diubah_pada, dihapus, rev";

    pub fn dari_baris(r: &Row) -> rusqlite::Result<Self> {
        let atribut: String = r.get(5)?;
        Ok(Aset {
            id: r.get(0)?,
            jenis: r.get(1)?,
            kode: r.get(2)?,
            lat: r.get(3)?,
            lon: r.get(4)?,
            atribut: serde_json::from_str(&atribut).unwrap_or(Value::Object(Default::default())),
            dibuat_oleh: r.get(6)?,
            dibuat_pada: r.get(7)?,
            diubah_oleh: r.get(8)?,
            diubah_pada: r.get(9)?,
            dihapus: r.get::<_, i64>(10)? != 0,
            rev: r.get(11)?,
        })
    }

    pub fn ambil(c: &Connection, id: &str) -> Result<Option<Self>, Galat> {
        let sql = format!("SELECT {} FROM aset WHERE id = ?1", Self::KOLOM);
        Ok(c.query_row(&sql, [id], Self::dari_baris).optional()?)
    }

    pub fn daftar(c: &Connection, jenis: Option<&str>) -> Result<Vec<Self>, Galat> {
        let sql = format!(
            "SELECT {} FROM aset WHERE dihapus = 0 AND (?1 IS NULL OR jenis = ?1) ORDER BY jenis, kode",
            Self::KOLOM
        );
        let mut st = c.prepare(&sql)?;
        let v = st.query_map([jenis], Self::dari_baris)?.collect::<Result<_, _>>()?;
        Ok(v)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Foto {
    pub id: String,
    pub aset_id: String,
    pub sha256: String,
    pub ukuran: i64,
    pub dihapus: bool,
}

impl Foto {
    pub fn ambil_selesai(c: &Connection, id: &str) -> Result<Option<Self>, Galat> {
        Ok(c
            .query_row(
                "SELECT id, aset_id, sha256, ukuran, dihapus FROM foto WHERE id = ?1 AND selesai = 1",
                [id],
                |r| {
                    Ok(Foto {
                        id: r.get(0)?,
                        aset_id: r.get(1)?,
                        sha256: r.get(2)?,
                        ukuran: r.get(3)?,
                        dihapus: r.get::<_, i64>(4)? != 0,
                    })
                },
            )
            .optional()?)
    }

    /// Peta aset_id -> daftar id foto selesai, untuk tabel di web.
    pub fn per_aset(c: &Connection) -> Result<std::collections::HashMap<String, Vec<String>>, Galat> {
        let mut st = c.prepare(
            "SELECT aset_id, id FROM foto WHERE selesai = 1 AND dihapus = 0 ORDER BY dibuat_pada",
        )?;
        let mut peta: std::collections::HashMap<String, Vec<String>> = Default::default();
        for b in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (a, f) = b?;
            peta.entry(a).or_default().push(f);
        }
        Ok(peta)
    }

    pub fn jalur(dir: &std::path::Path, sha256: &str) -> std::path::PathBuf {
        dir.join("foto").join(&sha256[..2]).join(format!("{sha256}.jpg"))
    }
}

/// Memeriksa nilai atribut terhadap templat. Bidang yang tidak dikenal
/// dibiarkan (bisa berasal dari templat lama), tipe yang salah ditolak.
pub fn periksa_atribut(jenis: &JenisData, atribut: &Value, ketat_wajib: bool) -> Result<(), Galat> {
    let obj = atribut
        .as_object()
        .ok_or_else(|| Galat::salah("atribut harus berupa objek"))?;
    for b in &jenis.bidang {
        let v = obj.get(&b.kunci);
        let kosong = match v {
            None | Some(Value::Null) => true,
            Some(Value::String(s)) => s.trim().is_empty(),
            _ => false,
        };
        if kosong {
            if b.wajib && ketat_wajib {
                return Err(Galat::salah(format!("{} wajib diisi", b.label)));
            }
            continue;
        }
        let v = v.unwrap();
        let cocok = match b.tipe.as_str() {
            "angka" => v.is_number(),
            "ya_tidak" => v.is_boolean(),
            "pilihan" => v.as_str().is_some_and(|s| b.pilihan.iter().any(|p| p == s)),
            _ => v.is_string(),
        };
        if !cocok {
            return Err(Galat::salah(format!("Isian {} tidak sesuai tipe {}", b.label, b.tipe)));
        }
    }
    Ok(())
}
