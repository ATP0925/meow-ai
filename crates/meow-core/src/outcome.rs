use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskStatus {
    /// Action executed and verified against live output/state.
    Done,
    /// Request dispatched or started, completion not independently confirmed.
    Started,
    /// Action blocked by safety guard, missing capability, or command error.
    Failed,
    /// Input was ambiguous or missing a required argument.
    NeedsInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExecutionTier {
    LocalRule,
    LocalLanLlm,
    CloudLlm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResult {
    pub status: TaskStatus,
    pub tier: ExecutionTier,
    pub action: String,
    pub message: String,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl TaskResult {
    pub fn done(action: impl Into<String>, message: impl Into<String>, duration_ms: u64) -> Self {
        Self {
            status: TaskStatus::Done,
            tier: ExecutionTier::LocalRule,
            action: action.into(),
            message: message.into(),
            duration_ms,
            verified: Some(true),
            data: None,
        }
    }

    pub fn started(
        action: impl Into<String>,
        message: impl Into<String>,
        duration_ms: u64,
    ) -> Self {
        Self {
            status: TaskStatus::Started,
            tier: ExecutionTier::LocalRule,
            action: action.into(),
            message: message.into(),
            duration_ms,
            verified: Some(false),
            data: None,
        }
    }

    pub fn failed(action: impl Into<String>, message: impl Into<String>, duration_ms: u64) -> Self {
        Self {
            status: TaskStatus::Failed,
            tier: ExecutionTier::LocalRule,
            action: action.into(),
            message: message.into(),
            duration_ms,
            verified: Some(false),
            data: None,
        }
    }

    pub fn needs_info(
        action: impl Into<String>,
        message: impl Into<String>,
        duration_ms: u64,
    ) -> Self {
        Self {
            status: TaskStatus::NeedsInfo,
            tier: ExecutionTier::LocalRule,
            action: action.into(),
            message: message.into(),
            duration_ms,
            verified: None,
            data: None,
        }
    }

    pub fn with_tier(mut self, tier: ExecutionTier) -> Self {
        self.tier = tier;
        self
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }

    pub fn with_verified(mut self, verified: bool) -> Self {
        self.verified = Some(verified);
        self
    }

    /// Concise 1-line summary suitable for TTS voice readout.
    pub fn spoken_line(&self) -> String {
        let prefix = match self.status {
            TaskStatus::Done => "Done.",
            TaskStatus::Started => "Started.",
            TaskStatus::Failed => "Failed.",
            TaskStatus::NeedsInfo => "Need info.",
        };
        format!("{prefix} {}", self.message.replace('\n', " "))
    }
}
