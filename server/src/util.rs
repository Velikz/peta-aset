use rusqlite::Connection;
use sha2::{Digest, Sha256};

pub fn sekarang_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn acak_byte<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("sumber acak sistem tidak tersedia");
    b
}

/// Token acak 32 byte dalam heksadesimal.
pub fn token_acak() -> String {
    hex::encode(acak_byte::<32>())
}

/// Kode pasang yang mudah diketik (tanpa 0/O/1/I).
pub fn kode_pasang_acak() -> String {
    const HURUF: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    acak_byte::<8>()
        .iter()
        .map(|b| HURUF[(*b as usize) % HURUF.len()] as char)
        .collect()
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

pub fn uuid_baru() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Mencatat bahwa satu objek berubah dan mengembalikan nomor urut barunya.
/// Tabel `perubahan` hanya menyimpan satu baris per objek.
pub fn catat_perubahan(c: &Connection, tabel: &str, id: &str) -> rusqlite::Result<i64> {
    c.execute(
        "DELETE FROM perubahan WHERE tabel = ?1 AND baris_id = ?2",
        (tabel, id),
    )?;
    c.execute(
        "INSERT INTO perubahan (tabel, baris_id) VALUES (?1, ?2)",
        (tabel, id),
    )?;
    Ok(c.last_insert_rowid())
}

/// Kode aset: JENIS-PERANGKAT-URUT, misalnya TNG-07-000045.
pub fn kode_aset(jenis: &str, kode_perangkat: &str, urut: i64) -> String {
    format!("{jenis}-{kode_perangkat}-{urut:06}")
}

/// Memecah kode aset menjadi (jenis, kode perangkat, urut).
pub fn urai_kode_aset(kode: &str) -> Option<(&str, &str, i64)> {
    let mut b = kode.split('-');
    let (j, p, u) = (b.next()?, b.next()?, b.next()?);
    if b.next().is_some() || j.is_empty() || p.is_empty() || u.len() < 6 {
        return None;
    }
    Some((j, p, u.parse().ok()?))
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn kode_aset_bolak_balik() {
        let k = kode_aset("TNG", "07", 45);
        assert_eq!(k, "TNG-07-000045");
        assert_eq!(urai_kode_aset(&k), Some(("TNG", "07", 45)));
        assert_eq!(urai_kode_aset("TNG-07"), None);
        assert_eq!(urai_kode_aset("TNG-07-12"), None);
        assert_eq!(urai_kode_aset("TNG-07-00004x"), None);
    }

    #[test]
    fn kode_pasang_8_huruf() {
        let k = kode_pasang_acak();
        assert_eq!(k.len(), 8);
        assert!(!k.contains('0') && !k.contains('O') && !k.contains('I'));
    }
}
