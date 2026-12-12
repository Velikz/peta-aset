use std::{net::SocketAddr, path::PathBuf};

use anyhow::Context;
use peta_aset_server::{Keadaan, VERSI, aplikasi, api_admin};
use tracing_subscriber::EnvFilter;

const BANTUAN: &str = "\
peta-aset-server — server peta aset untuk STB

Pemakaian:
  peta-aset-server [jalan]          Menjalankan server (bawaan)
  peta-aset-server atur-sandi       Mengatur sandi admin web PC
  peta-aset-server cadangkan FILE   Menyalin basis data ke FILE (aman saat server jalan)
  peta-aset-server versi            Menampilkan versi

Pengaturan lewat variabel lingkungan:
  PETA_DATA    Folder data (bawaan: ./data)
  PETA_ALAMAT  Alamat dengar (bawaan: 0.0.0.0:8080)
  PETA_URL     Alamat yang dipakai HP, misalnya http://192.168.1.10:8080
  PETA_SANDI   Sandi untuk atur-sandi tanpa ditanya (opsional)
  RUST_LOG     Tingkat log, misalnya info atau debug
";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(std::env::var("PETA_DATA").unwrap_or_else(|_| "data".into()));
    let url = std::env::var("PETA_URL").ok().filter(|s| !s.is_empty());

    match args.first().map(String::as_str) {
        None | Some("jalan") => jalan(dir, url).await,
        Some("atur-sandi") => {
            let keadaan = Keadaan::buka(dir, url)?;
            let sandi = match std::env::var("PETA_SANDI") {
                Ok(s) => s,
                Err(_) => {
                    eprint!("Sandi admin baru (minimal 8 karakter): ");
                    let mut s = String::new();
                    std::io::stdin().read_line(&mut s)?;
                    s.trim().to_string()
                }
            };
            keadaan
                .db
                .jalankan(move |c| api_admin::atur_sandi(c, &sandi).map_err(|e| peta_aset_server::Galat::salah(e.to_string())))
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            println!("Sandi admin sudah diatur. Semua sesi lama dikeluarkan.");
            Ok(())
        }
        Some("cadangkan") => {
            let tujuan = args.get(1).context("Tulis nama berkas tujuan, misalnya cadangan.db")?.clone();
            if std::path::Path::new(&tujuan).exists() {
                anyhow::bail!("{tujuan} sudah ada; pilih nama lain");
            }
            let keadaan = Keadaan::buka(dir, url)?;
            let t = tujuan.clone();
            keadaan
                .db
                .jalankan(move |c| Ok(c.execute("VACUUM INTO ?1", [t])?))
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            println!("Basis data disalin ke {tujuan}");
            Ok(())
        }
        Some("versi") | Some("--version") => {
            println!("peta-aset-server {VERSI}");
            Ok(())
        }
        _ => {
            print!("{BANTUAN}");
            Ok(())
        }
    }
}

async fn jalan(dir: PathBuf, url: Option<String>) -> anyhow::Result<()> {
    let alamat: SocketAddr = std::env::var("PETA_ALAMAT")
        .unwrap_or_else(|_| "0.0.0.0:8080".into())
        .parse()
        .context("PETA_ALAMAT tidak valid")?;
    let keadaan = Keadaan::buka(dir.clone(), url).context("gagal membuka folder data")?;
    let app = aplikasi(keadaan);
    let pendengar = tokio::net::TcpListener::bind(alamat).await?;
    tracing::info!("peta-aset-server {VERSI} berjalan di http://{alamat} (data: {})", dir.display());
    axum::serve(pendengar, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("berhenti");
        })
        .await?;
    Ok(())
}
