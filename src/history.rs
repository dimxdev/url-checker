//! History log: catat ringkasan tiap putaran ke `history/log_<tanggal>.jsonl`.
//!
//! Format **JSONL** (JSON Lines) — 1 baris = 1 putaran. Gampang di-`append`
//! tanpa harus baca-ulang seluruh file, dan gampang dibaca balik baris per baris
//! untuk melihat tren uptime.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::CheckResult;

/// Satu baris history — ringkasan 1 putaran pengecekan.
#[derive(Debug, Serialize, Deserialize)]
pub struct RunEntry {
    /// Waktu putaran selesai (RFC 3339, mis. `2026-09-03T11:25:41+07:00`).
    pub timestamp: String,
    pub total: usize,
    pub up: usize,
    pub down: usize,
    pub duration_secs: f64,
    /// Daftar URL yang DOWN pada putaran ini (kosong kalau semua UP).
    pub down_urls: Vec<String>,
}

impl RunEntry {
    fn from_results(results: &[CheckResult], total_time: Duration) -> Self {
        let down_urls: Vec<String> = results
            .iter()
            .filter(|r| !r.is_up())
            .map(|r| r.url.clone())
            .collect();

        RunEntry {
            timestamp: Local::now().to_rfc3339(),
            total: results.len(),
            up: results.len() - down_urls.len(),
            down: down_urls.len(),
            duration_secs: total_time.as_secs_f64(),
            down_urls,
        }
    }
}

/// Tambahkan 1 baris ke `history/log_<tanggal>.jsonl`. Folder dibuat otomatis.
/// Kembalikan path file yang ditulis (untuk ditampilkan ke user).
pub fn append_run(
    dir: &Path,
    results: &[CheckResult],
    total_time: Duration,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;

    let path = dir.join(format!("log_{}.jsonl", Local::now().format("%Y-%m-%d")));
    let entry = RunEntry::from_results(results, total_time);
    let line = serde_json::to_string(&entry)?;

    // `append(true)` → tulis di akhir file, tidak menimpa. `create(true)` → buat kalau belum ada.
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    writeln!(file, "{line}")?;

    Ok(path)
}
