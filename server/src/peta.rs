//! Peta dasar. Berkas `dasar.pmtiles` (potongan OpenStreetMap dari
//! Protomaps) diletakkan di folder data `peta/`. Server melayaninya dengan
//! permintaan Range, dan `/peta/gaya.json` membuat gaya MapLibre yang sama
//! untuk web PC dan aplikasi Android.
//!
//! Bila berkas belum ada, gaya memakai ubin OpenStreetMap daring sebagai
//! cadangan sementara (perlu internet, hanya untuk uji coba).

use std::path::Path;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, header},
    routing::get,
};
use serde_json::{Value, json};
use tower_http::services::ServeDir;

use crate::Keadaan;

pub const NAMA_BERKAS: &str = "dasar.pmtiles";

pub fn rute(dir: &Path) -> Router<Keadaan> {
    Router::new()
        .route("/peta/gaya.json", get(gaya))
        .nest_service("/peta/berkas", ServeDir::new(dir.join("peta")))
}

fn alamat_dasar(k: &Keadaan, h: &HeaderMap) -> String {
    if let Some(u) = &k.url_publik {
        return u.trim_end_matches('/').to_string();
    }
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("localhost:8080");
    let skema = h
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("http");
    format!("{skema}://{host}")
}

async fn gaya(State(k): State<Keadaan>, h: HeaderMap) -> Json<Value> {
    let ada_pmtiles = k.dir.join("peta").join(NAMA_BERKAS).exists();
    if ada_pmtiles {
        let url = format!("pmtiles://{}/peta/berkas/{NAMA_BERKAS}", alamat_dasar(&k, &h));
        Json(gaya_pmtiles(&url))
    } else {
        Json(gaya_osm_daring())
    }
}

/// Gaya sederhana untuk skema Protomaps (lapisan earth, water, landuse,
/// roads, buildings, boundaries). Tanpa label teks, supaya tidak perlu berkas
/// huruf (glyph) dan tetap jalan tanpa internet.
pub fn gaya_pmtiles(url: &str) -> Value {
    let jalan = |id: &str, filter: Value, warna: &str, lebar: Value, zmin: f64| {
        json!({
            "id": id, "type": "line", "source": "dasar", "source-layer": "roads",
            "minzoom": zmin, "filter": filter,
            "layout": { "line-cap": "round", "line-join": "round" },
            "paint": { "line-color": warna, "line-width": lebar }
        })
    };
    json!({
        "version": 8,
        "name": "Peta dasar (PMTiles)",
        "sources": {
            "dasar": {
                "type": "vector",
                "url": url,
                "attribution": "© OpenStreetMap, Protomaps"
            }
        },
        "layers": [
            { "id": "latar", "type": "background", "paint": { "background-color": "#dfe6ea" } },
            { "id": "daratan", "type": "fill", "source": "dasar", "source-layer": "earth",
              "paint": { "fill-color": "#f2efe9" } },
            { "id": "tutupan", "type": "fill", "source": "dasar", "source-layer": "landcover",
              "paint": { "fill-color": "#dcebd2", "fill-opacity": 0.6 } },
            { "id": "guna-lahan", "type": "fill", "source": "dasar", "source-layer": "landuse",
              "paint": { "fill-color": ["match", ["get", "kind"],
                    ["park", "forest", "wood", "nature_reserve", "grass", "farmland"], "#cfe5c0",
                    ["residential"], "#ece8e1",
                    ["industrial", "commercial"], "#e7e0e8",
                    "#ebe7df"], "fill-opacity": 0.8 } },
            { "id": "air", "type": "fill", "source": "dasar", "source-layer": "water",
              "paint": { "fill-color": "#a9cbe6" } },
            { "id": "bangunan", "type": "fill", "source": "dasar", "source-layer": "buildings",
              "minzoom": 14, "paint": { "fill-color": "#d9d0c9", "fill-outline-color": "#c4b9b0" } },
            jalan("jalan-kecil", json!(["in", ["get", "kind"], ["literal", ["minor_road", "other", "path"]]]),
                  "#ffffff", json!(["interpolate", ["linear"], ["zoom"], 12, 0.5, 18, 8]), 12.0),
            jalan("jalan-utama", json!(["==", ["get", "kind"], "major_road"]),
                  "#fff3c4", json!(["interpolate", ["linear"], ["zoom"], 8, 0.6, 18, 12]), 7.0),
            jalan("jalan-tol", json!(["==", ["get", "kind"], "highway"]),
                  "#f7c97c", json!(["interpolate", ["linear"], ["zoom"], 5, 0.8, 18, 14]), 5.0),
            { "id": "batas", "type": "line", "source": "dasar", "source-layer": "boundaries",
              "paint": { "line-color": "#9a8fb0", "line-width": 1, "line-dasharray": [3, 2] } }
        ]
    })
}

pub fn gaya_osm_daring() -> Value {
    json!({
        "version": 8,
        "name": "OpenStreetMap daring (sementara)",
        "sources": {
            "osm": {
                "type": "raster",
                "tiles": ["https://tile.openstreetmap.org/{z}/{x}/{y}.png"],
                "tileSize": 256,
                "maxzoom": 19,
                "attribution": "© OpenStreetMap"
            }
        },
        "layers": [ { "id": "osm", "type": "raster", "source": "osm" } ]
    })
}
