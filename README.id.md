[English](README.md) | **Bahasa Indonesia**

# url-checker

url-checker adalah alat baris perintah yang ditulis dengan Rust untuk memeriksa status UP atau DOWN banyak URL sekaligus. Pemeriksaan berjalan paralel di atas runtime async Tokio, sehingga daftar ratusan URL selesai dalam hitungan detik, bukan menit. Hasilnya satu binary (sekitar 5 MB) tanpa runtime tambahan, dan memakai `rustls` sehingga OpenSSL tidak diperlukan.

Ini adalah proyek pribadi yang dibuat dari nol sebagai latihan concurrency di Rust: `tokio::spawn` dengan `Semaphore`, ownership antar-task, penanganan error yang eksplisit, serde, dan modul.

Pada satu kali benchmark (141 URL, method HEAD, 50 request bersamaan, koneksi rumahan), pemeriksaan paralel memakan waktu 6,5 detik dan pemeriksaan berurutan (`--sequential`) memakan waktu 104,8 detik, dengan hasil yang hampir sama (126 UP dan 15 DOWN dibanding 125 UP dan 16 DOWN). Angka absolut bergantung pada jaringan.

```text
Checking [██████████████████████████████] 141/141 (6s)

┌────────────────────────────┬────────┬───────────────────┬────────┬───────┐
│ URL                        │ Status │ Code              │ Time   │ Retry │
╞════════════════════════════╪════════╪═══════════════════╪════════╪═══════╡
│ https://old-api.internal   │ DOWN   │ CONNECTION FAILED │ 1ms    │ 2     │
│ https://payments.acme.io   │ DOWN   │ 503               │ 240ms  │ 2     │
│ https://github.com         │ UP     │ 200               │ 190ms  │ 0     │
└────────────────────────────┴────────┴───────────────────┴────────┴───────┘
Summary: 139 UP, 2 DOWN | Total: 6.47s
```

## Tampilan

<p align="center">
  <img src="docs/screenshots/url-checker-1.webp" width="100%" alt="url-checker" />
</p>
<p align="center">
  <img src="docs/screenshots/url-checker-2.webp" width="49%" alt="url-checker" />
  <img src="docs/screenshots/url-checker-3.webp" width="49%" alt="url-checker" />
</p>

## Fitur

- Pemeriksaan paralel dengan batas jumlah request bersamaan (`Semaphore`).
- Progress bar real-time dan tabel hasil berwarna (URL, Status, Code, Time, Retry).
- Timeout dan retry otomatis dengan backoff untuk timeout, error koneksi, dan respons 5xx.
- Method HTTP GET, HEAD, dan POST.
- Pengurutan (`down`, `input`, `time`, `code`, `url`) dan filter `--only-down`.
- Ekspor ke JSON dan CSV dengan nama berkas bertimestamp.
- Mode interval: mengulang pemeriksaan setiap N detik dan berhenti dengan bersih lewat Ctrl+C.
- Peringatan di terminal saat ada endpoint DOWN.
- Log riwayat opsional dalam JSONL (satu baris per putaran) untuk melihat tren.
- Konfigurasi dari `config.toml`. Prioritas: flag CLI, lalu `config.toml`, lalu nilai bawaan.

## Teknologi

- Rust, edisi 2024.
- `tokio` (runtime async, `JoinSet`, `Semaphore`, `time::interval`, `signal::ctrl_c`).
- `reqwest` dengan `rustls` dan `http2` (klien HTTP).
- `clap` (CLI), `indicatif` (progress bar), `comfy-table` (tabel), `owo-colors` (warna terminal).
- `serde`, `serde_json`, `csv`, `toml`, `chrono`.

## Struktur proyek

| Berkas | Isi |
|---|---|
| `src/main.rs` | Titik masuk, CLI (clap), orkestrasi concurrency, tabel dan ringkasan |
| `src/config.rs` | Membaca dan mengurai `config.toml` |
| `src/export.rs` | Tipe laporan dan ekspor JSON/CSV |
| `src/history.rs` | Log riwayat JSONL |
| `src/notify.rs` | Peringatan terminal untuk endpoint DOWN |
| `urls.txt` | Daftar contoh kecil (15 URL) |
| `urls-bench.txt` | Daftar benchmark (141 URL) |

## Memulai

Prasyarat: Rust 1.85 atau lebih baru (edisi 2024) dengan `cargo`, linker C untuk platform Anda (di Windows, Visual Studio Build Tools dengan workload C++; di Debian/Ubuntu, `build-essential`; di macOS, `xcode-select --install`), dan Git.

```bash
git clone https://github.com/dimxdev/url-checker.git
cd url-checker

cargo build --release          # target/release/url-checker
cargo run -- --file urls.txt   # menjalankan saat pengembangan
cargo install --path .         # opsional: pasang sebagai perintah global
cargo test                     # 2 unit test (round trip JSON/CSV)
```

Berkas masukan berisi satu URL per baris; baris yang diawali `#` adalah komentar.

### Opsi

| Flag | Bawaan | Keterangan |
|---|---|---|
| `-f, --file <PATH>` | `urls.txt` | Berkas daftar URL |
| `--config <PATH>` | `config.toml` | Berkas konfigurasi (opsional) |
| `-c, --concurrent <N>` | `50` | Maksimal request bersamaan |
| `-t, --timeout <DETIK>` | `10` | Timeout per request |
| `-r, --retries <N>` | `2` | Maksimal retry saat gagal |
| `-m, --method <get\|head\|post>` | `get` | Method HTTP (HEAD paling cepat) |
| `-s, --sort <down\|input\|time\|code\|url>` | `down` | Urutan baris |
| `--only-down` | mati | Hanya menampilkan baris DOWN |
| `-e, --export <json,csv>` | tidak ada | Mengekspor hasil (salah satu atau keduanya) |
| `--out-dir <FOLDER>` | `.` | Folder untuk berkas ekspor |
| `-i, --interval <DETIK>` | tidak ada | Mengulang pemeriksaan (Ctrl+C untuk berhenti) |
| `--history` | mati | Mencatat tiap putaran ke `history/log_<tanggal>.jsonl` |
| `--no-notify` | mati | Menyembunyikan blok peringatan DOWN |
| `--sequential` | mati | Satu per satu, untuk perbandingan |

### Contoh

```bash
url-checker -f urls.txt -m head
url-checker -f urls.txt --export json,csv --out-dir hasil
url-checker -f endpoints.txt -i 300 --history
url-checker -f urls-bench.txt -m head --sequential   # bandingkan dengan baris berikutnya
url-checker -f urls-bench.txt -m head
```

### config.toml

Semua kunci bersifat opsional.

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

## Mengapa cocok untuk concurrency

Tugas ini terikat I/O: hampir seluruh waktu dipakai menunggu jaringan. Secara berurutan, total waktu adalah jumlah semua waktu tunggu; secara paralel, totalnya mendekati request yang paling lambat. Setiap request adalah task async, bukan thread sistem operasi, sehingga ratusan pemeriksaan bersamaan hanya memakai sedikit memori. Rust juga memeriksa `Send` dan `Sync` saat kompilasi, dan `Result` memaksa setiap kegagalan (timeout, DNS, koneksi ditolak, 5xx) ditangani. Pada benchmark, menaikkan batas concurrency ke 100 justru lebih lambat daripada 50 karena koneksi internet menjadi hambatan, itulah sebabnya batas ini dapat diatur.

Pantau hanya endpoint milik sendiri. `--interval` yang pendek terhadap situs milik orang lain menimbulkan beban yang tidak diminta.

## Konteks

Proyek pribadi, latihan concurrency di Rust.
