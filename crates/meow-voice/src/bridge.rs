use serde_json::Value;
use std::path::Path;
use std::process::Command;

const TERMUX_STT: &str = "/data/data/com.termux/files/usr/bin/termux-speech-to-text";
const TERMUX_TTS: &str = "/data/data/com.termux/files/usr/bin/termux-tts-speak";

#[derive(Debug, Clone)]
pub struct VoiceCapabilities {
    pub stt_available: bool,
    pub tts_available: bool,
}

pub fn voice_capabilities() -> VoiceCapabilities {
    VoiceCapabilities {
        stt_available: Path::new(TERMUX_STT).exists(),
        tts_available: Path::new(TERMUX_TTS).exists(),
    }
}

/// Captures a single spoken utterance via Termux:API (`termux-speech-to-text`).
pub fn listen_once() -> Result<String, String> {
    if !Path::new(TERMUX_STT).exists() {
        return Err(
            "termux-speech-to-text not found. Install Termux:API app + `pkg install termux-api`."
                .into(),
        );
    }
    let out = Command::new(TERMUX_STT)
        .output()
        .map_err(|e| format!("Failed starting STT: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if raw.is_empty() {
        return Err("No speech detected.".into());
    }
    // Some Termux:API builds emit plain text; others emit a JSON string.
    if let Ok(Value::String(s)) = serde_json::from_str::<Value>(&raw) {
        return Ok(s);
    }
    Ok(raw)
}

/// Speaks a short concise reply via Termux:API (`termux-tts-speak`).
pub fn speak(text: &str) -> Result<(), String> {
    if !Path::new(TERMUX_TTS).exists() {
        return Err(
            "termux-tts-speak not found. Install Termux:API app + `pkg install termux-api`.".into(),
        );
    }
    let short: String = text.chars().take(280).collect();
    let status = Command::new(TERMUX_TTS)
        .arg(short)
        .status()
        .map_err(|e| format!("Failed starting TTS: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("termux-tts-speak exited with {status}"))
    }
}
