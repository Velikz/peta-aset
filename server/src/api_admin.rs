//! API untuk web PC (admin). Masuk dengan sandi, sesi disimpan di cookie.

use std::time::Duration;

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use axum::{
    Json, Router,
    extract::{FromRequestParts, Path, Query, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use qrcode::{QrCode, render::svg};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Keadaan, VERSI,
    api_hp::{kirim_berkas_foto, kode_aset_web},
    ekspor,
    galat::Galat,
    model::{Aset, Foto, JenisData, periksa_atribut},
    util::{catat_perubahan, kode_pasang_acak, sekarang_ms, sha256_hex, token_acak},
};

const UMUR_SESI_MS: i64 = 30 * 24 * 3600 * 1000;
const UMUR_KODE_PASANG_MS: i64 = 15 * 60 * 1000;

pub fn rute() -> Router<Keadaan> {
    Router::new()
        .route("/admin/api/saya", get(saya))
        .route("/admin/api/masuk", post(masuk))
        .route("/admin/api/keluar", post(keluar))
        .route("/admin/api/jenis-data", get(daftar_jenis))
        .route("/admin/api/jenis-data/{kode}", put(simpan_jenis))
        .route("/admin/api/aset", get(daftar_aset).post(buat_aset))
        .route("/admin/api/aset/{id}", put(ubah_aset).delete(hapus_aset))
        .route("/admin/api/foto/{id}", get(foto))
        .route("/admin/api/perangkat", get(daftar_perangkat))
        .route("/admin/api/perangkat/{id}/cabut", post(cabut_perangkat))
        .route("/admin/api/pasang", post(buat_kode_pasang))
        .route("/admin/api/konflik", get(daftar_konflik))
        .route("/admin/api/ekspor", get(ekspor_data))
}

/// Admin yang sudah masuk (cookie `sesi`).
pub struct Admin;

fn ambil_cookie(h: &HeaderMap, nama: &str) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == nama)
        .map(|(_, v)| v.to_string())
}

impl FromRequestParts<Keadaan> for Admin {
    type Rejection = Galat;

    async fn from_request_parts(parts: &mut Parts, k: &Keadaan) -> Result<Self, Galat> {
        let token = ambil_cookie(&parts.headers, "sesi").ok_or(Galat::TidakMasuk)?;
        let h = sha256_hex(token.as_bytes());
        k.db.jalankan(move |c| {
            let ada: Option<i64> = c
                .query_row(
                    "SELECT 1 FROM sesi WHERE token_hash = ?1 AND kedaluwarsa > ?2",
                    (h, sekarang_ms()),
                    |r| r.get(0),
                )
                .optional()?;
            ada.map(|_| Admin).ok_or(Galat::TidakMasuk)
        })
        .await
    }
}

pub fn hash_sandi(sandi: &str) -> anyhow::Result<String> {
    let garam = SaltString::encode_b64(&crate::util::acak_byte::<16>())
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Argon2::default()
        .hash_password(sandi.as_bytes(), &garam)
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .to_string())
}

pub fn atur_sandi(c: &Connection, sandi: &str) -> anyhow::Result<()> {
    if sandi.chars().count() < 8 {
        anyhow::bail!("Sandi minimal 8 karakter");
    }
    c.execute(
        "INSERT INTO pengaturan (kunci, nilai) VALUES ('sandi_admin', ?1)
         ON CONFLICT(kunci) DO UPDATE SET nilai = excluded.nilai",
        [hash_sandi(sandi)?],
    )?;
    // Sandi baru membatalkan semua sesi lama.
    c.execute("DELETE FROM sesi", [])?;
    Ok(())
}

pub async fn kesehatan(State(k): State<Keadaan>) -> Result<Json<Value>, Galat> {
    k.db.jalankan(|c| {
        let aset: i64 = c.query_row("SELECT count(*) FROM aset WHERE dihapus = 0", [], |r| r.get(0))?;
        let foto: (i64, i64) = c.query_row(
            "SELECT count(*), coalesce(sum(ukuran), 0) FROM foto WHERE selesai = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let perangkat: i64 = c.query_row("SELECT count(*) FROM perangkat WHERE dicabut = 0", [], |r| r.get(0))?;
        let versi_db: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let sandi: bool = c
            .query_row("SELECT 1 FROM pengaturan WHERE kunci = 'sandi_admin'", [], |_| Ok(()))
            .optional()?
            .is_some();
        Ok(Json(json!({
            "status": "baik",
            "versi": VERSI,
            "versi_db": versi_db,
            "aset": aset,
            "foto": foto.0,
            "foto_mb": (foto.1 as f64 / 1048576.0 * 10.0).round() / 10.0,
            "perangkat": perangkat,
            "sandi_admin_diatur": sandi,
            "waktu": sekarang_ms(),
        })))
    })
    .await
}

async fn saya(admin: Result<Admin, Galat>) -> Json<Value> {
    Json(json!({ "masuk": admin.is_ok() }))
}

#[derive(Deserialize)]
struct Masuk {
    sandi: String,
}

async fn masuk(State(k): State<Keadaan>, Json(m): Json<Masuk>) -> Result<Response, Galat> {
    let hash: Option<String> = k
        .db
        .jalankan(|c| {
            Ok(c.query_row("SELECT nilai FROM pengaturan WHERE kunci = 'sandi_admin'", [], |r| r.get(0))
                .optional()?)
        })
        .await?;
    let Some(hash) = hash else {
        return Err(Galat::salah(
            "Sandi admin belum diatur. Jalankan: peta-aset-server atur-sandi",
        ));
    };
    let cocok = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash)
            .map(|h| Argon2::default().verify_password(m.sandi.as_bytes(), &h).is_ok())
            .unwrap_or(false)
    })
    .await?;
    if !cocok {
        tokio::time::sleep(Duration::from_millis(800)).await;
        return Err(Galat::salah("Sandi salah"));
    }
    let token = token_acak();
    let h = sha256_hex(token.as_bytes());
    k.db.jalankan(move |c| {
        c.execute("DELETE FROM sesi WHERE kedaluwarsa < ?1", [sekarang_ms()])?;
        c.execute(
            "INSERT INTO sesi (token_hash, kedaluwarsa) VALUES (?1, ?2)",
            (h, sekarang_ms() + UMUR_SESI_MS),
        )?;
        Ok(())
    })
    .await?;
    let cookie = format!(
        "sesi={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
        UMUR_SESI_MS / 1000
    );
    Ok(([(header::SET_COOKIE, cookie)], Json(json!({ "masuk": true }))).into_response())
}

async fn keluar(State(k): State<Keadaan>, headers: HeaderMap) -> Result<Response, Galat> {
    if let Some(t) = ambil_cookie(&headers, "sesi") {
        let h = sha256_hex(t.as_bytes());
        k.db.jalankan(move |c| Ok(c.execute("DELETE FROM sesi WHERE token_hash = ?1", [h])?)).await?;
    }
    Ok((
        [(header::SET_COOKIE, "sesi=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0")],
        Json(json!({ "masuk": false })),
    )
        .into_response())
}

async fn daftar_jenis(_a: Admin, State(k): State<Keadaan>) -> Result<Json<Vec<JenisData>>, Galat> {
    k.db.jalankan(|c| Ok(Json(JenisData::semua(c, false)?))).await
}

async fn simpan_jenis(
    _a: Admin,
    State(k): State<Keadaan>,
    Path(kode): Path<String>,
    Json(mut j): Json<JenisData>,
) -> Result<Json<JenisData>, Galat> {
    j.kode = kode.to_uppercase();
    j.diubah_pada = sekarang_ms();
    j.periksa()?;
    k.db.jalankan(move |c| {
        c.execute(
            "INSERT INTO jenis_data (kode, nama, warna, zoom_min, bidang, urutan, aktif, diubah_pada)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(kode) DO UPDATE SET nama = excluded.nama, warna = excluded.warna,
               zoom_min = excluded.zoom_min, bidang = excluded.bidang, urutan = excluded.urutan,
               aktif = excluded.aktif, diubah_pada = excluded.diubah_pada",
            rusqlite::params![
                j.kode,
                j.nama.trim(),
                j.warna,
                j.zoom_min,
                serde_json::to_string(&j.bidang)?,
                j.urutan,
                j.aktif as i64,
                j.diubah_pada
            ],
        )?;
        catat_perubahan(c, "jenis", &j.kode)?;
        Ok(Json(j))
    })
    .await
}

#[derive(Deserialize)]
struct ParamAset {
    jenis: Option<String>,
}

async fn daftar_aset(
    _a: Admin,
    State(k): State<Keadaan>,
    Query(q): Query<ParamAset>,
) -> Result<Json<Vec<Value>>, Galat> {
    k.db.jalankan(move |c| {
        let foto = Foto::per_aset(c)?;
        let v = Aset::daftar(c, q.jenis.as_deref())?
            .into_iter()
            .map(|a| {
                let f = foto.get(&a.id).cloned().unwrap_or_default();
                let mut v = serde_json::to_value(a).unwrap_or_default();
                v["foto"] = json!(f);
                v
            })
            .collect();
        Ok(Json(v))
    })
    .await
}

#[derive(Deserialize)]
struct AsetWeb {
    #[serde(default)]
    jenis: Option<String>,
    lat: f64,
    lon: f64,
    #[serde(default)]
    atribut: Value,
}

fn periksa_koordinat(lat: f64, lon: f64) -> Result<(), Galat> {
    if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
        Ok(())
    } else {
        Err(Galat::salah("Koordinat tidak valid"))
    }
}

async fn buat_aset(
    _a: Admin,
    State(k): State<Keadaan>,
    Json(b): Json<AsetWeb>,
) -> Result<(StatusCode, Json<Aset>), Galat> {
    periksa_koordinat(b.lat, b.lon)?;
    k.db.jalankan(move |c| {
        let jenis_kode = b.jenis.ok_or_else(|| Galat::salah("Jenis data wajib dipilih"))?;
        let jenis = JenisData::ambil(c, &jenis_kode)?.ok_or_else(|| Galat::salah("Jenis data tidak dikenal"))?;
        let atribut = if b.atribut.is_null() { json!({}) } else { b.atribut };
        periksa_atribut(&jenis, &atribut, true)?;
        let tx = c.transaction()?;
        let kode = kode_aset_web(&tx, &jenis.kode)?;
        let id = crate::util::uuid_baru();
        let t = sekarang_ms();
        tx.execute(
            "INSERT INTO aset (id, jenis, kode, lat, lon, atribut, dibuat_oleh, dibuat_pada, diubah_oleh, diubah_pada)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'web', ?7, 'web', ?7)",
            rusqlite::params![id, jenis.kode, kode, b.lat, b.lon, serde_json::to_string(&atribut)?, t],
        )?;
        catat_perubahan(&tx, "aset", &id)?;
        let a = Aset::ambil(&tx, &id)?.ok_or(Galat::TidakAda)?;
        tx.commit()?;
        Ok((StatusCode::CREATED, Json(a)))
    })
    .await
}

async fn ubah_aset(
    _a: Admin,
    State(k): State<Keadaan>,
    Path(id): Path<String>,
    Json(b): Json<AsetWeb>,
) -> Result<Json<Aset>, Galat> {
    periksa_koordinat(b.lat, b.lon)?;
    k.db.jalankan(move |c| {
        let tx = c.transaction()?;
        let ada = Aset::ambil(&tx, &id)?.filter(|a| !a.dihapus).ok_or(Galat::TidakAda)?;
        let jenis = JenisData::ambil(&tx, &ada.jenis)?.ok_or(Galat::TidakAda)?;
        periksa_atribut(&jenis, &b.atribut, true)?;
        tx.execute(
            "UPDATE aset SET lat = ?1, lon = ?2, atribut = ?3, diubah_oleh = 'web', diubah_pada = ?4, rev = rev + 1 WHERE id = ?5",
            rusqlite::params![b.lat, b.lon, serde_json::to_string(&b.atribut)?, sekarang_ms(), id],
        )?;
        catat_perubahan(&tx, "aset", &id)?;
        let a = Aset::ambil(&tx, &id)?.ok_or(Galat::TidakAda)?;
        tx.commit()?;
        Ok(Json(a))
    })
    .await
}

async fn hapus_aset(_a: Admin, State(k): State<Keadaan>, Path(id): Path<String>) -> Result<StatusCode, Galat> {
    k.db.jalankan(move |c| {
        let n = c.execute(
            "UPDATE aset SET dihapus = 1, rev = rev + 1, diubah_oleh = 'web', diubah_pada = ?1 WHERE id = ?2 AND dihapus = 0",
            (sekarang_ms(), &id),
        )?;
        if n == 0 {
            return Err(Galat::TidakAda);
        }
        catat_perubahan(c, "aset", &id)?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}

async fn foto(_a: Admin, State(k): State<Keadaan>, Path(id): Path<String>) -> Result<Response, Galat> {
    kirim_berkas_foto(&k, id).await
}

async fn daftar_perangkat(_a: Admin, State(k): State<Keadaan>) -> Result<Json<Vec<Value>>, Galat> {
    k.db.jalankan(|c| {
        let mut st = c.prepare(
            "SELECT id, nama, kode, dibuat_pada, terakhir_sinkron, dicabut FROM perangkat ORDER BY kode",
        )?;
        let v = st
            .query_map([], |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "nama": r.get::<_, String>(1)?,
                    "kode": r.get::<_, String>(2)?,
                    "dibuat_pada": r.get::<_, i64>(3)?,
                    "terakhir_sinkron": r.get::<_, Option<i64>>(4)?,
                    "dicabut": r.get::<_, i64>(5)? != 0,
                }))
            })?
            .collect::<Result<_, _>>()?;
        Ok(Json(v))
    })
    .await
}

async fn cabut_perangkat(_a: Admin, State(k): State<Keadaan>, Path(id): Path<String>) -> Result<StatusCode, Galat> {
    k.db.jalankan(move |c| {
        let n = c.execute("UPDATE perangkat SET dicabut = 1 WHERE id = ?1", [&id])?;
        if n == 0 { Err(Galat::TidakAda) } else { Ok(StatusCode::NO_CONTENT) }
    })
    .await
}

async fn buat_kode_pasang(_a: Admin, State(k): State<Keadaan>, headers: HeaderMap) -> Result<Json<Value>, Galat> {
    let url = match &k.url_publik {
        Some(u) => u.trim_end_matches('/').to_string(),
        None => {
            let host = headers
                .get(header::HOST)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Galat::salah("Header Host tidak ada"))?;
            format!("http://{host}")
        }
    };
    let kode = kode_pasang_acak();
    let kedaluwarsa = sekarang_ms() + UMUR_KODE_PASANG_MS;
    let kode2 = kode.clone();
    k.db.jalankan(move |c| {
        c.execute("DELETE FROM kode_pasang WHERE kedaluwarsa < ?1", [sekarang_ms()])?;
        c.execute(
            "INSERT INTO kode_pasang (kode, kedaluwarsa) VALUES (?1, ?2)",
            (kode2, kedaluwarsa),
        )?;
        Ok(())
    })
    .await?;
    let isi_qr = json!({ "v": 1, "url": url, "kode": kode }).to_string();
    let qr = QrCode::new(isi_qr.as_bytes())
        .map_err(|e| Galat::Internal(e.to_string()))?
        .render::<svg::Color>()
        .min_dimensions(260, 260)
        .build();
    Ok(Json(json!({ "kode": kode, "url": url, "kedaluwarsa": kedaluwarsa, "qr_svg": qr, "isi_qr": isi_qr })))
}

async fn daftar_konflik(_a: Admin, State(k): State<Keadaan>) -> Result<Json<Vec<Value>>, Galat> {
    k.db.jalankan(|c| {
        let mut st = c.prepare(
            "SELECT k.id, k.aset_id, a.kode, k.data_lama, k.data_baru, p.nama, k.dicatat_pada
             FROM konflik k LEFT JOIN aset a ON a.id = k.aset_id LEFT JOIN perangkat p ON p.id = k.perangkat_id
             WHERE k.ditinjau = 0 ORDER BY k.id DESC LIMIT 200",
        )?;
        let v = st
            .query_map([], |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "aset_id": r.get::<_, String>(1)?,
                    "kode": r.get::<_, Option<String>>(2)?,
                    "data_lama": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or_default(),
                    "data_baru": serde_json::from_str::<Value>(&r.get::<_, String>(4)?).unwrap_or_default(),
                    "perangkat": r.get::<_, Option<String>>(5)?,
                    "dicatat_pada": r.get::<_, i64>(6)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        Ok(Json(v))
    })
    .await
}

#[derive(Deserialize)]
struct ParamEkspor {
    jenis: Option<String>,
    format: String,
}

async fn ekspor_data(_a: Admin, State(k): State<Keadaan>, Query(q): Query<ParamEkspor>) -> Result<Response, Galat> {
    let (aset, jenis, foto) = k
        .db
        .jalankan(move |c| {
            let jenis = JenisData::semua(c, false)?;
            Ok((Aset::daftar(c, q.jenis.as_deref())?, jenis, Foto::per_aset(c)?))
        })
        .await?;
    let berkas = ekspor::buat(&q.format, &aset, &jenis, &foto)?;
    let tanggal = sekarang_ms() / 1000;
    let nama = format!("peta-aset-{}.{}", tanggal, berkas.ekstensi);
    Ok((
        [
            (header::CONTENT_TYPE, berkas.mime.to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{nama}\"")),
        ],
        berkas.isi,
    )
        .into_response())
}
