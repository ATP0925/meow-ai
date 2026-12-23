use crate::intent::TaskIntent;

const NEGATION_MARKERS: &[&str] = &[
    "mat ",
    "mat",
    "nahi",
    "na ",
    "don't",
    "dont",
    "do not",
    "stop ",
    "cancel ",
    "band mat",
    "मत ",
    "नहीं",
    "नको",
];

/// Fast Tier-0 deterministic router supporting English, Hinglish, Hindi, and Marathi basics.
/// Runs with zero LLM calls in microseconds; complex requests route to `TaskIntent::LlmQuery`.
pub fn route_input(raw: &str) -> TaskIntent {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return TaskIntent::Help;
    }

    let lower = trimmed.to_ascii_lowercase();

    // Explicit prefixes for power users / CLI / scripts (case-insensitive).
    if let Some(cmd) = strip_prefix_ci(trimmed, "shell ")
        .or_else(|| strip_prefix_ci(trimmed, "sh "))
        .or_else(|| strip_prefix_ci(trimmed, "cmd "))
        .or_else(|| trimmed.strip_prefix('$'))
    {
        return TaskIntent::Shell {
            command: cmd.trim().to_string(),
        };
    }

    if let Some(url) = strip_prefix_ci(trimmed, "fetch ") {
        return TaskIntent::WebFetch {
            url: url.trim().to_string(),
        };
    }

    if let Some(q) = strip_prefix_ci(trimmed, "search ")
        .or_else(|| strip_prefix_ci(trimmed, "google "))
        .or_else(|| strip_prefix_ci(trimmed, "dhundo "))
    {
        return TaskIntent::WebSearch {
            query: q.trim().to_string(),
        };
    }

    // Help.
    if matches!(lower.as_str(), "help" | "madad" | "?" | "commands") {
        return TaskIntent::Help;
    }

    // Negation safety check (lesson from BroAI VC3: "YouTube मत खोलो" must never open YouTube!).
    let orig_lower = trimmed.to_lowercase();
    if NEGATION_MARKERS.iter().any(|m| {
        if m.ends_with(' ') {
            orig_lower.contains(m)
        } else {
            orig_lower.split_whitespace().any(|w| w == *m)
        }
    }) && !lower.starts_with("wifi off")
        && !lower.starts_with("bluetooth off")
        && !lower.starts_with("torch off")
        && !lower.starts_with("flashlight off")
        && !lower.starts_with("mute")
    {
        // Only treat simple action negations (avoid hijacking general questions like "kyun nahi?").
        if lower.contains("khol")
            || lower.contains("open")
            || lower.contains("call")
            || lower.contains("sms")
            || lower.contains("chalao")
            || lower.contains("खोल")
        {
            return TaskIntent::Negated {
                original: trimmed.to_string(),
            };
        }
    }

    // Device status (battery, RAM, storage, temp, health).
    if lower.contains("battery")
        || lower.contains("status")
        || lower.contains("ram")
        || lower.contains("storage")
        || lower.contains("temp")
        || lower.contains("health")
        || lower.contains("phone kaisa")
        || lower.contains("kitna charge")
    {
        return TaskIntent::DeviceStatus;
    }

    // List installed apps.
    if lower == "apps" || lower == "list apps" || lower.starts_with("list apps ") {
        let filter = lower
            .strip_prefix("list apps ")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        return TaskIntent::ListApps { filter };
    }

    // Hardware navigation keys.
    if matches!(lower.as_str(), "home" | "home jao" | "go home") {
        return TaskIntent::KeyEvent {
            key: "KEYCODE_HOME".into(),
        };
    }
    if matches!(lower.as_str(), "back" | "peeche" | "piche" | "go back") {
        return TaskIntent::KeyEvent {
            key: "KEYCODE_BACK".into(),
        };
    }
    if matches!(lower.as_str(), "recents" | "recent apps") {
        return TaskIntent::KeyEvent {
            key: "KEYCODE_APP_SWITCH".into(),
        };
    }
    if matches!(
        lower.as_str(),
        "power" | "lock" | "screen off" | "lock phone"
    ) {
        return TaskIntent::KeyEvent {
            key: "KEYCODE_POWER".into(),
        };
    }

    // Screenshot.
    if lower.contains("screenshot") || lower.contains("screen shot") || lower.contains("ss lo") {
        return TaskIntent::Screenshot { path: None };
    }

    // Torch / flashlight.
    if lower.contains("torch") || lower.contains("flashlight") || lower.contains("light") {
        if let Some(enabled) = parse_toggle_state(&lower) {
            return TaskIntent::SetTorch { enabled };
        }
    }

    // Wi-Fi.
    if lower.contains("wifi") || lower.contains("wi-fi") {
        if let Some(enabled) = parse_toggle_state(&lower) {
            return TaskIntent::SetWifi { enabled };
        }
    }

    // Bluetooth.
    if lower.contains("bluetooth") || lower.contains("bt ") || lower == "bt on" || lower == "bt off"
    {
        if let Some(enabled) = parse_toggle_state(&lower) {
            return TaskIntent::SetBluetooth { enabled };
        }
    }

    // Volume.
    if lower.contains("mute") || lower.contains("chup") || lower.contains("silent") {
        return TaskIntent::SetVolume {
            level: None,
            delta: None,
            mute: Some(true),
        };
    }
    if lower.contains("volume") || lower.contains("awaz") || lower.contains("aawaz") {
        if let Some(num) = extract_first_u8(&lower) {
            return TaskIntent::SetVolume {
                level: Some(num.min(100)),
                delta: None,
                mute: None,
            };
        }
        if lower.contains("badha")
            || lower.contains("up")
            || lower.contains("zyada")
            || lower.contains("high")
        {
            return TaskIntent::SetVolume {
                level: None,
                delta: Some(15),
                mute: None,
            };
        }
        if lower.contains("kam") || lower.contains("down") || lower.contains("low") {
            return TaskIntent::SetVolume {
                level: None,
                delta: Some(-15),
                mute: None,
            };
        }
    }

    // Brightness.
    if lower.contains("brightness") || lower.contains("roshni") {
        if let Some(num) = extract_first_u8(&lower) {
            return TaskIntent::SetBrightness {
                level: num.min(100),
            };
        }
    }

    // Timer ("timer 5 min", "timer 30 sec", "30 second timer").
    if lower.contains("timer") {
        if let Some(secs) = extract_timer_seconds(&lower) {
            return TaskIntent::SetTimer {
                seconds: secs,
                label: Some("Meow Timer".into()),
            };
        }
    }

    // Alarm ("alarm 07:30", "alarm 7 30").
    if lower.contains("alarm") {
        if let Some((hour, minute)) = extract_hh_mm(&lower) {
            return TaskIntent::SetAlarm {
                hour,
                minute,
                label: Some("Meow Alarm".into()),
            };
        }
    }

    // Tap / Swipe / Type direct commands.
    if let Some(rest) = lower.strip_prefix("tap ") {
        let nums: Vec<i32> = rest
            .split(|c: char| !c.is_ascii_digit() && c != '-')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if nums.len() >= 2 {
            return TaskIntent::Tap {
                x: nums[0],
                y: nums[1],
            };
        }
    }
    if let Some(rest) = lower.strip_prefix("swipe ") {
        let nums: Vec<i32> = rest
            .split(|c: char| !c.is_ascii_digit() && c != '-')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if nums.len() >= 4 {
            let duration_ms = nums.get(4).copied().unwrap_or(250).max(50) as u32;
            return TaskIntent::Swipe {
                x1: nums[0],
                y1: nums[1],
                x2: nums[2],
                y2: nums[3],
                duration_ms,
            };
        }
    }
    if let Some(text) = strip_prefix_ci(trimmed, "type ") {
        return TaskIntent::TypeText {
            text: text.to_string(),
        };
    }

    // URL opening ("open https://...", "open example.com").
    if let Some(rest) = strip_prefix_ci(trimmed, "open ")
        .or_else(|| strip_prefix_ci(trimmed, "kholo "))
        .or_else(|| strip_prefix_ci(trimmed, "khol "))
    {
        let target = rest.trim();
        if target.starts_with("http://")
            || target.starts_with("https://")
            || (target.contains('.') && !target.contains(' '))
        {
            return TaskIntent::OpenUrl {
                url: target.to_string(),
            };
        }
        return TaskIntent::OpenApp {
            query: target.to_string(),
        };
    }

    // Hinglish suffix: "<app> kholo" / "<app> open".
    for suffix in [" kholo", " khol", " open karo", " open"] {
        if let Some(prefix) = lower.strip_suffix(suffix) {
            let target = prefix.trim();
            if !target.is_empty() && target.split_whitespace().count() <= 3 {
                return TaskIntent::OpenApp {
                    query: target.to_string(),
                };
            }
        }
    }

    // Call ("call +91...", "call mom").
    if let Some(target) =
        strip_prefix_ci(trimmed, "call ").or_else(|| strip_prefix_ci(trimmed, "dial "))
    {
        let clean = target.trim();
        if !clean.is_empty() {
            return TaskIntent::Call {
                target: clean.to_string(),
            };
        }
    }

    // SMS ("sms +91... hello world").
    if let Some(rest) = strip_prefix_ci(trimmed, "sms ") {
        let mut parts = rest.trim().splitn(2, char::is_whitespace);
        if let Some(target) = parts.next().filter(|s| !s.is_empty()) {
            let body = parts
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return TaskIntent::Sms {
                target: target.to_string(),
                body,
            };
        }
    }

    // Fallback: route to AI brain (LAN first, then Cloud).
    TaskIntent::LlmQuery {
        prompt: trimmed.to_string(),
    }
}

fn strip_prefix_ci<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    if input.len() >= prefix.len()
        && input.is_char_boundary(prefix.len())
        && input[..prefix.len()].eq_ignore_ascii_case(prefix)
    {
        Some(&input[prefix.len()..])
    } else {
        None
    }
}

fn parse_toggle_state(lower: &str) -> Option<bool> {
    if lower.contains("off") || lower.contains("band") || lower.contains("disable") {
        Some(false)
    } else if lower.contains("on") || lower.contains("chalu") || lower.contains("enable") {
        Some(true)
    } else {
        None
    }
}

fn extract_first_u8(lower: &str) -> Option<u8> {
    lower
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .find_map(|s| s.parse::<u8>().ok())
}

fn extract_timer_seconds(lower: &str) -> Option<u32> {
    let val = lower
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .find_map(|s| s.parse::<u32>().ok())?;
    let mult = if lower.contains("hour") || lower.contains("ghanta") || lower.contains("hr") {
        3600
    } else if lower.contains("min") || lower.contains("minute") {
        60
    } else {
        1
    };
    Some(val.saturating_mul(mult).clamp(1, 86_400))
}

fn extract_hh_mm(lower: &str) -> Option<(u8, u8)> {
    let nums: Vec<u8> = lower
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u8>().ok())
        .collect();
    match nums.as_slice() {
        [h, m, ..] if *h <= 23 && *m <= 59 => Some((*h, *m)),
        [h] if *h <= 23 => Some((*h, 0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_english_and_hinglish_fast_paths() {
        assert_eq!(route_input("battery status"), TaskIntent::DeviceStatus);
        assert_eq!(route_input("phone kaisa hai"), TaskIntent::DeviceStatus);
        assert_eq!(
            route_input("youtube kholo"),
            TaskIntent::OpenApp {
                query: "youtube".into()
            }
        );
        assert_eq!(
            route_input("open example.com"),
            TaskIntent::OpenUrl {
                url: "example.com".into()
            }
        );
        assert_eq!(
            route_input("wifi band karo"),
            TaskIntent::SetWifi { enabled: false }
        );
        assert_eq!(
            route_input("torch chalu"),
            TaskIntent::SetTorch { enabled: true }
        );
        assert_eq!(
            route_input("volume 70"),
            TaskIntent::SetVolume {
                level: Some(70),
                delta: None,
                mute: None
            }
        );
        assert_eq!(
            route_input("brightness 40"),
            TaskIntent::SetBrightness { level: 40 }
        );
        assert_eq!(
            route_input("timer 5 min"),
            TaskIntent::SetTimer {
                seconds: 300,
                label: Some("Meow Timer".into())
            }
        );
        assert_eq!(
            route_input("alarm 07:30"),
            TaskIntent::SetAlarm {
                hour: 7,
                minute: 30,
                label: Some("Meow Alarm".into())
            }
        );
        assert_eq!(
            route_input("shell dumpsys battery"),
            TaskIntent::Shell {
                command: "dumpsys battery".into()
            }
        );
        assert_eq!(
            route_input("search rust android armv7"),
            TaskIntent::WebSearch {
                query: "rust android armv7".into()
            }
        );
        assert_eq!(
            route_input("OPEN YouTube"),
            TaskIntent::OpenApp {
                query: "YouTube".into()
            }
        );
        assert_eq!(
            route_input("Call +911234567890"),
            TaskIntent::Call {
                target: "+911234567890".into()
            }
        );
    }

    #[test]
    fn respects_negation_instead_of_opening_app() {
        assert!(matches!(
            route_input("YouTube mat kholo"),
            TaskIntent::Negated { .. }
        ));
        assert!(matches!(
            route_input("YouTube मत खोलो"),
            TaskIntent::Negated { .. }
        ));
    }

    #[test]
    fn falls_back_to_llm_for_open_ended_requests() {
        assert!(matches!(
            route_input("aaj ke tech news ka summary do"),
            TaskIntent::LlmQuery { .. }
        ));
    }
}
