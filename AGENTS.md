# AGENTS.md — Meow AI (`ATP0925/meow-ai`)

Instructions for every AI coding agent working in this repository.

## Project Concept (Locked)
- **Meow AI:** Voice-first (`"bolke phone chalane wala"`), **TASK-first**, **local-first**, **fast actions** Android AI with **full device & internet access** on the rooted Galaxy J7 Pro (`SM-J730GM`, Android 9, `armeabi-v7a`).
- Full concept blueprint: [`docs/MEOW_AI_CONCEPT.md`](./docs/MEOW_AI_CONCEPT.md). Keep core modular in Rust, single clean `main` branch, no scope creep, and keep hard anti-brick + secret-redaction guards.

## Standing Workflow Rules
1. **GitHub Sync After Every Task:**
   - After completing **every** task, commit and push all project changes (code, docs, configs, and `HANDOFF.md`) to `https://github.com/ATP0925/meow-ai` (`main` branch, **Private**).
   - Never commit secrets, API keys, tokens, `.env` files, or private keys. Redact sensitive values before writing to `HANDOFF.md`.
2. **Update `HANDOFF.md` Every Turn:**
   - Read `HANDOFF.md` at the start of any session to recover context.
   - After every task, append a chronological entry containing:
     - Timestamp
     - User prompt
     - Assistant response summary / text
     - Exact actions performed for that response (files created/edited, commands run, test/verification results, errors/fixes, decisions)
   - Keep Environment, Device Info, Current Status, and Next Steps accurate.
3. **Prefer Rust:**
   - Write implementation code in **Rust** wherever appropriate/needed.
   - Target **`armv7-linux-androideabi`** for binaries running on the connected Galaxy J7 Pro (Android 9 userspace is 32-bit `armeabi-v7a` even though the kernel is `armv8l`).
4. **Rooted Android Phone (`SM-J730GM` / `j7y17lte`) — Standing Permission:**
   - The user grants standing permission across chats to test builds, use Linux (Termux / shell / root environment), and make needed changes on the connected rooted Galaxy J7 Pro.
   - Back up critical files before any risky/irreversible system partition modification.
   - Windows ADB path (not on default `PATH`): `C:\Program Files (x86)\Android\android-sdk\platform-tools\adb.exe`
   - Windows NDK path: `C:\Program Files (x86)\Android\AndroidNDK`
   - Root manager: Magisk (`com.topjohnwu.magisk`, `/sbin/su`). Note: if `adb shell "su -c id"` returns `Permission denied`, grant Superuser permission to Shell in Magisk Manager.
   - Linux environment package installed: Termux (`com.termux`, `/data/data/com.termux`).
5. **Simple Conclusion at End of Every Response:**
   - End every response with a concise, plain-language **`Conclusion`** summarizing the main takeaway and next step.
