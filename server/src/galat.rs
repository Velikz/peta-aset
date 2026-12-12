use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

/// Semua kesalahan yang bisa dikembalikan ke HP atau web.
#[derive(Debug, thiserror::Error)]
pub enum Galat {
    #[error("perlu masuk dulu")]
    TidakMasuk,
    #[error("tidak ditemukan")]
    TidakAda,
    #[error("{0}")]
    Salah(String),
    #[error("{pesan}")]
    Bentrok { pesan: String, data: serde_json::Value },
    #[error("kesalahan server: {0}")]
    Internal(String),
}

impl Galat {
    pub fn salah(p: impl Into<String>) -> Self {
        Galat::Salah(p.into())
    }
}

impl IntoResponse for Galat {
    fn into_response(self) -> Response {
        let (kode, data) = match &self {
            Galat::TidakMasuk => (StatusCode::UNAUTHORIZED, json!({})),
            Galat::TidakAda => (StatusCode::NOT_FOUND, json!({})),
            Galat::Salah(_) => (StatusCode::BAD_REQUEST, json!({})),
            Galat::Bentrok { data, .. } => (StatusCode::CONFLICT, data.clone()),
            Galat::Internal(p) => {
                tracing::error!("{p}");
                (StatusCode::INTERNAL_SERVER_ERROR, json!({}))
            }
        };
        let mut isi = json!({ "galat": self.to_string() });
        if let (Some(o), Some(d)) = (isi.as_object_mut(), data.as_object()) {
            for (k, v) in d {
                o.insert(k.clone(), v.clone());
            }
        }
        (kode, Json(isi)).into_response()
    }
}

impl From<rusqlite::Error> for Galat {
    fn from(e: rusqlite::Error) -> Self {
        Galat::Internal(format!("basis data: {e}"))
    }
}
impl From<std::io::Error> for Galat {
    fn from(e: std::io::Error) -> Self {
        Galat::Internal(format!("berkas: {e}"))
    }
}
impl From<serde_json::Error> for Galat {
    fn from(e: serde_json::Error) -> Self {
        Galat::Salah(format!("JSON tidak valid: {e}"))
    }
}
impl From<tokio::task::JoinError> for Galat {
    fn from(e: tokio::task::JoinError) -> Self {
        Galat::Internal(e.to_string())
    }
}
