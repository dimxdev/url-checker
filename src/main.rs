mod config;
mod export;
mod history;
mod notify;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::{Parser, ValueEnum};
use comfy_table::{Cell, Color, ContentArrangement, Table, presets::UTF8_FULL};
// Catatan: comfy-table v8 mengganti `load_preset` → `load_style`.
use indicatif::{ProgressBar, ProgressStyle};
use owo_colors::{OwoColorize, Stream::Stdout};
use serde::Deserialize;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::sleep;

// Default bawaan program — dipakai kalau tidak ada di flag CLI maupun config.toml.
const DEFAULT_CONCURRENT: usize = 50;
const DEFAULT_TIMEOUT_SECS: u64 = 10;
const DEFAULT_RETRIES: u32 = 2;
const DEFAULT_INTERVAL_SECS: u64 = 60;

/// Concurrent URL Health Checker — cek status UP/DOWN banyak URL secara paralel.
///
/// Prioritas nilai: flag CLI > isi `config.toml` > default bawaan.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Path ke file berisi daftar URL (1 URL per baris)
    #[arg(short, long, default_value = "urls.txt")]
    file: String,

    /// Path ke file konfigurasi
    #[arg(long, default_value = "config.toml")]
    config: PathBuf,

    /// Maksimal request yang jalan bersamaan
    #[arg(short, long)]
    concurrent: Option<usize>,

    /// Timeout per request (detik)
    #[arg(short, long)]
    timeout: Option<u64>,

    /// Berapa kali retry kalau request gagal (timeout / connection / 5xx)
    #[arg(short, long)]
    retries: Option<u32>,

    /// HTTP method yang dipakai untuk cek
    #[arg(short, long, value_enum)]
    method: Option<HttpMethod>,

    /// Urutan tampil hasil di tabel
    #[arg(short, long, value_enum, default_value_t = SortBy::Down)]
    sort: SortBy,

    /// Tampilkan hanya baris yang DOWN di tabel (summary & export tetap lengkap)
    #[arg(long)]
    only_down: bool,

    /// Export hasil ke format tertentu (bisa lebih dari satu: `--export json,csv`)
    #[arg(short, long, value_enum, value_delimiter = ',')]
    export: Vec<ExportFormat>,

    /// Folder tujuan file export
    #[arg(long, default_value = ".")]
    out_dir: PathBuf,

    /// Mode monitoring: ulangi pengecekan tiap N detik (Ctrl+C untuk berhenti)
    #[arg(short, long)]
    interval: Option<u64>,

    /// Catat ringkasan tiap putaran ke history/log_<tanggal>.jsonl
    #[arg(long)]
    history: bool,

    /// Sembunyikan blok alert daftar URL yang DOWN
    #[arg(long)]
    no_notify: bool,

    /// Jalankan mode sequential (satu per satu) — untuk perbandingan
    #[arg(long)]
    sequential: bool,
}

/// Format file export yang didukung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum ExportFormat {
    Json,
    Csv,
}

/// HTTP method untuk pengecekan.
/// HEAD paling hemat (server tidak kirim body), tapi sebagian endpoint tidak mendukungnya.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
enum HttpMethod {
    Get,
    Head,
    Post,
}

/// Urutan baris di tabel hasil.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum SortBy {
    /// Yang DOWN di atas (biar masalah langsung kelihatan)
    Down,
    /// Sesuai urutan asli di file
    Input,
    /// Paling lambat di atas
    Time,
    /// Berdasar HTTP status code (kecil → besar; error di akhir)
    Code,
    /// Berdasar URL (A→Z)
    Url,
}

/// Urutkan hasil di tempat sesuai pilihan.
/// Semua pakai sort STABIL → item dengan key sama tidak bertukar posisi.
fn sort_results(results: &mut [CheckResult], by: SortBy) {
    match by {
        // `results` sudah dalam urutan file dari `check_all_*`.
        SortBy::Input => {}
        SortBy::Down => results.sort_by_key(CheckResult::is_up),
        // `Reverse` membalik urutan → paling lambat duluan.
        SortBy::Time => results.sort_by_key(|r| std::cmp::Reverse(r.duration)),
        // URL tanpa respons (`None`) dianggap paling besar → jatuh ke bawah.
        SortBy::Code => results.sort_by_key(|r| r.status.unwrap_or(u16::MAX)),
        SortBy::Url => results.sort_by(|a, b| a.url.cmp(&b.url)),
    }
}

/// Opsi pengecekan yang dipakai berulang di banyak fungsi.
/// `Copy` supaya gampang "dititipkan" ke tiap task tanpa ribet ownership.
#[derive(Clone, Copy, Debug)]
struct CheckOptions {
    method: HttpMethod,
    retries: u32,
}

/// Hasil pengecekan 1 URL.
#[derive(Debug)]
struct CheckResult {
    url: String,
    /// HTTP status code kalau request berhasil sampai dapat respons.
    status: Option<u16>,
    /// Lama percobaan TERAKHIR (bukan total semua retry).
    duration: Duration,
    /// Pesan error kalau percobaan terakhir gagal total.
    error: Option<String>,
    /// Berapa kali di-retry sebelum hasil akhir ini didapat (0 = langsung berhasil/gagal).
    retries: u32,
}

impl CheckResult {
    /// URL dianggap UP kalau dapat status code 2xx atau 3xx.
    fn is_up(&self) -> bool {
        matches!(self.status, Some(code) if (200..400).contains(&code))
    }
}

/// Baca file teks, kembalikan daftar URL.
/// Baris kosong dan baris yang diawali `#` (komentar) diabaikan.
fn read_urls(path: &str) -> std::io::Result<Vec<String>> {
    let content = std::fs::read_to_string(path)?;
    let urls = content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect();
    Ok(urls)
}

/// Ubah `reqwest::Error` jadi label pendek yang enak dibaca.
fn classify_error(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "timeout".to_string()
    } else if err.is_connect() {
        "connection failed".to_string()
    } else if err.is_redirect() {
        "too many redirects".to_string()
    } else if err.is_builder() {
        "invalid URL".to_string()
    } else {
        "request failed".to_string()
    }
}

/// Apakah error ini layak di-retry? Timeout & gagal konek biasanya sementara.
/// URL invalid / kebanyakan redirect: retry percuma.
fn is_retriable_error(err: &reqwest::Error) -> bool {
    err.is_timeout() || err.is_connect()
}

/// Bangun request sesuai method yang dipilih.
fn build_request(
    client: &reqwest::Client,
    method: HttpMethod,
    url: &str,
) -> reqwest::RequestBuilder {
    match method {
        HttpMethod::Get => client.get(url),
        HttpMethod::Head => client.head(url),
        HttpMethod::Post => client.post(url),
    }
}

/// Cek 1 URL, dengan retry sampai `opts.retries` kali kalau gagal.
/// Fungsi ini TIDAK pernah panic — semua error dibungkus jadi `CheckResult`.
async fn check_url(client: &reqwest::Client, url: String, opts: CheckOptions) -> CheckResult {
    let mut attempt: u32 = 0;

    loop {
        let start = Instant::now();
        let outcome = build_request(client, opts.method, &url).send().await;
        let duration = start.elapsed();

        match outcome {
            Ok(response) => {
                let code = response.status().as_u16();

                // 5xx = server lagi bermasalah → coba lagi kalau jatah retry masih ada.
                if (500..600).contains(&code) && attempt < opts.retries {
                    attempt += 1;
                    sleep(backoff(attempt)).await;
                    continue;
                }

                return CheckResult {
                    url,
                    status: Some(code),
                    duration,
                    error: None,
                    retries: attempt,
                };
            }
            Err(err) => {
                if is_retriable_error(&err) && attempt < opts.retries {
                    attempt += 1;
                    sleep(backoff(attempt)).await;
                    continue;
                }

                return CheckResult {
                    url,
                    status: None,
                    duration,
                    error: Some(classify_error(&err)),
                    retries: attempt,
                };
            }
        }
    }
}

/// Jeda sebelum retry ke-N. Linear: 300ms, 600ms, 900ms, ...
/// (backoff biar tidak langsung menyerbu server yang lagi sekarat)
fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(300 * u64::from(attempt))
}

/// Cek semua URL SATU PER SATU. Total waktu = penjumlahan semua response time.
async fn check_all_sequential(
    client: &reqwest::Client,
    urls: Vec<String>,
    opts: CheckOptions,
    progress: &ProgressBar,
) -> Vec<CheckResult> {
    let mut results = Vec::with_capacity(urls.len());
    for url in urls {
        results.push(check_url(client, url, opts).await);
        progress.inc(1);
    }
    results
}

/// Cek semua URL BERSAMAAN, dibatasi maksimal `limit` request pada satu waktu.
/// Total waktu ≈ request paling lambat (bukan penjumlahan).
async fn check_all_concurrent(
    client: &reqwest::Client,
    urls: Vec<String>,
    limit: usize,
    opts: CheckOptions,
    progress: &ProgressBar,
) -> Vec<CheckResult> {
    // Semaphore = "tiket" bersama. Hanya `limit` task yang boleh pegang tiket sekaligus.
    // Arc = shared ownership: semua task ikut memiliki Semaphore yang sama.
    let semaphore = Arc::new(Semaphore::new(limit));
    let mut set = JoinSet::new();

    for (index, url) in urls.into_iter().enumerate() {
        // Tiap task butuh salinannya sendiri. Client murah untuk di-clone (pool-nya dibagi).
        let client = client.clone();
        let semaphore = Arc::clone(&semaphore);

        set.spawn(async move {
            // Tunggu sampai dapat tiket. Kalau `limit` task lain sedang jalan, di sini menunggu.
            let _permit = semaphore.acquire().await.expect("semaphore ditutup");
            let result = check_url(&client, url, opts).await;
            // `_permit` otomatis dikembalikan saat keluar dari blok ini (RAII).
            (index, result)
        });
    }

    // Kumpulkan hasil. `join_next` mengembalikan sesuai urutan SELESAI, bukan urutan awal.
    let mut collected: Vec<(usize, CheckResult)> = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(pair) => collected.push(pair),
            Err(join_err) => eprintln!("task gagal: {join_err}"),
        }
        progress.inc(1);
    }

    // Urutkan kembali sesuai urutan asli di file biar output stabil.
    collected.sort_by_key(|(index, _)| *index);
    collected.into_iter().map(|(_, result)| result).collect()
}

/// Buat progress bar bergaya "[####----] 12/50 (2.3s)".
fn make_progress_bar(total: u64) -> ProgressBar {
    let bar = ProgressBar::new(total);
    bar.set_style(
        ProgressStyle::with_template("{msg} [{bar:30}] {pos}/{len} ({elapsed})")
            .expect("template progress bar valid")
            .progress_chars("█▓░"),
    );
    bar.set_message("Checking");
    bar
}

/// Teks + warna untuk kolom "Code".
fn code_cell(result: &CheckResult) -> Cell {
    match (&result.status, &result.error) {
        (Some(code), _) => {
            let color = match code {
                200..=299 => Color::Green,
                300..=399 => Color::Yellow,
                _ => Color::Red,
            };
            Cell::new(code).fg(color)
        }
        (None, Some(err)) => Cell::new(err.to_uppercase()).fg(Color::Red),
        (None, None) => Cell::new("?").fg(Color::Red),
    }
}

/// Susun tabel hasil. Menerima slice berisi referensi supaya pemanggil bebas
/// menyaring baris (mis. `--only-down`) tanpa perlu meng-clone `CheckResult`.
fn build_table(rows: &[&CheckResult]) -> Table {
    let mut table = Table::new();
    table
        .load_style(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec!["URL", "Status", "Code", "Time", "Retry"]);

    for &result in rows {
        let (status_text, status_color) = if result.is_up() {
            ("UP", Color::Green)
        } else {
            ("DOWN", Color::Red)
        };

        table.add_row(vec![
            Cell::new(&result.url),
            Cell::new(status_text).fg(status_color),
            code_cell(result),
            Cell::new(format!("{}ms", result.duration.as_millis())),
            Cell::new(result.retries),
        ]);
    }

    table
}

/// Cetak garis pemisah + ringkasan + alert (kalau ada yang DOWN).
///
/// Warna lewat `if_supports_color`: kalau output di-pipe ke file / bukan terminal,
/// kode warna ANSI otomatis tidak ikut dicetak.
fn print_summary(results: &[CheckResult], total: Duration) {
    let down = results.iter().filter(|r| !r.is_up()).count();
    let up = results.len() - down;
    let line = "━".repeat(50);

    println!("{line}");
    println!(
        "Summary: {} UP, {} DOWN | Total: {:.2}s",
        up.if_supports_color(Stdout, |v| v.green()),
        down.if_supports_color(Stdout, |v| if down > 0 {
            v.red().to_string()
        } else {
            v.to_string()
        }),
        total.as_secs_f64(),
    );

    if down > 0 {
        println!(
            "{}  Alert: {} endpoint down!",
            "⚠".if_supports_color(Stdout, |v| v.yellow()),
            down.if_supports_color(Stdout, |v| v.red().bold().to_string()),
        );
    } else {
        println!(
            "{}",
            "✅ All systems operational".if_supports_color(Stdout, |v| v.green())
        );
    }
    println!("{line}");
}

/// Nilai efektif setelah melapisi: flag CLI > config.toml > default bawaan.
struct Effective {
    concurrent: usize,
    timeout: u64,
    retries: u32,
    method: HttpMethod,
    export: Vec<ExportFormat>,
    /// `Some(n)` = mode monitoring tiap n detik; `None` = jalan sekali.
    interval: Option<u64>,
    /// Tampilkan blok alert daftar URL DOWN.
    notify_on_down: bool,
    /// `Some(dir)` = tulis history log ke folder itu; `None` = tidak mencatat.
    history_dir: Option<PathBuf>,
}

/// Gabungkan `Args` + `Config` jadi nilai final yang benar-benar dipakai.
fn resolve(args: &Args, config: &config::Config) -> Effective {
    let s = &config.settings;

    // Pola `.or()` pada `Option`: ambil yang pertama ada, dari kiri ke kanan.
    let concurrent = args
        .concurrent
        .or(s.concurrent_limit)
        .unwrap_or(DEFAULT_CONCURRENT);
    let timeout = args
        .timeout
        .or(s.timeout_seconds)
        .unwrap_or(DEFAULT_TIMEOUT_SECS);
    let retries = args.retries.or(s.max_retries).unwrap_or(DEFAULT_RETRIES);
    let method = args.method.or(s.method).unwrap_or(HttpMethod::Get);

    // Export: kalau flag CLI diisi, itu yang menang. Kalau tidak, lihat config `[export]`.
    let export = if args.export.is_empty() {
        let mut formats = Vec::new();
        if config.export.json {
            formats.push(ExportFormat::Json);
        }
        if config.export.csv {
            formats.push(ExportFormat::Csv);
        }
        formats
    } else {
        dedup(&args.export)
    };

    // Interval: flag CLI menang; kalau tidak, lihat `[interval]` di config
    // (harus `enabled = true` baru dipakai). `enabled` tanpa `seconds` → default 60.
    let interval = args.interval.or_else(|| {
        if config.interval.enabled {
            Some(config.interval.seconds.unwrap_or(DEFAULT_INTERVAL_SECS))
        } else {
            None
        }
    });

    // Notify: default nyala. `--no-notify` (CLI) atau `on_down = false` (config) mematikannya.
    let notify_on_down = !args.no_notify && config.notify.on_down.unwrap_or(true);

    // History: nyala kalau `--history` (CLI) ATAU `[history] enabled = true` (config).
    let history_dir = if args.history || config.history.enabled {
        let dir = config
            .history
            .dir
            .clone()
            .unwrap_or_else(|| "history".to_string());
        Some(PathBuf::from(dir))
    } else {
        None
    };

    Effective {
        concurrent,
        timeout,
        retries,
        method,
        export,
        interval,
        notify_on_down,
        history_dir,
    }
}

#[tokio::main]
async fn main() {
    let args = Args::parse();

    // 1. Muat config.toml (kalau ada), lalu tentukan nilai efektif.
    let config = match config::load(&args.config) {
        Ok(config::Loaded::FromFile(config)) => {
            println!("Config: {}", args.config.display());
            config
        }
        Ok(config::Loaded::Missing) => config::Config::default(),
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    let settings = resolve(&args, &config);

    // 2. Baca daftar URL dari file.
    let urls = match read_urls(&args.file) {
        Ok(urls) => urls,
        Err(err) => {
            eprintln!("Gagal baca file '{}': {err}", args.file);
            std::process::exit(1);
        }
    };

    if urls.is_empty() {
        eprintln!("File '{}' tidak berisi URL apa pun.", args.file);
        std::process::exit(1);
    }

    // 3. Siapkan 1 HTTP client, dipakai ulang untuk semua request (connection pooling).
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(settings.timeout))
        // Sebagian situs menolak request tanpa User-Agent (balas 403). Set biar wajar.
        .user_agent(concat!("url-checker/", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(client) => client,
        Err(err) => {
            eprintln!("Gagal menyiapkan HTTP client: {err}");
            std::process::exit(1);
        }
    };

    // 4. Jalan sekali, atau berulang kalau mode interval aktif.
    match settings.interval {
        None => {
            run_check_round(&client, &urls, &settings, &args).await;
        }
        Some(secs) => {
            run_interval_loop(&client, &urls, &settings, &args, secs).await;
        }
    }
}

/// Satu putaran pengecekan penuh: request semua URL → tabel → ringkasan → export.
async fn run_check_round(
    client: &reqwest::Client,
    urls: &[String],
    settings: &Effective,
    args: &Args,
) {
    let opts = CheckOptions {
        method: settings.method,
        retries: settings.retries,
    };

    let mode = if args.sequential {
        "sequential".to_string()
    } else {
        format!("concurrent (limit {})", settings.concurrent)
    };
    println!(
        "Checking {} URLs — {mode}, {:?} method, timeout {}s, retries {}\n",
        urls.len(),
        settings.method,
        settings.timeout,
        settings.retries
    );

    // Tiap putaran butuh salinan daftar URL karena `check_all_*` mengonsumsinya.
    let round_urls = urls.to_vec();

    let progress = make_progress_bar(round_urls.len() as u64);
    let run_start = Instant::now();
    let mut results = if args.sequential {
        check_all_sequential(client, round_urls, opts, &progress).await
    } else {
        check_all_concurrent(client, round_urls, settings.concurrent, opts, &progress).await
    };
    let total = run_start.elapsed();
    progress.finish_and_clear();

    sort_results(&mut results, args.sort);

    // `--only-down`: saring baris tabel saja. Summary, export, history tetap lengkap.
    let rows: Vec<&CheckResult> = if args.only_down {
        results.iter().filter(|r| !r.is_up()).collect()
    } else {
        results.iter().collect()
    };

    println!("{}", build_table(&rows));
    print_summary(&results, total);

    // Notifikasi: blok alert daftar URL DOWN (kalau dinyalakan & memang ada yang DOWN).
    if settings.notify_on_down {
        notify::alert_down(&results);
    }

    if !settings.export.is_empty() {
        export_results(&settings.export, &args.out_dir, &results);
    }

    // History log: 1 baris JSONL per putaran.
    if let Some(dir) = &settings.history_dir {
        match history::append_run(dir, &results, total) {
            Ok(path) => println!("History logged → {}", path.display()),
            Err(err) => eprintln!("Gagal tulis history: {err}"),
        }
    }
}

/// Mode monitoring: putaran pengecekan diulang tiap `secs` detik sampai Ctrl+C.
async fn run_interval_loop(
    client: &reqwest::Client,
    urls: &[String],
    settings: &Effective,
    args: &Args,
    secs: u64,
) {
    // `interval` menjadwalkan tick tiap periode. `Delay` = kalau satu putaran lebih
    // lama dari periode, tick berikutnya digeser (bukan langsung nembak untuk "balas dendam").
    let mut ticker = tokio::time::interval(Duration::from_secs(secs));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ticker.tick().await; // tick pertama `interval` selalu instan — buang di sini.

    loop {
        run_check_round(client, urls, settings, args).await;
        println!(
            "\n{} Next check in {secs}s... (Ctrl+C untuk berhenti)\n",
            "⏱".if_supports_color(Stdout, |v| v.cyan())
        );

        // Tunggu tick berikutnya, TAPI juga siap kalau user tekan Ctrl+C duluan.
        tokio::select! {
            _ = ticker.tick() => {}
            _ = tokio::signal::ctrl_c() => {
                println!("{}", "Dihentikan. Sampai jumpa!".if_supports_color(Stdout, |v| v.yellow()));
                break;
            }
        }
    }
}

/// Jalankan semua export yang diminta, cetak lokasi file hasilnya.
fn export_results(formats: &[ExportFormat], out_dir: &std::path::Path, results: &[CheckResult]) {
    let reports = export::to_reports(results);
    println!();

    for format in dedup(formats) {
        let (extension, outcome) = match format {
            ExportFormat::Json => {
                let path = export::timestamped_path(out_dir, "json");
                ("json", export::write_json(&path, &reports).map(|()| path))
            }
            ExportFormat::Csv => {
                let path = export::timestamped_path(out_dir, "csv");
                ("csv", export::write_csv(&path, &reports).map(|()| path))
            }
        };

        match outcome {
            Ok(path) => println!("Exported → {}", path.display()),
            Err(err) => eprintln!("Gagal export {extension}: {err}"),
        }
    }
}

/// Buang duplikat sambil mempertahankan urutan (misal `--export json,json,csv`).
fn dedup(formats: &[ExportFormat]) -> Vec<ExportFormat> {
    let mut seen = Vec::new();
    for &format in formats {
        if !seen.contains(&format) {
            seen.push(format);
        }
    }
    seen
}
