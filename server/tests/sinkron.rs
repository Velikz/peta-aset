//! Uji otomatis alur sinkron HP <-> server, foto bersambung, dan web admin.
//! Jalankan: cargo test

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use peta_aset_server::{Keadaan, aplikasi, api_admin};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

struct Uji {
    app: Router,
    _dir: tempfile::TempDir,
    keadaan: Keadaan,
}

async fn siapkan() -> Uji {
    let dir = tempfile::tempdir().unwrap();
    let keadaan = Keadaan::buka(dir.path().to_path_buf(), Some("http://stb.lokal:8080".into())).unwrap();
    keadaan
        .db
        .jalankan(|c| Ok(api_admin::atur_sandi(c, "rahasia123").unwrap()))
        .await
        .unwrap();
    Uji { app: aplikasi(keadaan.clone()), _dir: dir, keadaan }
}

async fn minta(
    app: &Router,
    metode: &str,
    jalur: &str,
    auth: Option<&str>,
    isi: Option<Body>,
    json_body: bool,
) -> (StatusCode, Vec<u8>, axum::http::HeaderMap) {
    let mut r = Request::builder().method(metode).uri(jalur).header(header::HOST, "stb.lokal:8080");
    if let Some(a) = auth {
        if let Some(t) = a.strip_prefix("cookie:") {
            r = r.header(header::COOKIE, format!("sesi={t}"));
        } else {
            r = r.header(header::AUTHORIZATION, format!("Bearer {a}"));
        }
    }
    if json_body {
        r = r.header(header::CONTENT_TYPE, "application/json");
    }
    let res = app.clone().oneshot(r.body(isi.unwrap_or_else(Body::empty)).unwrap()).await.unwrap();
    let status = res.status();
    let h = res.headers().clone();
    let b = to_bytes(res.into_body(), usize::MAX).await.unwrap().to_vec();
    (status, b, h)
}

async fn json(app: &Router, metode: &str, jalur: &str, auth: Option<&str>, isi: Option<Value>) -> (StatusCode, Value) {
    let (s, b, _) = minta(app, metode, jalur, auth, isi.map(|v| Body::from(v.to_string())), true).await;
    (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

async fn masuk_admin(app: &Router) -> String {
    let (s, _, h) = minta(
        app,
        "POST",
        "/admin/api/masuk",
        None,
        Some(Body::from(json!({ "sandi": "rahasia123" }).to_string())),
        true,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let c = h.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    let t = c.split(';').next().unwrap().strip_prefix("sesi=").unwrap();
    format!("cookie:{t}")
}

/// Membuat kode pasang di web, lalu memasangkan satu HP. Mengembalikan token.
async fn pasang_hp(app: &Router, admin: &str, nama: &str) -> (String, String) {
    let (s, v) = json(app, "POST", "/admin/api/pasang", Some(admin), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(v["qr_svg"].as_str().unwrap().contains("<svg"));
    let isi_qr: Value = serde_json::from_str(v["isi_qr"].as_str().unwrap()).unwrap();
    assert_eq!(isi_qr["url"], "http://stb.lokal:8080");
    let kode = v["kode"].as_str().unwrap().to_string();
    let (s, h) = json(
        app,
        "POST",
        "/api/v1/pasang",
        None,
        Some(json!({ "kode_pasang": kode.to_lowercase(), "nama_perangkat": nama })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{h}");
    // Kode pasang hanya sekali pakai.
    let (s, _) = json(app, "POST", "/api/v1/pasang", None, Some(json!({ "kode_pasang": kode, "nama_perangkat": "lain" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    (h["token"].as_str().unwrap().to_string(), h["kode_perangkat"].as_str().unwrap().to_string())
}

fn mutasi_simpan(id_mutasi: &str, id_aset: &str, kode: &str, rev_dasar: i64, kondisi: &str) -> Value {
    json!({
        "id": id_mutasi,
        "op": "simpan",
        "aset": {
            "id": id_aset, "jenis": "TNG", "kode": kode,
            "lat": -6.2001, "lon": 106.8167,
            "atribut": { "nomor_tiang": "T-12", "kondisi": kondisi, "tinggi_m": 9 },
            "diubah_pada": 1_765_000_000_000i64, "rev_dasar": rev_dasar
        }
    })
}

fn uuid() -> String {
    uuid::Uuid::now_v7().to_string()
}

#[tokio::test]
async fn tanpa_token_ditolak() {
    let u = siapkan().await;
    let (s, _) = json(&u.app, "GET", "/api/v1/perubahan?sejak=0", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = json(&u.app, "GET", "/api/v1/perubahan?sejak=0", Some("token-palsu"), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = json(&u.app, "GET", "/admin/api/aset", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, v) = json(&u.app, "GET", "/admin/api/saya", None, None).await;
    assert_eq!((s, v["masuk"].clone()), (StatusCode::OK, json!(false)));
}

#[tokio::test]
async fn sandi_salah_ditolak() {
    let u = siapkan().await;
    let (s, _) = json(&u.app, "POST", "/admin/api/masuk", None, Some(json!({ "sandi": "salah" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn pasang_kirim_dan_ambil_perubahan() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (token, kode_hp) = pasang_hp(&u.app, &admin, "HP Andi").await;
    assert_eq!(kode_hp, "01");

    // Paket awal berisi jenis data (TNG dan PHN) dari migrasi.
    let (s, awal) = json(&u.app, "GET", "/api/v1/perubahan?sejak=0", Some(&token), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(awal["jenis"].as_array().unwrap().len(), 2);
    let kursor = awal["sampai"].as_i64().unwrap();

    let id_aset = uuid();
    let id_m = uuid();
    let kode = format!("TNG-{kode_hp}-000001");
    let kiriman = json!({ "mutasi": [mutasi_simpan(&id_m, &id_aset, &kode, 0, "Baik")] });
    let (s, v) = json(&u.app, "POST", "/api/v1/kirim", Some(&token), Some(kiriman.clone())).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["hasil"][0]["status"], "diterima");
    assert_eq!(v["hasil"][0]["rev"], 1);

    // Kiriman ulang (misalnya sinyal putus sebelum jawaban sampai) tidak dobel.
    let (_, v) = json(&u.app, "POST", "/api/v1/kirim", Some(&token), Some(kiriman)).await;
    assert_eq!(v["hasil"][0]["status"], "duplikat");

    let (_, p) = json(&u.app, "GET", &format!("/api/v1/perubahan?sejak={kursor}"), Some(&token), None).await;
    let aset = p["aset"].as_array().unwrap();
    assert_eq!(aset.len(), 1);
    assert_eq!(aset[0]["kode"], kode);
    assert_eq!(aset[0]["atribut"]["kondisi"], "Baik");
    let kursor2 = p["sampai"].as_i64().unwrap();
    assert!(kursor2 > kursor);

    // Tidak ada yang baru setelah kursor terakhir.
    let (_, p) = json(&u.app, "GET", &format!("/api/v1/perubahan?sejak={kursor2}"), Some(&token), None).await;
    assert!(p["aset"].as_array().unwrap().is_empty());
    assert_eq!(p["sampai"], kursor2);

    // Ubah lalu hapus: HP lain melihat versi terakhir dan tanda hapus.
    let (_, v) = json(&u.app, "POST", "/api/v1/kirim", Some(&token),
        Some(json!({ "mutasi": [mutasi_simpan(&uuid(), &id_aset, &kode, 1, "Miring")] }))).await;
    assert_eq!(v["hasil"][0]["rev"], 2);
    let (_, v) = json(&u.app, "POST", "/api/v1/kirim", Some(&token),
        Some(json!({ "mutasi": [{ "id": uuid(), "op": "hapus", "aset": { "id": id_aset } }] }))).await;
    assert_eq!(v["hasil"][0]["rev"], 3);
    let (_, p) = json(&u.app, "GET", &format!("/api/v1/perubahan?sejak={kursor2}"), Some(&token), None).await;
    assert_eq!(p["aset"].as_array().unwrap().len(), 1, "satu baris per aset, versi terakhir saja");
    assert_eq!(p["aset"][0]["dihapus"], true);
    assert_eq!(p["aset"][0]["rev"], 3);

    // Penghitung untuk pasang ulang.
    let (_, h) = json(&u.app, "GET", "/api/v1/penghitung", Some(&token), None).await;
    assert_eq!(h["TNG"], 1);
}

#[tokio::test]
async fn perubahan_dibagi_halaman() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (token, kode_hp) = pasang_hp(&u.app, &admin, "HP").await;
    let mutasi: Vec<Value> = (1..=25)
        .map(|i| mutasi_simpan(&uuid(), &uuid(), &format!("TNG-{kode_hp}-{i:06}"), 0, "Baik"))
        .collect();
    let (_, v) = json(&u.app, "POST", "/api/v1/kirim", Some(&token), Some(json!({ "mutasi": mutasi }))).await;
    assert!(v["hasil"].as_array().unwrap().iter().all(|h| h["status"] == "diterima"));
    let mut sejak = 0;
    let mut total = 0;
    let mut putaran = 0;
    loop {
        let (_, p) = json(&u.app, "GET", &format!("/api/v1/perubahan?sejak={sejak}&batas=10"), Some(&token), None).await;
        total += p["aset"].as_array().unwrap().len();
        sejak = p["sampai"].as_i64().unwrap();
        putaran += 1;
        if !p["lagi"].as_bool().unwrap() {
            break;
        }
    }
    assert_eq!(total, 25);
    assert_eq!(putaran, 3);
}

#[tokio::test]
async fn kode_bentrok_dan_data_salah_ditolak() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (token, kode_hp) = pasang_hp(&u.app, &admin, "HP").await;
    let kode = format!("TNG-{kode_hp}-000007");
    let (_, v) = json(&u.app, "POST", "/api/v1/kirim", Some(&token),
        Some(json!({ "mutasi": [
            mutasi_simpan(&uuid(), &uuid(), &kode, 0, "Baik"),
            mutasi_simpan(&uuid(), &uuid(), &kode, 0, "Baik"),
            mutasi_simpan(&uuid(), &uuid(), "PHN-01-000001", 0, "Baik"),
            mutasi_simpan(&uuid(), &uuid(), &format!("TNG-{kode_hp}-000008"), 0, "Hancur"),
        ] }))).await;
    let h = v["hasil"].as_array().unwrap();
    assert_eq!(h[0]["status"], "diterima");
    assert_eq!(h[1]["status"], "ditolak");
    assert!(h[1]["pesan"].as_str().unwrap().contains("sudah dipakai"));
    assert_eq!(h[2]["status"], "ditolak", "kode PHN untuk jenis TNG");
    assert_eq!(h[3]["status"], "ditolak", "pilihan kondisi tidak ada di templat");
}

#[tokio::test]
async fn dua_hp_mengubah_aset_sama_tercatat_konflik() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (t1, k1) = pasang_hp(&u.app, &admin, "HP 1").await;
    let (t2, k2) = pasang_hp(&u.app, &admin, "HP 2").await;
    assert_eq!((k1.as_str(), k2.as_str()), ("01", "02"));
    let id = uuid();
    let kode = format!("TNG-{k1}-000001");
    json(&u.app, "POST", "/api/v1/kirim", Some(&t1), Some(json!({ "mutasi": [mutasi_simpan(&uuid(), &id, &kode, 0, "Baik")] }))).await;
    // Keduanya melihat rev 1, lalu sama-sama mengubah saat offline.
    json(&u.app, "POST", "/api/v1/kirim", Some(&t1), Some(json!({ "mutasi": [mutasi_simpan(&uuid(), &id, &kode, 1, "Miring")] }))).await;
    let (_, v) = json(&u.app, "POST", "/api/v1/kirim", Some(&t2), Some(json!({ "mutasi": [mutasi_simpan(&uuid(), &id, &kode, 1, "Retak")] }))).await;
    assert_eq!(v["hasil"][0]["status"], "diterima");
    assert_eq!(v["hasil"][0]["rev"], 3);
    let (_, k) = json(&u.app, "GET", "/admin/api/konflik", Some(&admin), None).await;
    let k = k.as_array().unwrap();
    assert_eq!(k.len(), 1);
    assert_eq!(k[0]["data_lama"]["atribut"]["kondisi"], "Miring");
    assert_eq!(k[0]["data_baru"]["atribut"]["kondisi"], "Retak");
}

#[tokio::test]
async fn foto_bersambung_dan_hash_diperiksa() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (token, kode_hp) = pasang_hp(&u.app, &admin, "HP").await;
    let id_aset = uuid();
    json(&u.app, "POST", "/api/v1/kirim", Some(&token),
        Some(json!({ "mutasi": [mutasi_simpan(&uuid(), &id_aset, &format!("TNG-{kode_hp}-000001"), 0, "Baik")] }))).await;

    let foto: Vec<u8> = (0..1_300_000u32).map(|i| (i % 251) as u8).collect();
    let sha = hex::encode(Sha256::digest(&foto));
    let id_foto = uuid();
    let jalur = |mulai: usize| {
        format!("/api/v1/foto/{id_foto}?aset={id_aset}&sha256={sha}&ukuran={}&mulai={mulai}", foto.len())
    };
    let potong = 512 * 1024;

    // Foto untuk aset yang belum dikirim ditolak dengan 409.
    let (s, _, _) = minta(&u.app, "PUT",
        &format!("/api/v1/foto/{}?aset={}&sha256={sha}&ukuran=10&mulai=0", uuid(), uuid()),
        Some(&token), Some(Body::from(vec![0u8; 10])), false).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Potongan pertama.
    let (s, b, _) = minta(&u.app, "PUT", &jalur(0), Some(&token), Some(Body::from(foto[..potong].to_vec())), false).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    // Sinyal putus: HP mengirim potongan dari posisi yang salah -> server memberi posisi yang benar.
    let (s, b, _) = minta(&u.app, "PUT", &jalur(2 * potong), Some(&token), Some(Body::from(foto[2 * potong..].to_vec())), false).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let v: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!(v["diterima"], potong);
    let (_, st) = json(&u.app, "GET", &format!("/api/v1/foto/{id_foto}/status"), Some(&token), None).await;
    assert_eq!(st, json!({ "diterima": potong, "selesai": false }));

    // Lanjut dari posisi yang benar sampai selesai.
    let mut mulai = potong;
    let mut terakhir = Value::Null;
    while mulai < foto.len() {
        let akhir = (mulai + potong).min(foto.len());
        let (s, b, _) = minta(&u.app, "PUT", &jalur(mulai), Some(&token), Some(Body::from(foto[mulai..akhir].to_vec())), false).await;
        assert_eq!(s, StatusCode::OK);
        terakhir = serde_json::from_slice(&b).unwrap();
        mulai = akhir;
    }
    assert_eq!(terakhir["selesai"], true);

    // Unggah ulang setelah selesai aman (idempoten).
    let (s, b, _) = minta(&u.app, "PUT", &jalur(0), Some(&token), Some(Body::from(foto[..potong].to_vec())), false).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(serde_json::from_slice::<Value>(&b).unwrap()["selesai"], true);

    // Foto bisa diunduh lagi dan muncul di perubahan serta di web.
    let (s, b, _) = minta(&u.app, "GET", &format!("/api/v1/foto/{id_foto}"), Some(&token), None, false).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b, foto);
    let (_, p) = json(&u.app, "GET", "/api/v1/perubahan?sejak=0", Some(&token), None).await;
    assert_eq!(p["foto"][0]["id"], id_foto.as_str());
    let (_, daftar) = json(&u.app, "GET", "/admin/api/aset", Some(&admin), None).await;
    assert_eq!(daftar[0]["foto"][0], id_foto.as_str());

    // Hash salah: unggahan dibuang dan harus diulang dari awal.
    let id_rusak = uuid();
    let sha_salah = "0".repeat(64);
    let (s, b, _) = minta(&u.app, "PUT",
        &format!("/api/v1/foto/{id_rusak}?aset={id_aset}&sha256={sha_salah}&ukuran=100&mulai=0"),
        Some(&token), Some(Body::from(vec![7u8; 100])), false).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(serde_json::from_slice::<Value>(&b).unwrap()["diterima"], 0);
}

#[tokio::test]
async fn web_admin_buat_ubah_hapus_dan_ekspor() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (s, v) = json(&u.app, "POST", "/admin/api/aset", Some(&admin), Some(json!({
        "jenis": "PHN", "lat": -6.3, "lon": 106.9,
        "atribut": { "jenis_pohon": "Mangga", "perlu_rabas": true, "tinggi_m": 7.5 }
    }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["kode"], "PHN-00-000001");
    let id = v["id"].as_str().unwrap().to_string();

    // Bidang wajib kosong ditolak di web.
    let (s, _) = json(&u.app, "POST", "/admin/api/aset", Some(&admin), Some(json!({
        "jenis": "PHN", "lat": -6.3, "lon": 106.9, "atribut": { "tinggi_m": 3 }
    }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (s, v) = json(&u.app, "PUT", &format!("/admin/api/aset/{id}"), Some(&admin), Some(json!({
        "lat": -6.31, "lon": 106.91,
        "atribut": { "jenis_pohon": "Mangga, besar", "perlu_rabas": false }
    }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["rev"], 2);

    for (format, cari) in [
        ("csv", "Mangga, besar"),
        ("geojson", "FeatureCollection"),
        ("kml", "<Placemark><name>PHN-00-000001"),
        ("gpx", "<wpt lat=\"-6.3100000\""),
    ] {
        let (s, b, h) = minta(&u.app, "GET", &format!("/admin/api/ekspor?format={format}"), Some(&admin), None, false).await;
        assert_eq!(s, StatusCode::OK, "{format}");
        assert!(h.get(header::CONTENT_DISPOSITION).unwrap().to_str().unwrap().contains(format));
        assert!(String::from_utf8_lossy(&b).contains(cari), "{format}");
    }
    let (s, b, _) = minta(&u.app, "GET", "/admin/api/ekspor?format=xlsx&jenis=PHN", Some(&admin), None, false).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(&b[..2], b"PK", "xlsx adalah berkas zip");

    let (s, _, _) = minta(&u.app, "DELETE", &format!("/admin/api/aset/{id}"), Some(&admin), None, false).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, daftar) = json(&u.app, "GET", "/admin/api/aset", Some(&admin), None).await;
    assert!(daftar.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn ubah_templat_sampai_ke_hp() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (token, _) = pasang_hp(&u.app, &admin, "HP").await;
    let (_, awal) = json(&u.app, "GET", "/api/v1/perubahan?sejak=0", Some(&token), None).await;
    let kursor = awal["sampai"].as_i64().unwrap();

    let gardu = json!({
        "kode": "GRD", "nama": "Aset gardu", "warna": "#9467bd", "zoom_min": 0, "urutan": 3,
        "aktif": true, "diubah_pada": 0,
        "bidang": [{ "kunci": "nama_gardu", "label": "Nama gardu", "tipe": "teks", "wajib": true }]
    });
    let (s, _) = json(&u.app, "PUT", "/admin/api/jenis-data/GRD", Some(&admin), Some(gardu.clone())).await;
    assert_eq!(s, StatusCode::OK);
    let (_, p) = json(&u.app, "GET", &format!("/api/v1/perubahan?sejak={kursor}"), Some(&token), None).await;
    assert_eq!(p["jenis"][0]["kode"], "GRD");

    // Templat yang salah ditolak.
    let mut salah = gardu.clone();
    salah["bidang"] = json!([{ "kunci": "Nama Gardu", "label": "x", "tipe": "teks" }]);
    let (s, _) = json(&u.app, "PUT", "/admin/api/jenis-data/GRD", Some(&admin), Some(salah)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn perangkat_dicabut_tidak_bisa_sinkron() {
    let u = siapkan().await;
    let admin = masuk_admin(&u.app).await;
    let (token, _) = pasang_hp(&u.app, &admin, "HP hilang").await;
    let (_, daftar) = json(&u.app, "GET", "/admin/api/perangkat", Some(&admin), None).await;
    let id = daftar[0]["id"].as_str().unwrap().to_string();
    let (s, _, _) = minta(&u.app, "POST", &format!("/admin/api/perangkat/{id}/cabut"), Some(&admin), None, false).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = json(&u.app, "GET", "/api/v1/perubahan?sejak=0", Some(&token), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn kesehatan_dan_gaya_peta() {
    let u = siapkan().await;
    let (s, v) = json(&u.app, "GET", "/kesehatan", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["status"], "baik");
    assert_eq!(v["versi_db"], 2);
    let (_, g) = json(&u.app, "GET", "/peta/gaya.json", None, None).await;
    assert_eq!(g["sources"]["osm"]["type"], "raster", "tanpa PMTiles memakai cadangan daring");
    std::fs::write(u.keadaan.dir.join("peta").join("dasar.pmtiles"), b"PMTiles").unwrap();
    let (_, g) = json(&u.app, "GET", "/peta/gaya.json", None, None).await;
    assert_eq!(g["sources"]["dasar"]["url"], "pmtiles://http://stb.lokal:8080/peta/berkas/dasar.pmtiles");
    // Berkas PMTiles dilayani dengan Range (dipakai MapLibre).
    let res = u.app.clone().oneshot(
        Request::builder().uri("/peta/berkas/dasar.pmtiles").header(header::RANGE, "bytes=0-1").body(Body::empty()).unwrap()
    ).await.unwrap();
    assert_eq!(res.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(to_bytes(res.into_body(), 10).await.unwrap().as_ref(), b"PM");
}
