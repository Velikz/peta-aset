use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use rusqlite::Connection;

use crate::galat::Galat;

/// Daftar migrasi bernomor. Tambahkan berkas baru di akhir; jangan ubah
/// berkas lama. Uji `semua_berkas_migrasi_terdaftar` memastikan daftar ini
/// sama dengan isi folder `migrations/`.
pub const MIGRASI: &[(&str, &str)] = &[
    ("0001_awal.sql", include_str!("../migrations/0001_awal.sql")),
    ("0002_jenis_awal.sql", include_str!("../migrations/0002_jenis_awal.sql")),
];

/// Satu koneksi SQLite yang dipakai bergantian. Cukup untuk ~20 HP di STB
/// 2 GB, dan menghindari penulisan bersamaan di kartu/flash yang lambat.
#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl Db {
    pub fn buka(berkas: &Path) -> anyhow::Result<Self> {
        let mut c = Connection::open(berkas)?;
        siapkan(&mut c)?;
        Ok(Db(Arc::new(Mutex::new(c))))
    }

    pub fn buka_memori() -> anyhow::Result<Self> {
        let mut c = Connection::open_in_memory()?;
        siapkan(&mut c)?;
        Ok(Db(Arc::new(Mutex::new(c))))
    }

    /// Menjalankan kerja basis data di thread terpisah agar server tetap
    /// responsif.
    pub async fn jalankan<F, T>(&self, f: F) -> Result<T, Galat>
    where
        F: FnOnce(&mut Connection) -> Result<T, Galat> + Send + 'static,
        T: Send + 'static,
    {
        let c = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let mut g = c.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut g)
        })
        .await?
    }
}

fn siapkan(c: &mut Connection) -> anyhow::Result<()> {
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "synchronous", "NORMAL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.pragma_update(None, "busy_timeout", 5000)?;
    migrasi(c)?;
    Ok(())
}

/// Menjalankan migrasi yang belum pernah dijalankan. Nomor versi disimpan di
/// `PRAGMA user_version`.
pub fn migrasi(c: &mut Connection) -> anyhow::Result<u32> {
    let versi: u32 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if versi as usize > MIGRASI.len() {
        anyhow::bail!(
            "basis data versi {versi} lebih baru dari program ini ({}); pakai program yang lebih baru",
            MIGRASI.len()
        );
    }
    for (i, (nama, sql)) in MIGRASI.iter().enumerate().skip(versi as usize) {
        let tx = c.transaction()?;
        tx.execute_batch(sql)
            .map_err(|e| anyhow::anyhow!("migrasi {nama} gagal: {e}"))?;
        tx.pragma_update(None, "user_version", (i + 1) as u32)?;
        tx.commit()?;
        tracing::info!("migrasi {nama} dijalankan");
    }
    Ok(MIGRASI.len() as u32)
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn semua_berkas_migrasi_terdaftar() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");
        let mut berkas: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".sql"))
            .collect();
        berkas.sort();
        let terdaftar: Vec<String> = MIGRASI.iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(berkas, terdaftar, "tambahkan berkas migrasi baru ke db::MIGRASI");
        for (i, n) in terdaftar.iter().enumerate() {
            assert!(
                n.starts_with(&format!("{:04}_", i + 1)),
                "nomor migrasi harus berurutan: {n}"
            );
        }
    }

    #[test]
    fn migrasi_dua_kali_aman() {
        let mut c = Connection::open_in_memory().unwrap();
        assert_eq!(migrasi(&mut c).unwrap(), MIGRASI.len() as u32);
        assert_eq!(migrasi(&mut c).unwrap(), MIGRASI.len() as u32);
        let n: i64 = c
            .query_row("SELECT count(*) FROM jenis_data", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
    }
}
