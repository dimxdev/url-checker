//! Export hasil pengecekan ke file JSON / CSV.
//!
//! `CheckResult` (tipe internal) tidak langsung di-serialize karena mengandung
//! `Duration` dan detail runtime lain. Sebagai gantinya ada `UrlReport` — bentuk
//! "rata" yang enak jadi JSON/CSV dan bisa dibaca ulang nanti (`Deserialize`).

use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::CheckResult;

/// Satu baris hasil yang siap di-export.
#[derive(Debug, Serialize, Deserialize)]
pub struct UrlReport {
    pub url: String,
    pub up: bool,
    /// HTTP status code (kosong kalau request gagal total).
    pub status: Option<u16>,
    /// Label error (kosong kalau berhasil dapat respons).
    pub error: Option<String>,
    pub duration_ms: u64,
    pub retries: u32,
}

impl From<&CheckResult> for UrlReport {
    fn from(result: &CheckResult) -> Self {
        UrlReport {
            url: result.url.clone(),
            up: result.is_up(),
            status: result.status,
            error: result.error.clone(),
            duration_ms: result.duration.as_millis() as u64,
            retries: result.retries,
        }
    }
}

/// Ubah semua `CheckResult` jadi `UrlReport`.
pub fn to_reports(results: &[CheckResult]) -> Vec<UrlReport> {
    results.iter().map(UrlReport::from).collect()
}

/// Bangun path bertimestamp, misal `results_2026-09-03_1430.json`.
pub fn timestamped_path(dir: &Path, extension: &str) -> PathBuf {
    let stamp = Local::now().format("%Y-%m-%d_%H%M");
    dir.join(format!("results_{stamp}.{extension}"))
}

/// Tulis daftar report sebagai JSON array (di-pretty-print).
pub fn write_json(path: &Path, reports: &[UrlReport]) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::fs::File::create(path)?;
    serde_json::to_writer_pretty(file, reports)?;
    Ok(())
}

/// Tulis daftar report sebagai CSV (header + 1 baris per URL).
pub fn write_csv(path: &Path, reports: &[UrlReport]) -> Result<(), Box<dyn std::error::Error>> {
    let mut writer = csv::Writer::from_path(path)?;
    for report in reports {
        // `csv` + `serde`: nama field jadi header, isinya jadi kolom.
        writer.serialize(report)?;
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<UrlReport> {
        vec![
            UrlReport {
                url: "https://example.com".into(),
                up: true,
                status: Some(200),
                error: None,
                duration_ms: 123,
                retries: 0,
            },
            UrlReport {
                url: "https://broken.test".into(),
                up: false,
                status: None,
                error: Some("timeout".into()),
                duration_ms: 5000,
                retries: 2,
            },
        ]
    }

    /// JSON: tulis lalu baca lagi — datanya harus sama persis.
    #[test]
    fn json_round_trip() {
        let reports = sample();
        let json = serde_json::to_string(&reports).unwrap();
        let parsed: Vec<UrlReport> = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].status, Some(200));
        assert_eq!(parsed[1].error.as_deref(), Some("timeout"));
        assert!(!parsed[1].up);
    }

    /// CSV: kolom kosong (`status` / `error` yang `None`) harus kebaca balik jadi `None`.
    #[test]
    fn csv_round_trip() {
        let reports = sample();

        let mut wtr = csv::Writer::from_writer(vec![]);
        for r in &reports {
            wtr.serialize(r).unwrap();
        }
        let bytes = wtr.into_inner().unwrap();

        let mut rdr = csv::Reader::from_reader(bytes.as_slice());
        let parsed: Vec<UrlReport> = rdr.deserialize().collect::<Result<_, _>>().unwrap();

        assert_eq!(parsed[0].error, None);
        assert_eq!(parsed[1].status, None);
        assert_eq!(parsed[1].duration_ms, 5000);
    }
}
