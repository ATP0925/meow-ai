use crate::shell::{has_root, run_direct, run_shell_command};
use serde::Serialize;
use std::fs;

#[derive(Debug, Clone, Serialize)]
pub struct DeviceStatusSnapshot {
    pub model: Option<String>,
    pub android_version: Option<String>,
    pub abi: Option<String>,
    pub battery_level: Option<u8>,
    pub battery_temp_c: Option<f64>,
    pub mem_total_mb: Option<u64>,
    pub mem_available_mb: Option<u64>,
    pub root_available: bool,
    pub termux_present: bool,
    pub storage_summary: Option<String>,
}

pub fn collect_device_status() -> DeviceStatusSnapshot {
    let model = getprop("ro.product.model");
    let android_version = getprop("ro.build.version.release");
    let abi = getprop("ro.product.cpu.abi");
    let (battery_level, battery_temp_c) = parse_battery_dumpsys();
    let (mem_total_mb, mem_available_mb) = read_meminfo();
    let storage_summary = run_direct("df", &["-h", "/data"], 3_000)
        .ok()
        .and_then(|o| o.stdout.lines().nth(1).map(|l| l.trim().to_string()));
    let termux_present = std::path::Path::new("/data/data/com.termux").exists();

    DeviceStatusSnapshot {
        model,
        android_version,
        abi,
        battery_level,
        battery_temp_c,
        mem_total_mb,
        mem_available_mb,
        root_available: has_root(),
        termux_present,
        storage_summary,
    }
}

fn getprop(prop: &str) -> Option<String> {
    run_direct("getprop", &[prop], 2_000)
        .ok()
        .filter(|o| o.ok())
        .map(|o| o.stdout.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_battery_dumpsys() -> (Option<u8>, Option<f64>) {
    let Ok(out) = run_direct("dumpsys", &["battery"], 3_000) else {
        return (None, None);
    };
    let mut level = None;
    let mut temp_c = None;
    for line in out.stdout.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("level:") {
            level = v.trim().parse::<u8>().ok();
        } else if let Some(v) = t.strip_prefix("temperature:") {
            temp_c = v.trim().parse::<f64>().ok().map(|raw| raw / 10.0);
        }
    }
    (level, temp_c)
}

fn read_meminfo() -> (Option<u64>, Option<u64>) {
    let Ok(text) = fs::read_to_string("/proc/meminfo") else {
        return (None, None);
    };
    let mut total_kb = None;
    let mut avail_kb = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        }
    }
    (total_kb.map(|k| k / 1024), avail_kb.map(|k| k / 1024))
}

pub fn set_wifi(enabled: bool) -> Result<String, String> {
    let arg = if enabled { "enable" } else { "disable" };
    let out = run_shell_command(&format!("svc wifi {arg}"), true, 5_000)?;
    if out.ok() {
        Ok(format!("Wi-Fi {}d (root={}).", arg, out.used_root))
    } else {
        Err(format!("svc wifi {arg} failed: {}", out.combined()))
    }
}

pub fn set_bluetooth(enabled: bool) -> Result<String, String> {
    let arg = if enabled { "enable" } else { "disable" };
    let out = run_shell_command(&format!("svc bluetooth {arg}"), true, 5_000)?;
    if out.ok() {
        Ok(format!("Bluetooth {}d (root={}).", arg, out.used_root))
    } else {
        Err(format!("svc bluetooth {arg} failed: {}", out.combined()))
    }
}

pub fn set_brightness(percent: u8) -> Result<String, String> {
    let clamped = percent.min(100);
    let value = ((clamped as u32) * 255) / 100;
    let out = run_shell_command(
        &format!("settings put system screen_brightness {value}"),
        true,
        5_000,
    )?;
    if out.ok() {
        Ok(format!("Brightness set to {clamped}% (raw={value}/255)."))
    } else {
        Err(format!("Failed setting brightness: {}", out.combined()))
    }
}

pub fn set_volume(
    level: Option<u8>,
    delta: Option<i8>,
    mute: Option<bool>,
) -> Result<String, String> {
    let target = if mute == Some(true) {
        0
    } else if let Some(lvl) = level {
        ((lvl.min(100) as u32) * 15) / 100
    } else if let Some(d) = delta {
        let step = if d >= 0 { 2 } else { -2 };
        let cur = read_music_volume().unwrap_or(7) as i32;
        (cur + step).clamp(0, 15) as u32
    } else {
        return Err("No volume level or delta provided.".into());
    };

    // Android 9 uses `media volume --stream 3 --set <n>`. Fallback message stays honest if denied.
    let cmd = format!("media volume --show --stream 3 --set {target}");
    let out = run_shell_command(&cmd, true, 5_000)?;
    if out.ok() {
        Ok(format!(
            "Media volume set to {target}/15 (root={}).",
            out.used_root
        ))
    } else {
        Err(format!("Volume command failed: {}", out.combined()))
    }
}

fn read_music_volume() -> Option<u32> {
    let out = run_direct(
        "settings",
        &["get", "system", "volume_music_speaker"],
        2_000,
    )
    .ok()?;
    out.stdout.trim().parse::<u32>().ok()
}

pub fn set_torch(enabled: bool) -> Result<String, String> {
    // Check Termux:API first (cleanest on Android 9 without camera HAL hacks).
    let val = if enabled { "on" } else { "off" };
    let termux_bin = "/data/data/com.termux/files/usr/bin/termux-torch";
    if std::path::Path::new(termux_bin).exists() {
        let out = run_direct(termux_bin, &[val], 4_000)?;
        if out.ok() {
            return Ok(format!("Torch turned {val} via termux-torch."));
        }
    }
    // Root sysfs fallback varies by Samsung Exynos board — report honestly if unavailable.
    let sysfs_paths = [
        "/sys/class/camera/flash/rear_flash",
        "/sys/devices/virtual/camera/flash/rear_flash",
    ];
    let num = if enabled { "1" } else { "0" };
    if has_root() {
        for p in sysfs_paths {
            let cmd = format!("test -e {p} && echo {num} > {p}");
            if let Ok(o) = run_shell_command(&cmd, true, 3_000) {
                if o.ok() {
                    return Ok(format!("Torch turned {val} via root sysfs ({p})."));
                }
            }
        }
    }
    Err(
        "Torch requires either Termux:API (`termux-torch`) or Magisk root access to flash sysfs."
            .into(),
    )
}
