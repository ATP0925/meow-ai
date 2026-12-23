use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "args", rename_all = "snake_case")]
pub enum TaskIntent {
    DeviceStatus,
    ListApps {
        filter: Option<String>,
    },
    OpenApp {
        query: String,
    },
    OpenUrl {
        url: String,
    },
    Call {
        target: String,
    },
    Sms {
        target: String,
        body: Option<String>,
    },
    SetVolume {
        level: Option<u8>,
        delta: Option<i8>,
        mute: Option<bool>,
    },
    SetBrightness {
        level: u8,
    },
    SetWifi {
        enabled: bool,
    },
    SetBluetooth {
        enabled: bool,
    },
    SetTorch {
        enabled: bool,
    },
    SetAlarm {
        hour: u8,
        minute: u8,
        label: Option<String>,
    },
    SetTimer {
        seconds: u32,
        label: Option<String>,
    },
    KeyEvent {
        key: String,
    },
    Tap {
        x: i32,
        y: i32,
    },
    Swipe {
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        duration_ms: u32,
    },
    TypeText {
        text: String,
    },
    Screenshot {
        path: Option<String>,
    },
    Shell {
        command: String,
    },
    WebSearch {
        query: String,
    },
    WebFetch {
        url: String,
    },
    LlmQuery {
        prompt: String,
    },
    Help,
    Negated {
        original: String,
    },
}

impl TaskIntent {
    pub fn action_name(&self) -> &'static str {
        match self {
            TaskIntent::DeviceStatus => "device_status",
            TaskIntent::ListApps { .. } => "list_apps",
            TaskIntent::OpenApp { .. } => "open_app",
            TaskIntent::OpenUrl { .. } => "open_url",
            TaskIntent::Call { .. } => "call",
            TaskIntent::Sms { .. } => "sms",
            TaskIntent::SetVolume { .. } => "set_volume",
            TaskIntent::SetBrightness { .. } => "set_brightness",
            TaskIntent::SetWifi { .. } => "set_wifi",
            TaskIntent::SetBluetooth { .. } => "set_bluetooth",
            TaskIntent::SetTorch { .. } => "set_torch",
            TaskIntent::SetAlarm { .. } => "set_alarm",
            TaskIntent::SetTimer { .. } => "set_timer",
            TaskIntent::KeyEvent { .. } => "key_event",
            TaskIntent::Tap { .. } => "tap",
            TaskIntent::Swipe { .. } => "swipe",
            TaskIntent::TypeText { .. } => "type_text",
            TaskIntent::Screenshot { .. } => "screenshot",
            TaskIntent::Shell { .. } => "shell",
            TaskIntent::WebSearch { .. } => "web_search",
            TaskIntent::WebFetch { .. } => "web_fetch",
            TaskIntent::LlmQuery { .. } => "llm_query",
            TaskIntent::Help => "help",
            TaskIntent::Negated { .. } => "negated",
        }
    }
}
