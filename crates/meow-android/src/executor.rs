use crate::apps::{list_packages, resolve_package};
use crate::device::{
    collect_device_status, set_bluetooth, set_brightness, set_torch, set_volume, set_wifi,
};
use crate::shell::{escape_android_input_text, run_direct, run_shell_command};
use meow_core::{redact_secrets, validate_url, TaskIntent, TaskResult};
use std::time::Instant;

/// Executes device/Android intents and returns strictly honest outcomes (`Done` vs `Started` vs `Failed`).
pub fn execute_android_intent(intent: &TaskIntent) -> TaskResult {
    let start = Instant::now();
    let elapsed = || start.elapsed().as_millis() as u64;

    match intent {
        TaskIntent::DeviceStatus => {
            let snap = collect_device_status();
            let summary = format!(
                "{} (Android {}, {}) | Battery: {}% ({}°C) | RAM: {}/{} MB avail | Root: {} | Termux: {}",
                snap.model.as_deref().unwrap_or("host"),
                snap.android_version.as_deref().unwrap_or("?"),
                snap.abi.as_deref().unwrap_or(std::env::consts::ARCH),
                snap.battery_level.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
                snap.battery_temp_c.map(|v| format!("{v:.1}")).unwrap_or_else(|| "?".into()),
                snap.mem_available_mb.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
                snap.mem_total_mb.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
                if snap.root_available { "YES" } else { "NO" },
                if snap.termux_present { "YES" } else { "NO" },
            );
            let data = serde_json::to_value(&snap).ok();
            let mut res = TaskResult::done("device_status", summary, elapsed());
            if let Some(d) = data {
                res = res.with_data(d);
            }
            res
        }
        TaskIntent::ListApps { filter } => match list_packages(filter.as_deref()) {
            Ok(pkgs) => TaskResult::done(
                "list_apps",
                format!("Found {} installed package(s).", pkgs.len()),
                elapsed(),
            )
            .with_data(serde_json::json!({ "packages": pkgs })),
            Err(e) => TaskResult::failed("list_apps", e, elapsed()),
        },
        TaskIntent::OpenApp { query } => {
            let installed = list_packages(None).unwrap_or_default();
            let Some(pkg) = resolve_package(query, &installed) else {
                return TaskResult::needs_info(
                    "open_app",
                    format!("No installed app matched '{query}'."),
                    elapsed(),
                );
            };
            match run_direct(
                "monkey",
                &["-p", &pkg, "-c", "android.intent.category.LAUNCHER", "1"],
                6_000,
            ) {
                Ok(out) if out.ok() => TaskResult::started(
                    "open_app",
                    format!("Launch requested for {pkg} (foreground not independently verified)."),
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("open_app", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("open_app", e, elapsed()),
            }
        }
        TaskIntent::OpenUrl { url } => {
            let valid = match validate_url(url) {
                Ok(u) => u,
                Err(e) => return TaskResult::failed("open_url", e, elapsed()),
            };
            match run_direct(
                "am",
                &["start", "-a", "android.intent.action.VIEW", "-d", &valid],
                6_000,
            ) {
                Ok(out) if out.ok() => TaskResult::started(
                    "open_url",
                    format!("Open URL intent dispatched for {valid}."),
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("open_url", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("open_url", e, elapsed()),
            }
        }
        TaskIntent::Call { target } => {
            let cleaned: String = target
                .chars()
                .filter(|c| c.is_ascii_digit() || *c == '+')
                .collect();
            if cleaned.len() < 3 {
                return TaskResult::needs_info(
                    "call",
                    format!("Provide a phone number to dial (contact lookup not wired yet): '{target}'."),
                    elapsed(),
                );
            }
            let tel_uri = format!("tel:{cleaned}");
            match run_direct(
                "am",
                &["start", "-a", "android.intent.action.CALL", "-d", &tel_uri],
                6_000,
            ) {
                Ok(out) if out.ok() => TaskResult::started(
                    "call",
                    format!("Call request dispatched for {cleaned} (connection not independently verified)."),
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("call", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("call", e, elapsed()),
            }
        }
        TaskIntent::Sms { target, body } => {
            let cleaned: String = target
                .chars()
                .filter(|c| c.is_ascii_digit() || *c == '+')
                .collect();
            if cleaned.len() < 3 {
                return TaskResult::needs_info(
                    "sms",
                    format!("Provide a phone number for SMS: '{target}'."),
                    elapsed(),
                );
            }
            let uri = format!("smsto:{cleaned}");
            let mut args = vec!["start", "-a", "android.intent.action.SENDTO", "-d", &uri];
            let body_owned = body.clone().unwrap_or_default();
            if !body_owned.is_empty() {
                args.push("--es");
                args.push("sms_body");
                args.push(&body_owned);
            }
            match run_direct("am", &args, 6_000) {
                Ok(out) if out.ok() => TaskResult::started(
                    "sms",
                    format!("SMS draft opened for {cleaned} (not sent automatically)."),
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("sms", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("sms", e, elapsed()),
            }
        }
        TaskIntent::SetWifi { enabled } => match set_wifi(*enabled) {
            Ok(msg) => TaskResult::done("set_wifi", msg, elapsed()),
            Err(e) => TaskResult::failed("set_wifi", e, elapsed()),
        },
        TaskIntent::SetBluetooth { enabled } => match set_bluetooth(*enabled) {
            Ok(msg) => TaskResult::done("set_bluetooth", msg, elapsed()),
            Err(e) => TaskResult::failed("set_bluetooth", e, elapsed()),
        },
        TaskIntent::SetTorch { enabled } => match set_torch(*enabled) {
            Ok(msg) => TaskResult::done("set_torch", msg, elapsed()),
            Err(e) => TaskResult::failed("set_torch", e, elapsed()),
        },
        TaskIntent::SetVolume { level, delta, mute } => match set_volume(*level, *delta, *mute) {
            Ok(msg) => TaskResult::done("set_volume", msg, elapsed()),
            Err(e) => TaskResult::failed("set_volume", e, elapsed()),
        },
        TaskIntent::SetBrightness { level } => match set_brightness(*level) {
            Ok(msg) => TaskResult::done("set_brightness", msg, elapsed()),
            Err(e) => TaskResult::failed("set_brightness", e, elapsed()),
        },
        TaskIntent::SetAlarm { hour, minute, label } => {
            let h = hour.to_string();
            let m = minute.to_string();
            let lbl = label.as_deref().unwrap_or("Meow Alarm");
            match run_direct(
                "am",
                &[
                    "start",
                    "-a",
                    "android.intent.action.SET_ALARM",
                    "--ei",
                    "android.intent.extra.alarm.HOUR",
                    &h,
                    "--ei",
                    "android.intent.extra.alarm.MINUTES",
                    &m,
                    "--es",
                    "android.intent.extra.alarm.MESSAGE",
                    lbl,
                    "--ez",
                    "android.intent.extra.alarm.SKIP_UI",
                    "true",
                ],
                6_000,
            ) {
                Ok(out) if out.ok() => TaskResult::started(
                    "set_alarm",
                    format!("Alarm request dispatched for {:02}:{:02} ({lbl}).", hour, minute),
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("set_alarm", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("set_alarm", e, elapsed()),
            }
        }
        TaskIntent::SetTimer { seconds, label } => {
            let len = seconds.to_string();
            let lbl = label.as_deref().unwrap_or("Meow Timer");
            match run_direct(
                "am",
                &[
                    "start",
                    "-a",
                    "android.intent.action.SET_TIMER",
                    "--ei",
                    "android.intent.extra.alarm.LENGTH",
                    &len,
                    "--es",
                    "android.intent.extra.alarm.MESSAGE",
                    lbl,
                    "--ez",
                    "android.intent.extra.alarm.SKIP_UI",
                    "true",
                ],
                6_000,
            ) {
                Ok(out) if out.ok() => TaskResult::started(
                    "set_timer",
                    format!("Timer request dispatched for {seconds}s ({lbl})."),
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("set_timer", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("set_timer", e, elapsed()),
            }
        }
        TaskIntent::KeyEvent { key } => match run_direct("input", &["keyevent", key], 4_000) {
            Ok(out) if out.ok() => TaskResult::done("key_event", format!("Sent {key}."), elapsed()),
            Ok(out) => TaskResult::failed("key_event", out.combined(), elapsed()),
            Err(e) => TaskResult::failed("key_event", e, elapsed()),
        },
        TaskIntent::Tap { x, y } => {
            let xs = x.to_string();
            let ys = y.to_string();
            match run_direct("input", &["tap", &xs, &ys], 4_000) {
                Ok(out) if out.ok() => TaskResult::done("tap", format!("Tapped ({x}, {y})."), elapsed()),
                Ok(out) => TaskResult::failed("tap", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("tap", e, elapsed()),
            }
        }
        TaskIntent::Swipe { x1, y1, x2, y2, duration_ms } => {
            let a = x1.to_string();
            let b = y1.to_string();
            let c = x2.to_string();
            let d = y2.to_string();
            let ms = duration_ms.to_string();
            match run_direct("input", &["swipe", &a, &b, &c, &d, &ms], 5_000) {
                Ok(out) if out.ok() => TaskResult::done(
                    "swipe",
                    format!("Swiped ({x1},{y1}) -> ({x2},{y2}) in {duration_ms}ms."),
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("swipe", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("swipe", e, elapsed()),
            }
        }
        TaskIntent::TypeText { text } => {
            let escaped = escape_android_input_text(text);
            match run_direct("input", &["text", &escaped], 4_000) {
                Ok(out) if out.ok() => TaskResult::done(
                    "type_text",
                    "Typed text into focused field.",
                    elapsed(),
                ),
                Ok(out) => TaskResult::failed("type_text", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("type_text", e, elapsed()),
            }
        }
        TaskIntent::Screenshot { path } => {
            let dest = path.as_deref().unwrap_or("/sdcard/Download/meow_screen.png");
            match run_direct("screencap", &["-p", dest], 8_000) {
                Ok(out) if out.ok() && std::path::Path::new(dest).exists() => {
                    let size = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
                    TaskResult::done(
                        "screenshot",
                        format!("Saved screenshot to {dest} ({size} bytes)."),
                        elapsed(),
                    )
                }
                Ok(out) => TaskResult::failed("screenshot", out.combined(), elapsed()),
                Err(e) => TaskResult::failed("screenshot", e, elapsed()),
            }
        }
        TaskIntent::Shell { command } => match run_shell_command(command, true, 15_000) {
            Ok(out) if out.ok() => {
                let text = redact_secrets(&out.combined());
                TaskResult::done(
                    "shell",
                    if text.is_empty() {
                        format!("Command succeeded (exit 0, root={}).", out.used_root)
                    } else {
                        text
                    },
                    elapsed(),
                )
                .with_data(serde_json::json!({
                    "exit_code": out.exit_code,
                    "used_root": out.used_root,
                }))
            }
            Ok(out) => TaskResult::failed(
                "shell",
                format!("Exit {}: {}", out.exit_code, redact_secrets(&out.combined())),
                elapsed(),
            ),
            Err(e) => TaskResult::failed("shell", e, elapsed()),
        },
        TaskIntent::Negated { original } => TaskResult::done(
            "negated",
            format!("Understood negation — skipped action for: '{original}'."),
            elapsed(),
        ),
        TaskIntent::Help => TaskResult::done(
            "help",
            "Commands: battery/status | apps | <app> kholo | open <url> | wifi on/off | bluetooth on/off | torch on/off | volume <0-100> | brightness <0-100> | timer <N min/sec> | alarm <HH:MM> | call <num> | sms <num> <text> | home/back/recents | tap <x> <y> | swipe <x1 y1 x2 y2> | type <text> | screenshot | shell <cmd> | search <q> | fetch <url> | <any AI prompt>",
            elapsed(),
        ),
        _ => TaskResult::failed(
            intent.action_name(),
            "Intent must be dispatched by meow-net.",
            elapsed(),
        ),
    }
}
