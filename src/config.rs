//! Baca konfigurasi dari `config.toml`.
//!
//! Semua field opsional (`Option<T>` / `#[serde(default)]`). Aturannya:
//! **flag CLI > isi config.toml > default bawaan program**. Resolusi prioritas
//! itu dikerjakan di `main.rs`; modul ini cuma bertugas membaca file.

use std::path::Path;

use serde::Deserialize;

use crate::HttpMethod;

/// Isi utuh `config.toml`.
///
/// Sengaja TANPA `deny_unknown_fields` di level atas: section yang belum
/// dikenal (mis. `[interval]`, `[notify]` yang datang di phase berikutnya)
/// diabaikan, bukan bikin error.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub settings: Settings,
    pub export: ExportConfig,
    pub interval: IntervalConfig,
    pub notify: NotifyConfig,
    pub history: HistoryConfig,
}

/// Bagian `[settings]`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub timeout_seconds: Option<u64>,
    pub max_retries: Option<u32>,
    pub concurrent_limit: Option<usize>,
    pub method: Option<HttpMethod>,
}

/// Bagian `[export]`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExportConfig {
    pub json: bool,
    pub csv: bool,
}

/// Bagian `[interval]` — mode monitoring berulang.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IntervalConfig {
    pub enabled: bool,
    pub seconds: Option<u64>,
}

/// Bagian `[notify]`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotifyConfig {
    /// Tampilkan blok alert daftar URL DOWN. `None` → default `true`.
    pub on_down: Option<bool>,
}

/// Bagian `[history]`.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HistoryConfig {
    pub enabled: bool,
    /// Folder tujuan log. `None` → default `history`.
    pub dir: Option<String>,
}

/// Hasil load: config-nya + info dari mana asalnya (untuk pesan ke user).
pub enum Loaded {
    /// File ada dan berhasil di-parse.
    FromFile(Config),
    /// File tidak ada — pakai default sepenuhnya.
    Missing,
}

/// Baca file config. Kalau file tidak ada → `Missing` (bukan error).
/// Kalau file ada tapi rusak → `Err` dengan pesan jelas.
pub fn load(path: &Path) -> Result<Loaded, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Loaded::Missing),
        Err(err) => return Err(format!("gagal baca {}: {err}", path.display())),
    };

    toml::from_str::<Config>(&text)
        .map(Loaded::FromFile)
        .map_err(|err| format!("config {} tidak valid: {err}", path.display()))
}
