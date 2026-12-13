**English** | [Bahasa Indonesia](README.id.md)

# url-checker

url-checker is a command-line tool written in Rust that checks whether many URLs are UP or DOWN, all at once. It runs the checks in parallel on the Tokio async runtime, so a list of hundreds of URLs finishes in seconds instead of minutes. It ships as a single binary (about 5 MB) with no extra runtime, and uses `rustls` so OpenSSL is not needed.

It is a personal project, built from scratch as a concurrency exercise in Rust: `tokio::spawn` with a `Semaphore`, ownership between tasks, explicit error handling, serde, and modules.

In one benchmark run (141 URLs, HEAD method, 50 concurrent requests, home connection), the parallel check took 6.5 seconds and the sequential check (`--sequential`) took 104.8 seconds, with almost the same result (126 UP and 15 DOWN versus 125 UP and 16 DOWN). Absolute numbers depend on the network.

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

## Screenshots

<p align="center">
  <img src="docs/screenshots/url-checker-1.webp" width="100%" alt="url-checker" />
</p>
<p align="center">
  <img src="docs/screenshots/url-checker-2.webp" width="49%" alt="url-checker" />
  <img src="docs/screenshots/url-checker-3.webp" width="49%" alt="url-checker" />
</p>

## Features

- Parallel checks with a limit on concurrent requests (`Semaphore`).
- Real-time progress bar and a colored result table (URL, Status, Code, Time, Retry).
- Timeout and automatic retry with backoff on timeouts, connection errors, and 5xx responses.
- HTTP methods GET, HEAD, and POST.
- Sorting (`down`, `input`, `time`, `code`, `url`) and an `--only-down` filter.
- Export to JSON and CSV with timestamped file names.
- Interval mode: repeat the check every N seconds and stop cleanly with Ctrl+C.
- Terminal alert when an endpoint is DOWN.
- Optional history log in JSONL (one line per round) to follow trends.
- Configuration from `config.toml`. Priority: CLI flag, then `config.toml`, then built-in default.

## Tech stack

- Rust, edition 2024.
- `tokio` (async runtime, `JoinSet`, `Semaphore`, `time::interval`, `signal::ctrl_c`).
- `reqwest` with `rustls` and `http2` (HTTP client).
- `clap` (CLI), `indicatif` (progress bar), `comfy-table` (table), `owo-colors` (terminal colors).
- `serde`, `serde_json`, `csv`, `toml`, `chrono`.

## Project structure

| File | Content |
|---|---|
| `src/main.rs` | Entry point, CLI (clap), concurrency orchestration, table and summary |
| `src/config.rs` | Reads and parses `config.toml` |
| `src/export.rs` | Report type and JSON/CSV export |
| `src/history.rs` | JSONL history log |
| `src/notify.rs` | Terminal alert for DOWN endpoints |
| `urls.txt` | Small sample list (15 URLs) |
| `urls-bench.txt` | Benchmark list (141 URLs) |

## Getting started

Prerequisites: Rust 1.85 or newer (edition 2024) with `cargo`, a C linker for your platform (on Windows, Visual Studio Build Tools with the C++ workload; on Debian/Ubuntu, `build-essential`; on macOS, `xcode-select --install`), and Git.

```bash
git clone https://github.com/dimxdev/url-checker.git
cd url-checker

cargo build --release          # target/release/url-checker
cargo run -- --file urls.txt   # run during development
cargo install --path .         # optional: install as a global command
cargo test                     # 2 unit tests (JSON/CSV round trip)
```

The input file has one URL per line; lines starting with `#` are comments.

### Options

| Flag | Default | Description |
|---|---|---|
| `-f, --file <PATH>` | `urls.txt` | URL list file |
| `--config <PATH>` | `config.toml` | Configuration file (optional) |
| `-c, --concurrent <N>` | `50` | Maximum simultaneous requests |
| `-t, --timeout <SECONDS>` | `10` | Timeout per request |
| `-r, --retries <N>` | `2` | Maximum retries on failure |
| `-m, --method <get\|head\|post>` | `get` | HTTP method (HEAD is the fastest) |
| `-s, --sort <down\|input\|time\|code\|url>` | `down` | Row order |
| `--only-down` | off | Show only DOWN rows |
| `-e, --export <json,csv>` | none | Export results (one or both) |
| `--out-dir <FOLDER>` | `.` | Folder for export files |
| `-i, --interval <SECONDS>` | none | Repeat the check (Ctrl+C to stop) |
| `--history` | off | Log each round to `history/log_<date>.jsonl` |
| `--no-notify` | off | Hide the DOWN alert block |
| `--sequential` | off | One by one, for comparison |

### Examples

```bash
url-checker -f urls.txt -m head
url-checker -f urls.txt --export json,csv --out-dir results
url-checker -f endpoints.txt -i 300 --history
url-checker -f urls-bench.txt -m head --sequential   # compare with the next line
url-checker -f urls-bench.txt -m head
```

### config.toml

All keys are optional.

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

## Why this suits concurrency

The task is I/O-bound: almost all the time is spent waiting for the network. Sequentially, total time is the sum of all waits; in parallel, it is close to the slowest request. Each request is an async task, not an OS thread, so hundreds of simultaneous checks cost little memory. Rust also checks `Send` and `Sync` at compile time, and `Result` forces every failure (timeout, DNS, refused connection, 5xx) to be handled. In the benchmark, raising the concurrency limit to 100 was slower than 50, because the internet connection became the bottleneck, which is why the limit is configurable.

Please monitor only endpoints you own. A short `--interval` against other people's sites puts an unrequested load on them.

## Context

Personal project, a Rust concurrency exercise.
