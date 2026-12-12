//! Server peta aset. Berjalan di STB (Armbian) dan melayani:
//! - API sinkron untuk aplikasi Android (`/api/v1/...`),
//! - web PC untuk admin (`/` dan `/admin/api/...`),
//! - peta dasar PMTiles (`/peta/...`),
//! - halaman kesehatan (`/kesehatan`).

pub mod api_admin;
pub mod api_hp;
pub mod db;
pub mod ekspor;
pub mod galat;
pub mod model;
pub mod peta;
pub mod util;
pub mod web;

use std::path::PathBuf;

use axum::{Router, extract::DefaultBodyLimit, routing::get};
use tower_http::trace::TraceLayer;

pub use db::Db;
pub use galat::Galat;

pub const VERSI: &str = env!("CARGO_PKG_VERSION");

/// Ukuran potongan foto terbesar yang diterima dalam satu permintaan.
pub const BATAS_POTONGAN: usize = 2 * 1024 * 1024;

#[derive(Clone)]
pub struct Keadaan {
    pub db: Db,
    /// Folder data: berisi peta-aset.db, foto/, peta/.
    pub dir: PathBuf,
    /// Alamat yang dipakai HP untuk menghubungi server, misalnya
    /// `http://192.168.1.10:8080`. Bila kosong, diambil dari header Host.
    pub url_publik: Option<String>,
}

impl Keadaan {
    pub fn buka(dir: PathBuf, url_publik: Option<String>) -> anyhow::Result<Self> {
        std::fs::create_dir_all(dir.join("foto").join("sementara"))?;
        std::fs::create_dir_all(dir.join("peta"))?;
        let db = Db::buka(&dir.join("peta-aset.db"))?;
        Ok(Self { db, dir, url_publik })
    }
}

pub fn aplikasi(keadaan: Keadaan) -> Router {
    Router::new()
        .route("/kesehatan", get(api_admin::kesehatan))
        .merge(api_hp::rute())
        .merge(api_admin::rute())
        .merge(peta::rute(&keadaan.dir))
        .fallback(web::berkas_web)
        .layer(DefaultBodyLimit::max(BATAS_POTONGAN + 64 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(keadaan)
}
