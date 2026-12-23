# Meow AI

> Voice-first, **TASK-first**, **local-first**, ultra-fast Android AI engine with full device & internet access — written in **Rust** for the rooted Samsung Galaxy J7 Pro (`SM-J730GM`, Android 9, `armeabi-v7a`).

## Verified v0.1.0 Benchmarks (Galaxy J7 Pro — `SM-J730GM`, Android 9, `armeabi-v7a`)

| Metric | Measured Value |
| --- | --- |
| **Release binary (`armv7-linux-androideabi`, LTO + strip)** | **`385,896` bytes (`0.37 MB`)** |
| **Running server RAM (`meow serve`)** | **`2,036 kB` VmRSS (~2.0 MB)** / `5,044 kB` VmSize |
| **`doctor` / negation guard / anti-brick guard** | **`0 ms`** |
| **`shell uname -a`** | **`47 ms`** |
| **`list apps youtube`** | **`77 ms`** |
| **`status --json` (battery, temp, RAM, storage, ABI, root, Termux)** | **`116–178 ms`** |
| **`fetch http://example.com` (pure-Rust TCP HTTP/1.1 + chunked)** | **`1,173 ms` (`HTTP 200`)** |
| **Host unit tests (`cargo test --workspace`)** | **`11 / 11` passed (`0` warnings in `clippy -D warnings`)** |

*(Full concept blueprint: [`docs/MEOW_AI_CONCEPT.md`](./docs/MEOW_AI_CONCEPT.md) | Lessons from BroAI: [`docs/broai-analysis.md`](./docs/broai-analysis.md) | Full AI handoff log: [`HANDOFF.md`](./HANDOFF.md))*

## Workspace Layout

```text
crates/
├── meow-core/      # TaskStatus/TaskResult, anti-brick + secret redaction, TaskIntent, Tier-0 Hinglish/English router
├── meow-android/   # Shell/root runner, app alias resolver, device status/controls, honest Android executor
├── meow-net/       # Pure-Rust HTTP/1.1 (with chunked decode), argv-safe curl HTTPS, web search, LAN/Cloud LLM router
├── meow-voice/     # Termux:API STT/TTS bridge
└── meow-cli/       # Fast CLI + loopback-only JSON HTTP server (`127.0.0.1`, optional `MEOW_TOKEN`)
scripts/
└── build-android-armv7.ps1  # Windows cross-compile (NDK r27c, API 28) + optional ADB deploy
```

## Quick Start

### 1. Build, Test & Lint (Host)
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### 2. Cross-Compile & Deploy to Galaxy J7 Pro (Windows + NDK `r27c`)
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build-android-armv7.ps1 -Deploy
```

### 3. Run on Device
```bash
/data/local/tmp/meow doctor
/data/local/tmp/meow status --json
/data/local/tmp/meow run "YouTube mat kholo"
/data/local/tmp/meow run "wifi off"
/data/local/tmp/meow run "shell uname -a"
/data/local/tmp/meow run "fetch http://example.com"
MEOW_TOKEN=change-me /data/local/tmp/meow serve 8787
```

### Optional Environment Variables (Zero Hardcoded Secrets)
- `MEOW_LOCAL_LLM_URL` — LAN/local OpenAI-compatible endpoint (Tier 1, tried before cloud)
- `MEOW_LOCAL_LLM_MODEL` — model name for local endpoint
- `MEOW_CLOUD_API_KEY` — cloud API key (Tier 2 fallback)
- `MEOW_CLOUD_URL` — defaults to OpenAI chat completions URL
- `MEOW_CLOUD_MODEL` — defaults to `gpt-4o-mini`
- `MEOW_TOKEN` — bearer token required by `meow serve`

## Current Device Prerequisites (Optional Enhancements)
- **Root via ADB:** Grant Superuser permission to `Shell` in Magisk Manager (currently `su -c id` returns `Permission denied`).
- **HTTPS (`curl`) & Voice (`STT`/`TTS`):** Install `curl` and `termux-api` inside Termux (plus Termux:API app) for HTTPS fetching/search and voice commands.
- **Anti-Brick Guard:** Routine tasks execute directly without popups; catastrophic commands (`rm -rf /`, `/efs`, `/boot`, `/system`, `/vendor`, `dd of=/dev/block`, `mkfs`, fork bombs, factory wipe) stay hard-blocked.
