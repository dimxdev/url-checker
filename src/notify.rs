//! Notifikasi sederhana: alert mencolok di terminal kalau ada endpoint DOWN.
//!
//! Belum kirim email / webhook — cukup bikin yang bermasalah "kena mata" duluan,
//! sesuai prinsip di `docs/rust-design.md`.

use owo_colors::{OwoColorize, Stream::Stdout};

use crate::CheckResult;

/// Cetak blok alert berisi daftar URL yang DOWN beserta alasannya.
/// Tidak melakukan apa-apa kalau semua UP.
pub fn alert_down(results: &[CheckResult]) {
    let down: Vec<&CheckResult> = results.iter().filter(|r| !r.is_up()).collect();
    if down.is_empty() {
        return;
    }

    let heading = format!("  ⚠  {} ENDPOINT DOWN  ", down.len());
    println!(
        "\n{}",
        heading.if_supports_color(Stdout, |v| v.on_red().white().bold().to_string())
    );

    for result in down {
        let reason = match (&result.status, &result.error) {
            (Some(code), _) => format!("HTTP {code}"),
            (None, Some(err)) => err.clone(),
            (None, None) => "tidak diketahui".to_string(),
        };
        println!(
            "  {} {}  ({reason})",
            "✗".if_supports_color(Stdout, |v| v.red().bold().to_string()),
            result.url,
        );
    }
}
