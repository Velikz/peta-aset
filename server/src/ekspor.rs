//! Ekspor data ke CSV, GeoJSON, KML, GPX, dan Excel (xlsx).

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::{
    galat::Galat,
    model::{Aset, Bidang, JenisData},
};

pub struct Berkas {
    pub isi: Vec<u8>,
    pub mime: &'static str,
    pub ekstensi: &'static str,
}

pub fn buat(
    format: &str,
    aset: &[Aset],
    jenis: &[JenisData],
    foto: &HashMap<String, Vec<String>>,
) -> Result<Berkas, Galat> {
    let jenis: HashMap<&str, &JenisData> = jenis.iter().map(|j| (j.kode.as_str(), j)).collect();
    match format {
        "csv" => Ok(Berkas { isi: csv(aset, &jenis, foto), mime: "text/csv; charset=utf-8", ekstensi: "csv" }),
        "geojson" => Ok(Berkas {
            isi: serde_json::to_vec_pretty(&geojson(aset, &jenis, foto))?,
            mime: "application/geo+json",
            ekstensi: "geojson",
        }),
        "kml" => Ok(Berkas { isi: kml(aset, &jenis).into_bytes(), mime: "application/vnd.google-earth.kml+xml", ekstensi: "kml" }),
        "gpx" => Ok(Berkas { isi: gpx(aset, &jenis).into_bytes(), mime: "application/gpx+xml", ekstensi: "gpx" }),
        "xlsx" => Ok(Berkas {
            isi: xlsx(aset, &jenis, foto).map_err(|e| Galat::Internal(e.to_string()))?,
            mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            ekstensi: "xlsx",
        }),
        lain => Err(Galat::salah(format!("Format {lain} tidak dikenal"))),
    }
}

fn nilai_teks(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(true)) => "Ya".into(),
        Some(Value::Bool(false)) => "Tidak".into(),
        Some(v) => v.to_string(),
    }
}

fn tautan_peta(a: &Aset) -> String {
    format!("https://www.google.com/maps/search/?api=1&query={:.7},{:.7}", a.lat, a.lon)
}

fn waktu_teks(ms: i64) -> String {
    // Format ISO sederhana (UTC) tanpa pustaka tambahan.
    let detik = ms.div_euclid(1000);
    let hari = detik.div_euclid(86400);
    let sisa = detik.rem_euclid(86400);
    let (y, m, d) = tanggal_dari_hari(hari);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", sisa / 3600, sisa % 3600 / 60, sisa % 60)
}

/// Algoritma hari-sejak-epoch ke tanggal (Howard Hinnant).
fn tanggal_dari_hari(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

/// Semua bidang dari jenis yang muncul, tanpa dobel, sesuai urutan templat.
fn kolom_bidang<'a>(aset: &[Aset], jenis: &HashMap<&str, &'a JenisData>) -> Vec<&'a Bidang> {
    let mut kunci = std::collections::HashSet::new();
    let mut hasil = Vec::new();
    let mut kode_jenis: Vec<&str> = aset.iter().map(|a| a.jenis.as_str()).collect();
    kode_jenis.sort_by_key(|k| jenis.get(k).map(|j| j.urutan).unwrap_or(0));
    kode_jenis.dedup();
    for k in kode_jenis {
        if let Some(j) = jenis.get(k) {
            for b in &j.bidang {
                if kunci.insert(b.kunci.as_str()) {
                    hasil.push(b);
                }
            }
        }
    }
    hasil
}

fn sel_csv(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn csv(aset: &[Aset], jenis: &HashMap<&str, &JenisData>, foto: &HashMap<String, Vec<String>>) -> Vec<u8> {
    let bidang = kolom_bidang(aset, jenis);
    let mut kepala = vec!["Kode".to_string(), "Jenis".into(), "Lintang".into(), "Bujur".into()];
    kepala.extend(bidang.iter().map(|b| b.label.clone()));
    kepala.extend(["Jumlah foto".into(), "Dibuat".into(), "Diubah".into(), "Tautan Google Maps".into()]);
    // BOM supaya Excel membaca UTF-8 dengan benar.
    let mut out = String::from("\u{feff}");
    out.push_str(&kepala.iter().map(|s| sel_csv(s)).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
    for a in aset {
        let mut baris = vec![
            a.kode.clone(),
            jenis.get(a.jenis.as_str()).map(|j| j.nama.clone()).unwrap_or_else(|| a.jenis.clone()),
            format!("{:.7}", a.lat),
            format!("{:.7}", a.lon),
        ];
        baris.extend(bidang.iter().map(|b| nilai_teks(a.atribut.get(&b.kunci))));
        baris.push(foto.get(&a.id).map(|f| f.len()).unwrap_or(0).to_string());
        baris.push(waktu_teks(a.dibuat_pada));
        baris.push(waktu_teks(a.diubah_pada));
        baris.push(tautan_peta(a));
        out.push_str(&baris.iter().map(|s| sel_csv(s)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out.into_bytes()
}

pub fn geojson(aset: &[Aset], jenis: &HashMap<&str, &JenisData>, foto: &HashMap<String, Vec<String>>) -> Value {
    let fitur: Vec<Value> = aset
        .iter()
        .map(|a| {
            json!({
                "type": "Feature",
                "id": a.id,
                "geometry": { "type": "Point", "coordinates": [a.lon, a.lat] },
                "properties": {
                    "kode": a.kode,
                    "jenis": a.jenis,
                    "nama_jenis": jenis.get(a.jenis.as_str()).map(|j| j.nama.as_str()),
                    "atribut": a.atribut,
                    "foto": foto.get(&a.id).cloned().unwrap_or_default(),
                    "diubah_pada": a.diubah_pada,
                }
            })
        })
        .collect();
    json!({ "type": "FeatureCollection", "features": fitur })
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn kml(aset: &[Aset], jenis: &HashMap<&str, &JenisData>) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n<Document>\n<name>Peta aset</name>\n",
    );
    let mut kode_jenis: Vec<&str> = aset.iter().map(|a| a.jenis.as_str()).collect();
    kode_jenis.dedup();
    kode_jenis.sort();
    kode_jenis.dedup();
    for kj in kode_jenis {
        let j = jenis.get(kj);
        out.push_str(&format!("<Folder><name>{}</name>\n", xml(j.map(|j| j.nama.as_str()).unwrap_or(kj))));
        for a in aset.iter().filter(|a| a.jenis == kj) {
            out.push_str(&format!("<Placemark><name>{}</name><ExtendedData>", xml(&a.kode)));
            if let Some(j) = j {
                for b in &j.bidang {
                    out.push_str(&format!(
                        "<Data name=\"{}\"><displayName>{}</displayName><value>{}</value></Data>",
                        xml(&b.kunci),
                        xml(&b.label),
                        xml(&nilai_teks(a.atribut.get(&b.kunci)))
                    ));
                }
            }
            out.push_str(&format!(
                "</ExtendedData><Point><coordinates>{:.7},{:.7},0</coordinates></Point></Placemark>\n",
                a.lon, a.lat
            ));
        }
        out.push_str("</Folder>\n");
    }
    out.push_str("</Document>\n</kml>\n");
    out
}

fn gpx(aset: &[Aset], jenis: &HashMap<&str, &JenisData>) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gpx version=\"1.1\" creator=\"peta-aset\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n",
    );
    for a in aset {
        let nama_jenis = jenis.get(a.jenis.as_str()).map(|j| j.nama.as_str()).unwrap_or(&a.jenis);
        out.push_str(&format!(
            "<wpt lat=\"{:.7}\" lon=\"{:.7}\"><name>{}</name><type>{}</type></wpt>\n",
            a.lat,
            a.lon,
            xml(&a.kode),
            xml(nama_jenis)
        ));
    }
    out.push_str("</gpx>\n");
    out
}

fn xlsx(
    aset: &[Aset],
    jenis: &HashMap<&str, &JenisData>,
    foto: &HashMap<String, Vec<String>>,
) -> Result<Vec<u8>, rust_xlsxwriter::XlsxError> {
    use rust_xlsxwriter::{Format, Url, Workbook};
    let mut wb = Workbook::new();
    let tebal = Format::new().set_bold();
    let mut kode_jenis: Vec<&str> = aset.iter().map(|a| a.jenis.as_str()).collect();
    kode_jenis.sort_by_key(|k| (jenis.get(k).map(|j| j.urutan).unwrap_or(0), k.to_string()));
    kode_jenis.dedup();
    if kode_jenis.is_empty() {
        wb.add_worksheet().set_name("Kosong")?.write(0, 0, "Belum ada data")?;
    }
    for kj in kode_jenis {
        let j = jenis.get(kj);
        let nama_lembar: String = j.map(|j| j.nama.clone()).unwrap_or_else(|| kj.to_string())
            .chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
        let ws = wb.add_worksheet();
        ws.set_name(&nama_lembar)?;
        let bidang: Vec<&Bidang> = j.map(|j| j.bidang.iter().collect()).unwrap_or_default();
        let mut kepala = vec!["Kode", "Lintang", "Bujur"];
        kepala.extend(bidang.iter().map(|b| b.label.as_str()));
        kepala.extend(["Jumlah foto", "Diubah", "Google Maps"]);
        for (i, h) in kepala.iter().enumerate() {
            ws.write_with_format(0, i as u16, *h, &tebal)?;
        }
        for (r, a) in aset.iter().filter(|a| a.jenis == kj).enumerate() {
            let r = r as u32 + 1;
            ws.write(r, 0, &a.kode)?;
            ws.write(r, 1, a.lat)?;
            ws.write(r, 2, a.lon)?;
            for (i, b) in bidang.iter().enumerate() {
                let col = 3 + i as u16;
                match a.atribut.get(&b.kunci) {
                    Some(Value::Number(n)) => {
                        ws.write(r, col, n.as_f64().unwrap_or_default())?;
                    }
                    v => {
                        ws.write(r, col, nilai_teks(v))?;
                    }
                }
            }
            let c = 3 + bidang.len() as u16;
            ws.write(r, c, foto.get(&a.id).map(|f| f.len()).unwrap_or(0) as u32)?;
            ws.write(r, c + 1, waktu_teks(a.diubah_pada))?;
            ws.write(r, c + 2, Url::new(tautan_peta(a)).set_text("Buka"))?;
        }
        ws.autofit();
        ws.set_freeze_panes(1, 1)?;
    }
    wb.save_to_buffer()
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn tanggal_benar() {
        assert_eq!(waktu_teks(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(waktu_teks(1_765_557_000_000), "2025-12-12 16:30:00 UTC");
    }

    #[test]
    fn csv_lolos_koma_dan_kutip() {
        assert_eq!(sel_csv("a,b"), "\"a,b\"");
        assert_eq!(sel_csv("kata \"x\""), "\"kata \"\"x\"\"\"");
        assert_eq!(sel_csv("biasa"), "biasa");
    }
}
