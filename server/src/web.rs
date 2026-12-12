//! Berkas web PC (HTML/JS/CSS) yang ditanam di dalam program, sehingga STB
//! cukup menjalankan satu berkas.

use axum::{
    body::Body,
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "web/"]
struct Web;

pub async fn berkas_web(uri: Uri) -> Response {
    let jalur = uri.path().trim_start_matches('/');
    if jalur.starts_with("api/") || jalur.starts_with("admin/api/") {
        return (StatusCode::NOT_FOUND, "tidak ditemukan").into_response();
    }
    let jalur = if jalur.is_empty() { "index.html" } else { jalur };
    let (jalur, berkas) = match Web::get(jalur) {
        Some(b) => (jalur, b),
        None => match Web::get("index.html") {
            Some(b) => ("index.html", b),
            None => return (StatusCode::NOT_FOUND, "tidak ditemukan").into_response(),
        },
    };
    let mime = berkas.metadata.mimetype().to_string();
    let simpan = if jalur.starts_with("vendor/") { "public, max-age=604800" } else { "no-cache" };
    (
        [(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, simpan.to_string())],
        Body::from(berkas.data.into_owned()),
    )
        .into_response()
}
