//! API untuk aplikasi Android. Semua jalur di bawah `/api/v1`.
//!
//! Alur singkat:
//! 1. `POST /api/v1/pasang` dengan kode dari QR -> token perangkat.
//! 2. `POST /api/v1/kirim` mengirim antrean perubahan (idempoten per id mutasi).
//! 3. `PUT /api/v1/foto/{id}` mengunggah foto per potongan, bisa dilanjutkan.
//! 4. `GET /api/v1/perubahan?sejak=N` mengambil perubahan setelah nomor N.
//!
//! Rincian ada di docs/api.md.

use std::io::{Seek, Write};

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{FromRequestParts, Path, Query, State},
    http::{HeaderMap, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    Keadaan,
    galat::Galat,
    model::{Aset, Foto, JenisData, periksa_atribut},
    util::{catat_perubahan, kode_aset, sekarang_ms, sha256_hex, token_acak, urai_kode_aset},
};

pub fn rute() -> Router<Keadaan> {
    Router::new()
        .route("/api/v1/pasang", post(pasang))
        .route("/api/v1/jenis-data", get(jenis_data))
        .route("/api/v1/penghitung", get(penghitung))
        .route("/api/v1/kirim", post(kirim))
        .route("/api/v1/perubahan", get(perubahan))
        .route("/api/v1/foto/{id}", put(unggah_foto).get(unduh_foto))
        .route("/api/v1/foto/{id}/status", get(status_foto))
}

/// HP yang sudah dipasangkan, dikenali dari header `Authorization: Bearer`.
pub struct Perangkat {
    pub id: String,
    pub kode: String,
}

impl FromRequestParts<Keadaan> for Perangkat {
    type Rejection = Galat;

    async fn from_request_parts(parts: &mut Parts, k: &Keadaan) -> Result<Self, Galat> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .ok_or(Galat::TidakMasuk)?;
        let h = sha256_hex(token.trim().as_bytes());
        k.db.jalankan(move |c| {
            c.query_row(
                "SELECT id, kode FROM perangkat WHERE token_hash = ?1 AND dicabut = 0",
                [h],
                |r| Ok(Perangkat { id: r.get(0)?, kode: r.get(1)? }),
            )
            .optional()?
            .ok_or(Galat::TidakMasuk)
        })
        .await
    }
}

#[derive(Deserialize)]
pub struct PermintaanPasang {
    pub kode_pasang: String,
    pub nama_perangkat: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct HasilPasang {
    pub perangkat_id: String,
    pub kode_perangkat: String,
    pub token: String,
}

async fn pasang(
    State(k): State<Keadaan>,
    Json(p): Json<PermintaanPasang>,
) -> Result<Json<HasilPasang>, Galat> {
    let nama = p.nama_perangkat.trim().chars().take(60).collect::<String>();
    if nama.is_empty() {
        return Err(Galat::salah("Nama perangkat wajib diisi"));
    }
    let kode_pasang = p.kode_pasang.trim().to_uppercase();
    k.db.jalankan(move |c| {
        let tx = c.transaction()?;
        let berlaku = tx.execute(
            "UPDATE kode_pasang SET dipakai = 1 WHERE kode = ?1 AND dipakai = 0 AND kedaluwarsa > ?2",
            (&kode_pasang, sekarang_ms()),
        )?;
        if berlaku == 0 {
            return Err(Galat::salah(
                "Kode pasang salah, sudah dipakai, atau kedaluwarsa. Buat kode baru di web PC.",
            ));
        }
        // Kode perangkat 2 digit (01..99), lalu 3 digit bila habis.
        let terbesar: i64 = tx.query_row(
            "SELECT coalesce(max(CAST(kode AS INTEGER)), 0) FROM perangkat",
            [],
            |r| r.get(0),
        )?;
        let urut = terbesar + 1;
        let kode = if urut < 100 { format!("{urut:02}") } else { format!("{urut:03}") };
        let token = token_acak();
        let id = crate::util::uuid_baru();
        tx.execute(
            "INSERT INTO perangkat (id, nama, kode, token_hash, dibuat_pada) VALUES (?1, ?2, ?3, ?4, ?5)",
            (&id, &nama, &kode, sha256_hex(token.as_bytes()), sekarang_ms()),
        )?;
        tx.commit()?;
        tracing::info!("perangkat {nama} dipasangkan dengan kode {kode}");
        Ok(Json(HasilPasang { perangkat_id: id, kode_perangkat: kode, token }))
    })
    .await
}

async fn jenis_data(_p: Perangkat, State(k): State<Keadaan>) -> Result<Json<Vec<JenisData>>, Galat> {
    k.db.jalankan(|c| Ok(Json(JenisData::semua(c, true)?))).await
}

/// Nomor urut terakhir yang dipakai perangkat ini per jenis. Dipakai HP
/// setelah dipasang ulang supaya tidak membuat kode aset yang sama.
async fn penghitung(p: Perangkat, State(k): State<Keadaan>) -> Result<Json<Value>, Galat> {
    k.db.jalankan(move |c| {
        let mut st = c.prepare("SELECT kode FROM aset WHERE kode LIKE '%-' || ?1 || '-%'")?;
        let mut hasil = serde_json::Map::new();
        for kode in st.query_map([&p.kode], |r| r.get::<_, String>(0))? {
            let kode = kode?;
            if let Some((j, pk, u)) = urai_kode_aset(&kode) {
                if pk == p.kode {
                    let lama = hasil.get(j).and_then(|v| v.as_i64()).unwrap_or(0);
                    hasil.insert(j.to_string(), json!(lama.max(u)));
                }
            }
        }
        Ok(Json(Value::Object(hasil)))
    })
    .await
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct Mutasi {
    /// Id unik mutasi (UUID dari HP). Kiriman ulang dengan id sama diabaikan.
    pub id: String,
    /// "simpan" atau "hapus".
    pub op: String,
    pub aset: AsetMasuk,
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct AsetMasuk {
    pub id: String,
    #[serde(default)]
    pub jenis: Option<String>,
    #[serde(default)]
    pub kode: Option<String>,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    #[serde(default)]
    pub atribut: Option<Value>,
    #[serde(default)]
    pub dibuat_pada: Option<i64>,
    #[serde(default)]
    pub diubah_pada: Option<i64>,
    /// Revisi server yang terakhir dilihat HP sebelum mengubah (0 = baru).
    #[serde(default)]
    pub rev_dasar: Option<i64>,
}

#[derive(Deserialize)]
pub struct Kiriman {
    pub mutasi: Vec<Mutasi>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct HasilMutasi {
    pub id: String,
    /// "diterima", "duplikat", atau "ditolak" (tidak perlu dikirim ulang).
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pesan: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rev: Option<i64>,
}

async fn kirim(
    p: Perangkat,
    State(k): State<Keadaan>,
    Json(kiriman): Json<Kiriman>,
) -> Result<Json<Value>, Galat> {
    if kiriman.mutasi.len() > 500 {
        return Err(Galat::salah("Paling banyak 500 mutasi per kiriman"));
    }
    k.db.jalankan(move |c| {
        let mut hasil = Vec::with_capacity(kiriman.mutasi.len());
        for m in kiriman.mutasi {
            hasil.push(proses_mutasi(c, &p, m)?);
        }
        c.execute(
            "UPDATE perangkat SET terakhir_sinkron = ?1 WHERE id = ?2",
            (sekarang_ms(), &p.id),
        )?;
        Ok(Json(json!({ "hasil": hasil })))
    })
    .await
}

fn proses_mutasi(c: &mut Connection, p: &Perangkat, m: Mutasi) -> Result<HasilMutasi, Galat> {
    let tx = c.transaction()?;
    let lama: Option<String> = tx
        .query_row(
            "SELECT hasil FROM mutasi_diterima WHERE id = ?1",
            [&m.id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(lama) = lama {
        let mut h: HasilMutasi = serde_json::from_str(&lama)?;
        if h.status == "diterima" {
            h.status = "duplikat".into();
        }
        return Ok(h);
    }
    let hasil = match terapkan(&tx, p, &m) {
        Ok(rev) => HasilMutasi { id: m.id.clone(), status: "diterima".into(), pesan: None, rev },
        Err(Galat::Salah(pesan)) => {
            HasilMutasi { id: m.id.clone(), status: "ditolak".into(), pesan: Some(pesan), rev: None }
        }
        Err(e) => return Err(e),
    };
    tx.execute(
        "INSERT INTO mutasi_diterima (id, perangkat_id, hasil, diterima_pada) VALUES (?1, ?2, ?3, ?4)",
        (&m.id, &p.id, serde_json::to_string(&hasil)?, sekarang_ms()),
    )?;
    tx.commit()?;
    Ok(hasil)
}

fn terapkan(c: &Connection, p: &Perangkat, m: &Mutasi) -> Result<Option<i64>, Galat> {
    let a = &m.aset;
    if uuid::Uuid::parse_str(&a.id).is_err() {
        return Err(Galat::salah("id aset harus UUID"));
    }
    let ada = Aset::ambil(c, &a.id)?;
    let sekarang = sekarang_ms();
    match m.op.as_str() {
        "hapus" => {
            let Some(ada) = ada else { return Ok(None) };
            if ada.dihapus {
                return Ok(Some(ada.rev));
            }
            let rev = ada.rev + 1;
            c.execute(
                "UPDATE aset SET dihapus = 1, rev = ?1, diubah_oleh = ?2, diubah_pada = ?3 WHERE id = ?4",
                (rev, &p.id, a.diubah_pada.unwrap_or(sekarang), &a.id),
            )?;
            catat_perubahan(c, "aset", &a.id)?;
            Ok(Some(rev))
        }
        "simpan" => {
            let jenis_kode = a.jenis.as_deref().ok_or_else(|| Galat::salah("jenis wajib"))?;
            let jenis = JenisData::ambil(c, jenis_kode)?
                .ok_or_else(|| Galat::salah(format!("Jenis data {jenis_kode} tidak dikenal")))?;
            let kode = a.kode.as_deref().ok_or_else(|| Galat::salah("kode aset wajib"))?;
            match urai_kode_aset(kode) {
                Some((j, _, _)) if j == jenis.kode => {}
                _ => return Err(Galat::salah(format!("Kode aset {kode} tidak sesuai jenis {}", jenis.kode))),
            }
            let (lat, lon) = match (a.lat, a.lon) {
                (Some(lat), Some(lon))
                    if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) =>
                {
                    (lat, lon)
                }
                _ => return Err(Galat::salah("Koordinat tidak valid")),
            };
            let atribut = a.atribut.clone().unwrap_or_else(|| json!({}));
            periksa_atribut(&jenis, &atribut, false)?;
            let pemakai_kode: Option<String> = c
                .query_row("SELECT id FROM aset WHERE kode = ?1", [kode], |r| r.get(0))
                .optional()?;
            if pemakai_kode.as_deref().is_some_and(|id| id != a.id) {
                return Err(Galat::salah(format!("Kode aset {kode} sudah dipakai aset lain")));
            }
            let diubah_pada = a.diubah_pada.unwrap_or(sekarang);
            let atribut_teks = serde_json::to_string(&atribut)?;
            let rev = match ada {
                None => {
                    c.execute(
                        "INSERT INTO aset (id, jenis, kode, lat, lon, atribut, dibuat_oleh, dibuat_pada, diubah_oleh, diubah_pada, rev)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?7, ?9, 1)",
                        rusqlite::params![a.id, jenis.kode, kode, lat, lon, atribut_teks, p.id, a.dibuat_pada.unwrap_or(diubah_pada), diubah_pada],
                    )?;
                    1
                }
                Some(ada) => {
                    if ada.dihapus {
                        return Err(Galat::salah(format!("Aset {} sudah dihapus di server", ada.kode)));
                    }
                    if ada.jenis != jenis.kode {
                        return Err(Galat::salah("Jenis aset tidak boleh diubah"));
                    }
                    let dasar = a.rev_dasar.unwrap_or(0);
                    if dasar < ada.rev && ada.diubah_oleh != p.id {
                        // Pihak lain sudah mengubah aset ini. Perubahan terbaru
                        // tetap dipakai, versi lama dicatat untuk admin.
                        c.execute(
                            "INSERT INTO konflik (aset_id, data_lama, data_baru, perangkat_id, dicatat_pada) VALUES (?1, ?2, ?3, ?4, ?5)",
                            (&a.id, serde_json::to_string(&ada)?, serde_json::to_string(a)?, &p.id, sekarang),
                        )?;
                    }
                    let rev = ada.rev + 1;
                    c.execute(
                        "UPDATE aset SET kode = ?1, lat = ?2, lon = ?3, atribut = ?4, diubah_oleh = ?5, diubah_pada = ?6, rev = ?7 WHERE id = ?8",
                        rusqlite::params![kode, lat, lon, atribut_teks, p.id, diubah_pada, rev, a.id],
                    )?;
                    rev
                }
            };
            catat_perubahan(c, "aset", &a.id)?;
            Ok(Some(rev))
        }
        lain => Err(Galat::salah(format!("op {lain} tidak dikenal"))),
    }
}

#[derive(Deserialize)]
struct ParamPerubahan {
    #[serde(default)]
    sejak: i64,
    #[serde(default)]
    batas: Option<i64>,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct PaketPerubahan {
    pub aset: Vec<Aset>,
    pub foto: Vec<Foto>,
    pub jenis: Vec<JenisData>,
    /// Nomor urut terakhir dalam paket ini. Kirim sebagai `sejak` berikutnya.
    pub sampai: i64,
    /// Masih ada perubahan lain setelah `sampai`.
    pub lagi: bool,
}

async fn perubahan(
    _p: Perangkat,
    State(k): State<Keadaan>,
    Query(q): Query<ParamPerubahan>,
) -> Result<Json<PaketPerubahan>, Galat> {
    let batas = q.batas.unwrap_or(500).clamp(1, 2000);
    k.db.jalankan(move |c| Ok(Json(ambil_perubahan(c, q.sejak, batas)?))).await
}

pub fn ambil_perubahan(c: &Connection, sejak: i64, batas: i64) -> Result<PaketPerubahan, Galat> {
    let mut st = c.prepare(
        "SELECT seq, tabel, baris_id FROM perubahan WHERE seq > ?1 ORDER BY seq LIMIT ?2",
    )?;
    let baris: Vec<(i64, String, String)> = st
        .query_map((sejak, batas + 1), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let lagi = baris.len() as i64 > batas;
    let mut paket = PaketPerubahan { sampai: sejak, lagi, ..Default::default() };
    for (seq, tabel, id) in baris.into_iter().take(batas as usize) {
        paket.sampai = seq;
        match tabel.as_str() {
            "aset" => paket.aset.extend(Aset::ambil(c, &id)?),
            "foto" => paket.foto.extend(Foto::ambil_selesai(c, &id)?),
            "jenis" => paket.jenis.extend(JenisData::ambil(c, &id)?),
            _ => {}
        }
    }
    Ok(paket)
}

#[derive(Deserialize)]
struct ParamFoto {
    aset: String,
    sha256: String,
    ukuran: i64,
    mulai: i64,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct StatusFoto {
    pub diterima: i64,
    pub selesai: bool,
}

/// Batas ukuran satu foto. Foto dari HP sebaiknya sudah diperkecil (~300 KB).
const FOTO_MAKS: i64 = 20 * 1024 * 1024;

async fn unggah_foto(
    _p: Perangkat,
    State(k): State<Keadaan>,
    Path(id): Path<String>,
    Query(q): Query<ParamFoto>,
    isi: Bytes,
) -> Result<Json<StatusFoto>, Galat> {
    if uuid::Uuid::parse_str(&id).is_err() {
        return Err(Galat::salah("id foto harus UUID"));
    }
    let sha = q.sha256.to_ascii_lowercase();
    if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Galat::salah("sha256 tidak valid"));
    }
    if q.ukuran <= 0 || q.ukuran > FOTO_MAKS {
        return Err(Galat::salah("Ukuran foto tidak valid"));
    }
    let dir = k.dir.clone();
    k.db.jalankan(move |c| terima_potongan(c, &dir, &id, &q.aset, &sha, q.ukuran, q.mulai, &isi))
        .await
        .map(Json)
}

#[allow(clippy::too_many_arguments)]
fn terima_potongan(
    c: &Connection,
    dir: &std::path::Path,
    id: &str,
    aset_id: &str,
    sha: &str,
    ukuran: i64,
    mulai: i64,
    isi: &[u8],
) -> Result<StatusFoto, Galat> {
    let baris: Option<(String, String, i64, i64, i64)> = c
        .query_row(
            "SELECT aset_id, sha256, ukuran, diterima, selesai FROM foto WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let diterima = match baris {
        Some((a, s, u, d, selesai)) => {
            if a != aset_id || s != sha || u != ukuran {
                return Err(Galat::salah("Data foto berbeda dengan unggahan sebelumnya"));
            }
            if selesai != 0 {
                return Ok(StatusFoto { diterima: ukuran, selesai: true });
            }
            d
        }
        None => {
            if Aset::ambil(c, aset_id)?.is_none() {
                return Err(Galat::Bentrok {
                    pesan: "Aset belum ada di server; kirim data aset dulu".into(),
                    data: json!({ "diterima": 0 }),
                });
            }
            c.execute(
                "INSERT INTO foto (id, aset_id, sha256, ukuran, dibuat_pada) VALUES (?1, ?2, ?3, ?4, ?5)",
                (id, aset_id, sha, ukuran, sekarang_ms()),
            )?;
            0
        }
    };
    if mulai != diterima {
        return Err(Galat::Bentrok {
            pesan: format!("Lanjutkan dari byte {diterima}"),
            data: json!({ "diterima": diterima }),
        });
    }
    let baru = diterima + isi.len() as i64;
    if baru > ukuran {
        return Err(Galat::salah("Potongan melebihi ukuran foto"));
    }
    let sementara = dir.join("foto").join("sementara").join(format!("{id}.part"));
    let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(&sementara)?;
    // Buang sisa tulisan yang tidak tercatat (misalnya listrik padam).
    f.set_len(diterima as u64)?;
    f.seek(std::io::SeekFrom::Start(diterima as u64))?;
    f.write_all(isi)?;
    f.sync_data()?;
    drop(f);

    if baru < ukuran {
        c.execute("UPDATE foto SET diterima = ?1 WHERE id = ?2", (baru, id))?;
        return Ok(StatusFoto { diterima: baru, selesai: false });
    }
    let data = std::fs::read(&sementara)?;
    let hash = hex::encode(Sha256::digest(&data));
    if hash != sha {
        std::fs::remove_file(&sementara)?;
        c.execute("UPDATE foto SET diterima = 0 WHERE id = ?1", [id])?;
        return Err(Galat::Bentrok {
            pesan: "Hash foto tidak cocok; unggah ulang dari awal".into(),
            data: json!({ "diterima": 0 }),
        });
    }
    let tujuan = Foto::jalur(dir, sha);
    std::fs::create_dir_all(tujuan.parent().expect("jalur foto punya folder"))?;
    std::fs::rename(&sementara, &tujuan)?;
    c.execute("UPDATE foto SET diterima = ?1, selesai = 1 WHERE id = ?2", (ukuran, id))?;
    catat_perubahan(c, "foto", id)?;
    Ok(StatusFoto { diterima: ukuran, selesai: true })
}

async fn status_foto(
    _p: Perangkat,
    State(k): State<Keadaan>,
    Path(id): Path<String>,
) -> Result<Json<StatusFoto>, Galat> {
    k.db.jalankan(move |c| {
        let s = c
            .query_row(
                "SELECT diterima, selesai FROM foto WHERE id = ?1",
                [&id],
                |r| Ok(StatusFoto { diterima: r.get(0)?, selesai: r.get::<_, i64>(1)? != 0 }),
            )
            .optional()?;
        Ok(Json(s.unwrap_or(StatusFoto { diterima: 0, selesai: false })))
    })
    .await
}

async fn unduh_foto(
    _p: Perangkat,
    State(k): State<Keadaan>,
    Path(id): Path<String>,
) -> Result<Response, Galat> {
    kirim_berkas_foto(&k, id).await
}

pub async fn kirim_berkas_foto(k: &Keadaan, id: String) -> Result<Response, Galat> {
    let foto = k.db.jalankan(move |c| Foto::ambil_selesai(c, &id)).await?.ok_or(Galat::TidakAda)?;
    let data = tokio::fs::read(Foto::jalur(&k.dir, &foto.sha256)).await?;
    let mut h = HeaderMap::new();
    h.insert(header::CONTENT_TYPE, "image/jpeg".parse().unwrap());
    h.insert(header::CACHE_CONTROL, "private, max-age=31536000, immutable".parse().unwrap());
    Ok((h, Body::from(data)).into_response())
}

/// Dipakai web PC untuk membuat aset baru dengan kode perangkat 00.
pub fn kode_aset_web(c: &Connection, jenis: &str) -> Result<String, Galat> {
    let terakhir: Option<String> = c
        .query_row(
            "SELECT kode FROM aset WHERE kode LIKE ?1 ORDER BY kode DESC LIMIT 1",
            [format!("{jenis}-00-%")],
            |r| r.get(0),
        )
        .optional()?;
    let urut = terakhir.as_deref().and_then(urai_kode_aset).map(|(_, _, u)| u).unwrap_or(0) + 1;
    Ok(kode_aset(jenis, "00", urut))
}
