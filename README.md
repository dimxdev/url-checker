# ⚡ url-checker

> **141 URL dicek dalam 6,5 detik.**
> Satu per satu? **1 menit 45 detik.** Hasilnya identik bedanya cuma: yang satu
> menunggu bersamaan, yang satu menunggu bergiliran.

CLI Rust untuk cek status **UP/DOWN** ratusan URL sekaligus secara **paralel**
(async Tokio) — lengkap dengan progress bar, tabel berwarna, retry otomatis,
export JSON/CSV, dan mode monitoring berulang. Satu binary ~5 MB, tanpa runtime.

```text
Checking [██████████████████████████████] 141/141 (6s)

┌────────────────────────────┬────────┬───────────────────┬────────┬───────┐
│ URL                        │ Status │ Code              │ Time   │ Retry │
╞════════════════════════════╪════════╪═══════════════════╪════════╪═══════╡
│ https://old-api.internal   │ DOWN   │ CONNECTION FAILED │ 1ms    │ 2     │
│ https://payments.acme.io   │ DOWN   │ 503               │ 240ms  │ 2     │
│ https://github.com         │ UP     │ 200               │ 190ms  │ 0     │
│ …                          │ UP     │ 200               │ …      │ 0     │
└────────────────────────────┴────────┴───────────────────┴────────┴───────┘
━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Summary: 139 UP, 2 DOWN | Total: 6.47s
⚠  Alert: 2 endpoint down!
```

Dibangun dari nol sebagai latihan **concurrency Rust** — `tokio::spawn` + `Semaphore`,
ownership antar-task, error handling menyeluruh, serde, modul.
Alasan Rust unggul di sini → [Kenapa Rust jago untuk concurrency](#kenapa-rust-jago-untuk-concurrency).

---

## Tampilan

<p align="center">
  <img src="docs/screenshots/url-checker-1.webp" width="100%" alt="url-checker" />
</p>
<p align="center">
  <img src="docs/screenshots/url-checker-2.webp" width="49%" alt="url-checker" />
  <img src="docs/screenshots/url-checker-3.webp" width="49%" alt="url-checker" />
</p>

## Fitur

- Cek ratusan URL bersamaan, dibatasi concurrent limit (`Semaphore`)
- Progress bar real-time
- Tabel hasil berwarna: URL / Status / Code / Time / Retry
- Timeout + retry otomatis (timeout, connection error, 5xx) dengan backoff
- HTTP method GET / HEAD / POST
- Sorting (`down` / `input` / `time` / `code` / `url`) + filter `--only-down`
- Export hasil ke JSON & CSV (nama file bertimestamp)
- Mode interval: cek berulang tiap N detik, berhenti bersih dengan Ctrl+C
- Notifikasi terminal kalau ada endpoint DOWN
- History log JSONL (1 baris per putaran) untuk melihat tren
- Config file `config.toml` — prioritas: **flag CLI > config.toml > default**

---

## Tech stack

**Bahasa & runtime**

| | Versi | Kegunaan |
|---|---|---|
| Rust | edition 2024 (toolchain 1.98+) | Bahasa utama |
| [`tokio`](https://docs.rs/tokio) | 1.53, feature `full` | Async runtime — `spawn`, `JoinSet`, `Semaphore`, `time::interval`, `signal::ctrl_c` |

**HTTP**

| Crate | Versi | Kegunaan |
|---|---|---|
| [`reqwest`](https://docs.rs/reqwest) | 0.13 — `default-features = false`, feature `rustls` + `http2` | HTTP client (GET/HEAD/POST, timeout, redirect) |
| `rustls` | (transitif via reqwest) | TLS murni-Rust — tidak perlu OpenSSL/schannel |

**CLI & tampilan**

| Crate | Versi | Kegunaan |
|---|---|---|
| [`clap`](https://docs.rs/clap) | 4.6, feature `derive` | Parsing argumen CLI, `--help`, `ValueEnum` |
| [`indicatif`](https://docs.rs/indicatif) | 0.18 | Progress bar real-time |
| [`comfy-table`](https://docs.rs/comfy-table) | 8.0 | Tabel hasil (v8: `load_style`, bukan `load_preset`) |
| [`owo-colors`](https://docs.rs/owo-colors) | 4.4, feature `supports-colors` | Warna terminal + `if_supports_color` (aman saat di-pipe) |

**Data & serialisasi**

| Crate | Versi | Kegunaan |
|---|---|---|
| [`serde`](https://docs.rs/serde) | 1.0, feature `derive` | Fondasi serialisasi (`#[derive(Serialize, Deserialize)]`) |
| [`serde_json`](https://docs.rs/serde_json) | 1.0 | Export JSON + history log JSONL |
| [`csv`](https://docs.rs/csv) | 1.4 | Export CSV (via serde) |
| [`toml`](https://docs.rs/toml) | 1.1 | Parse `config.toml` |
| [`chrono`](https://docs.rs/chrono) | 0.4 — `default-features = false`, feature `clock` | Timestamp nama file export & entri history (RFC 3339) |

**Tooling**

`cargo build/run/test` · `cargo fmt` (rustfmt) · `cargo clippy` (linter)

---

## Instalasi & setup

### 1. Prasyarat

| Wajib | Kegunaan | Cek terpasang |
|---|---|---|
| **Rust** ≥ 1.85 (edition 2024) + `cargo` | compiler & build tool | `rustc --version` &nbsp;·&nbsp; `cargo --version` |
| **Linker C** platform | tahap linking binary | lihat catatan per-OS di bawah |
| **Git** | clone repo | `git --version` |

**Pasang Rust** (semua OS) lewat [rustup](https://rustup.rs):

```bash
# Linux / macOS
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Windows (PowerShell) — atau download rustup-init.exe dari rustup.rs
winget install Rustlang.Rustup
```

Setelah itu buka terminal baru, pastikan:

```bash
rustc --version   # mis. rustc 1.98.0
cargo --version   # mis. cargo 1.98.0
```

**Linker C per-OS:**

- **Windows** — butuh **Visual Studio Build Tools** dengan workload *"Desktop development with C++"* (termasuk Windows SDK). Tanpa ini muncul error `linker 'link.exe' not found`.
  ```powershell
  winget install --id Microsoft.VisualStudio.2022.BuildTools --override `
    "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  ```
  Alternatif tanpa MSVC: `rustup default stable-x86_64-pc-windows-gnu` (pakai toolchain GNU).
- **Debian/Ubuntu** — `sudo apt install build-essential pkg-config`
- **Fedora** — `sudo dnf install gcc`
- **macOS** — `xcode-select --install`

> TLS memakai `rustls` (murni Rust), jadi **tidak perlu** OpenSSL/`libssl-dev`.

### 2. Clone & build

```bash
git clone <url-repo> url-checker
cd url-checker

cargo build            # debug build → target/debug/url-checker
cargo build --release  # optimal   → target/release/url-checker(.exe)
```

Build pertama mengunduh & mengompilasi ~150 crate dependency (1–3 menit). Build
berikutnya inkremental (cepat).

### 3. Jalankan

```bash
# via cargo (paling gampang saat development)
cargo run -- --file urls.txt

# via binary hasil build
./target/release/url-checker --file urls.txt          # Linux/macOS
.\target\release\url-checker.exe --file urls.txt      # Windows
```

Siapkan `urls.txt` (1 URL per baris, `#` = komentar). Contoh sudah ada di repo.
Opsional: salin/sesuaikan `config.toml`.

### 4. (Opsional) pasang sebagai perintah global

```bash
cargo install --path .
# binary tersalin ke ~/.cargo/bin/ → bisa dipanggil `url-checker` dari mana saja
```

### 5. Verifikasi

```bash
cargo test      # 2 unit test (round-trip JSON/CSV) → harus PASS
cargo clippy    # linter → 0 warning
./target/release/url-checker --version
./target/release/url-checker --help
```

### Troubleshooting

| Gejala | Sebab & solusi |
|---|---|
| `linker 'link.exe' not found` (Windows) | VS Build Tools / Windows SDK belum lengkap — pasang workload C++ (lihat atas) |
| `error: linker 'cc' not found` (Linux) | `build-essential` / `gcc` belum ada |
| `rustc`/`cargo` tidak dikenali | terminal belum di-restart setelah install rustup, atau `~/.cargo/bin` belum di `PATH` |
| edisi 2024 error saat compile | Rust terlalu lama — `rustup update` |
| Semua URL `403` | wajar untuk situs yang blok bot; client sudah kirim `User-Agent` standar |

---

## Pemakaian

```bash
url-checker [OPTIONS]
```

| Flag | Default | Keterangan |
|---|---|---|
| `-f, --file <PATH>` | `urls.txt` | File daftar URL (1 per baris, `#` = komentar) |
| `--config <PATH>` | `config.toml` | File konfigurasi (opsional) |
| `-c, --concurrent <N>` | `50` | Maksimal request bersamaan |
| `-t, --timeout <DETIK>` | `10` | Timeout per request |
| `-r, --retries <N>` | `2` | Maksimal retry saat gagal |
| `-m, --method <get\|head\|post>` | `get` | HTTP method (HEAD paling cepat) |
| `-s, --sort <down\|input\|time\|code\|url>` | `down` | Urutan baris tabel |
| `--only-down` | — | Tabel hanya menampilkan yang DOWN |
| `-e, --export <json,csv>` | — | Export hasil (bisa keduanya) |
| `--out-dir <FOLDER>` | `.` | Folder tujuan file export |
| `-i, --interval <DETIK>` | — | Mode monitoring berulang (Ctrl+C untuk stop) |
| `--history` | — | Catat tiap putaran ke `history/log_<tanggal>.jsonl` |
| `--no-notify` | — | Sembunyikan blok alert DOWN |
| `--sequential` | — | Mode satu-per-satu (untuk perbandingan) |

### Contoh

```bash
# Cek cepat dengan HEAD, tampilkan yang bermasalah dulu
url-checker -f urls.txt -m head

# Cek + export ke JSON dan CSV
url-checker -f urls.txt --export json,csv --out-dir hasil

# Monitor tiap 5 menit, catat history
url-checker -f endpoints.txt -i 300 --history

# Bandingkan sequential vs paralel (pakai file bench ~140 URL)
url-checker -f urls-bench.txt -m head --sequential
url-checker -f urls-bench.txt -m head
```

> **File input**: `urls.txt` (16 URL) untuk coba cepat · `urls-bench.txt` (~140 URL)
> untuk demo/benchmark concurrency. Buat file sendiri untuk endpoint yang mau kamu pantau.

---

## Kenapa Rust jago untuk concurrency

Tugas ini **I/O-bound**: 99% waktunya cuma menunggu jaringan, bukan menghitung.
Kalau dikerjakan satu per satu (sequential), total waktu = **jumlah** semua waktu tunggu.
Kalau semua request "menunggu bersamaan", total waktu ≈ **request paling lambat saja**.

### Benchmark

141 URL, method HEAD, `--concurrent 50`, di koneksi rumahan (latency internasional tinggi):

| Mode | Waktu | Hasil |
|---|---:|---|
| `--sequential` | **104.8 s** | 125 UP / 16 DOWN |
| concurrent (limit 50) | **6.5 s** | 126 UP / 15 DOWN |

→ **~16× lebih cepat**, hasil identik. Makin banyak URL / makin lambat tiap endpoint,
selisihnya makin ekstrem. (Angka absolut tergantung jaringan; yang konsisten adalah rasionya.)

Catatan menarik dari benchmark: menaikkan limit ke 100 justru **lebih lambat** (~15 s) —
di titik itu koneksi internetnya sendiri yang jadi leher botol, bukan program. Concurrent
limit bukan "makin besar makin bagus"; `Semaphore` ada supaya kamu bisa cari titik pas.

### Apa yang bikin Rust cocok

| | Penjelasan |
|---|---|
| **Async ringan** | 140 request bersamaan = 140 *task* async (bukan 140 OS thread). Tiap task cuma butuh beberapa ratus byte state; runtime Tokio menjadwalkannya di segelintir thread. Ratusan–ribuan koneksi = overhead memori kecil. |
| **Nol runtime / GC** | Tidak ada garbage collector yang "stop-the-world" di tengah 200 request. Binary tunggal ~5 MB, jalan langsung tanpa VM/interpreter. |
| **Concurrency aman by compile** | `Send`/`Sync` dicek compiler. Data yang dibagi antar-task **wajib** lewat `Arc`/`Mutex`/channel — data race yang lolos ke runtime praktis tidak mungkin. Bug "kadang-kadang muncul" khas multithreading dicegat sebelum program jalan. |
| **Error tidak bisa "diam-diam"** | Tiap request bisa gagal (timeout, DNS, connection refused, 5xx). `Result<T, E>` memaksa semuanya ditangani eksplisit — di project ini tercermin dari `CheckResult` yang selalu terisi, tidak pernah `panic`. |
| **`select!` untuk pembatalan** | Mode interval: menunggu "waktunya cek lagi" ATAU "Ctrl+C" secara bersamaan, yang duluan menang, sisanya dibatalkan bersih — tanpa flag global atau thread khusus. |

### Dibanding pendekatan lain

- **Thread-per-request** (mis. gaya lama Java/C): 1 OS thread ≈ 1 MB stack → 500 request ≈ 500 MB hanya untuk stack. Async task jauh lebih murah.
- **Goroutine (Go)**: model mirip (green thread murah) dan ergonomis. Beda utamanya: Rust menangkap data race & lupa-handle-error di **compile time**, Go menyerahkan sebagian ke runtime (race detector, `if err != nil` yang bisa dilupakan). Trade-off: Rust lebih rewel saat menulis.
- **Bahasa ber-GC single-thread + event loop** (Node.js): bisa I/O-concurrent juga, tapi CPU-bound sedikit saja langsung nge-block event loop, dan ada jeda GC. Untuk tool yang harus stabil di beban tinggi, Rust lebih ketat.

> ⚠️ Etika: satu putaran = 1 request GET/HEAD per URL, wajar. Tapi **jangan** arahkan
> `--interval` pendek ke situs milik orang lain — itu jadi beban yang tidak diminta.
> Pantau endpoint milikmu sendiri.

---

## config.toml

Semua baris opsional — yang hilang otomatis pakai default. Flag CLI selalu menang.

```toml
[settings]
timeout_seconds  = 10
max_retries      = 2
concurrent_limit = 50
method           = "GET"      # GET | HEAD | POST

[export]
json = false
csv  = false

[interval]
enabled = false
seconds = 60

[notify]
on_down = true

[history]
enabled = false
dir     = "history"
```

---

## Struktur kode

| File | Isi |
|---|---|
| `src/main.rs` | Entry point, CLI (clap), orkestrasi concurrency, tabel & summary |
| `src/config.rs` | Baca & parse `config.toml` |
| `src/export.rs` | `UrlReport` + export JSON/CSV |
| `src/history.rs` | Tulis history log JSONL |
| `src/notify.rs` | Alert terminal untuk endpoint DOWN |
