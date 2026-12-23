# Meow AI — Official Product Concept & Architecture Blueprint

**Status:** Concept Locked (2026-12-23)  
**Repository:** `ATP0925/meow-ai` (Private, `main`)  
**Target Device:** Rooted Samsung Galaxy J7 Pro (`SM-J730GM` / `j7y17lte`, Android 9 / API 28, `armeabi-v7a` userspace, Magisk + Termux)  
**Core Language:** **Rust** (`armv7-linux-androideabi` for on-device binary)

---

## 1. One-Line Concept

> **Meow AI** is a **voice-first, TASK-first, local-first, ultra-fast Android AI** with **full device & internet access** on the user's rooted Galaxy J7 Pro — built in **Rust** to get real jobs done in milliseconds instead of chatting slowly.

---

## 2. The 5 Core Pillars

| Pillar | What It Means for Meow AI | How It Beats BroAI |
| --- | --- | --- |
| **Voice-First ("Bolke Chalao")** | Natural Hindi / Hinglish / Marathi / English voice commands (plus quick text input). Short, direct spoken replies — zero robotic essays. | No bloated UI clutter; supports Android 9 / 32-bit `armv7` instead of `arm64-v8a` + Android 12+ lock-in. |
| **TASK-First (Action > Chat)** | Every request is treated as a **task** with a verifiable outcome: `DONE` / `STARTED` / `FAILED` / `NEEDS_INFO`. No fake "done!" excuses. | Zero trading/Paper-Lab/unrelated scope sprawl inside the core assistant. |
| **Local-First ("Local-Pehle")** | Fast local deterministic router runs first (`0` network, `0` LLM wait). Only falls back to LAN/PC LLM or fast cloud API when understanding/planning truly needs an LLM. | Avoids forcing hot, slow CPU-only 3B models onto the phone when instant local rules or LAN/cloud are better. |
| **FAST ACTIONS** | Tiny native **Rust** daemon/CLI (`<20 MB` RAM target, millisecond dispatch) executing Android intents, root shell, Linux tools, and HTTP directly. | Replaces BroAI's 30k-line Kotlin monolith and heavy `24.9 MB` arm64-only libraries. |
| **Full Device & Internet Access** | Leverages rooted phone (`su` / Magisk) + Termux/Linux + Android system APIs + full internet (search, fetch, APIs, downloads, automation) directly under user ownership. | Eliminates Shizuku manual re-pairing and non-root Accessibility unbind friction (`Vivo S4` problem). |

---

## 3. Lean Execution Flow (Observe → Route → Act → Verify)

```text
Voice / Text Input
      │
      ▼
[1. Fast Local Command Router — Rust, 0 LLM, ms latency]
      │  (matches: apps, calls/SMS, volume/brightness/Wi-Fi/torch,
      │   alarms, media, files, battery/RAM/temp, quick Linux cmds)
      ├── Match? ──► Execute directly via Root/Android/Linux ──► Verify ──► Short reply
      │
      ▼ (complex / ambiguous / multi-step / web research)
[2. AI Brain Router — Local-First]
      ├── Tier 1: Local / LAN / PC Model (if reachable & fast)
      └── Tier 2: Fast Cloud LLM API (streaming + tool calling)
      │
      ▼
[3. Action Executor — Rust Engine, Full Device + Internet Access]
      ├── Android Intents / Content Providers (`am`, `pm`, `cmd`, `settings`)
      ├── Root Shell (`su -c ...`) & Linux Tools (Termux)
      ├── Screen Automation (`input tap/swipe/text`, `uiautomator`, `screencap` + vision)
      └── Internet Engine (HTTP/REST APIs, web search/fetch, downloads)
      │
      ▼
[4. Honest Outcome Verifier]
      └── Confirm real state (process/window/file/HTTP status)
          Report: DONE | STARTED | FAILED (reason) | NEEDS_INFO
```

---

## 4. Full Access + Smart Anti-Brick Rules

Meow AI runs with **full device and internet access** and **no annoying popups** on routine tasks (apps, settings, web search, downloads, automation, Linux commands, files, calls/messages when asked).

Only **catastrophic / irreversible** guardrails stay hardcoded in Rust (so an LLM typo can never destroy the phone or leak secrets):
1. **Never brick the OS:** Refuse commands wiping `/efs`, `/boot`, `/system`, `/vendor`, bootloader, or `rm -rf /`.
2. **Never leak secrets:** API keys/tokens stay in protected local storage (not git, not logs, not `HANDOFF.md`).
3. **Never bypass third-party anti-bot/CAPTCHAs** or external access controls.
4. **Honest reporting:** Never claim a task succeeded unless the real output/state confirms it.

---

## 5. Planned Clean Architecture (Small, Modular Rust Workspace)

Keep every file small, focused, and testable from Day 1 — **no 1,000-line monoliths** and **single clean `main` branch** with working CI:

```text
meow-ai/
├── AGENTS.md                 # Standing rules for every AI agent
├── HANDOFF.md                # Full chronological chat + per-response action log
├── docs/
│   ├── broai-analysis.md     # Lessons learned from ATP0925/BroAI
│   └── MEOW_AI_CONCEPT.md    # This locked product concept & architecture
└── crates/                   # (Planned — create in next phase)
    ├── meow-core/            # Task model, honest outcomes, router, safety guard
    ├── meow-android/         # Root/shell/intent/input/screencap device bridge
    ├── meow-net/             # Fast HTTP, web search/fetch, LLM client (LAN/Cloud)
    ├── meow-voice/           # STT/TTS bridge (lightweight, Hinglish/Marathi/English)
    └── meow-cli/             # Tiny `armv7-linux-androideabi` daemon & CLI entrypoint
```

*(Note: A thin Android trigger app/overlay/widget can later wrap `meow-cli` daemon over local IPC if needed for mic/button/accessibility UX, keeping the brain & engine 100% lean Rust.)*

---

## 6. Build Strategy & Immediate Next Steps

1. **Inspect J7 Pro Hardware & Root Readiness:** Check real RAM, free storage, CPU cores, battery health, Termux packages, and confirm Magisk root grant for `Shell` (`su -c id`).
2. **Set Up Rust Cross-Compile Pipeline:** Install `rustup` + `armv7-linux-androideabi` target on Windows host and configure linker using existing `C:\Program Files (x86)\Android\AndroidNDK` (or test native builds inside Termux if preferred).
3. **Build MVP v0.1 (`meow-core` + `meow-android` + `meow-cli`):**
   - Tier-0 ultra-fast local command router (app open, torch, volume/brightness, device status, shell/Linux).
   - Honest outcome verifier (`DONE` / `STARTED` / `FAILED` / `NEEDS_INFO`).
   - Deploy binary directly to Galaxy J7 Pro and benchmark real latency + RAM.
4. **Add Internet + AI Brain (`meow-net`) & Tool Calling:** Fast web search/fetch + LAN/Cloud LLM fallback for complex multi-step tasks.
5. **Add Voice Loop (`meow-voice`) & Thin Android Trigger UI:** Natural Hindi/Hinglish/Marathi/English voice-in → fast action → short voice-out.
6. **Keep CI Green:** Single `main` branch, unit tests + cross-compile check on every push.
