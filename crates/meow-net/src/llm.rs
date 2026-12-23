use crate::http::post_json;
use meow_core::ExecutionTier;
use serde_json::json;

#[derive(Debug, Clone)]
pub struct LlmAnswer {
    pub tier: ExecutionTier,
    pub provider: String,
    pub text: String,
}

const SYSTEM_PROMPT: &str = "You are Meow AI, a fast, honest, task-first Android AI assistant running on a rooted Galaxy J7 Pro. Reply concisely in the user's language (Hinglish/Hindi/English). Never lie about completed actions.";

/// Local-first AI brain:
/// 1) Tier 1: `MEOW_LOCAL_LLM_URL` (e.g. `http://192.168.1.10:8080/v1/chat/completions` or Ollama)
/// 2) Tier 2: Cloud API via `MEOW_CLOUD_API_KEY` (+ optional `MEOW_CLOUD_URL` & `MEOW_CLOUD_MODEL`)
///
/// No secrets are ever hardcoded; everything comes from environment variables.
pub fn query_ai_brain(prompt: &str) -> Result<LlmAnswer, String> {
    let mut errors = Vec::new();

    if let Ok(local_url) = std::env::var("MEOW_LOCAL_LLM_URL") {
        let local_url = local_url.trim();
        if !local_url.is_empty() {
            let model = std::env::var("MEOW_LOCAL_LLM_MODEL").unwrap_or_else(|_| "local".into());
            match call_openai_compat(local_url, None, &model, prompt, 15) {
                Ok(text) => {
                    return Ok(LlmAnswer {
                        tier: ExecutionTier::LocalLanLlm,
                        provider: model,
                        text,
                    });
                }
                Err(e) => errors.push(format!("local_llm: {e}")),
            }
        }
    }

    if let Ok(cloud_key) = std::env::var("MEOW_CLOUD_API_KEY") {
        let cloud_key = cloud_key.trim();
        if !cloud_key.is_empty() {
            let url = std::env::var("MEOW_CLOUD_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1/chat/completions".into());
            let model = std::env::var("MEOW_CLOUD_MODEL").unwrap_or_else(|_| "gpt-4o-mini".into());
            match call_openai_compat(&url, Some(cloud_key), &model, prompt, 25) {
                Ok(text) => {
                    return Ok(LlmAnswer {
                        tier: ExecutionTier::CloudLlm,
                        provider: model,
                        text,
                    });
                }
                Err(e) => errors.push(format!("cloud_llm: {e}")),
            }
        }
    }

    if errors.is_empty() {
        Err("No LLM configured. Set MEOW_LOCAL_LLM_URL (LAN/local) or MEOW_CLOUD_API_KEY (+ optional MEOW_CLOUD_URL / MEOW_CLOUD_MODEL). Fast local commands work with zero LLM.".into())
    } else {
        Err(format!("All AI backends failed: {}", errors.join(" | ")))
    }
}

fn call_openai_compat(
    url: &str,
    api_key: Option<&str>,
    model: &str,
    prompt: &str,
    timeout_secs: u64,
) -> Result<String, String> {
    let payload = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": SYSTEM_PROMPT },
            { "role": "user", "content": prompt }
        ],
        "temperature": 0.2,
        "max_tokens": 320
    })
    .to_string();

    let auth_header = api_key.map(|k| format!("Bearer {k}"));
    let headers: Vec<(&str, &str)> = match auth_header.as_deref() {
        Some(v) => vec![("Authorization", v)],
        None => vec![],
    };

    let resp = post_json(url, &payload, &headers, timeout_secs)?;
    if resp.status >= 400 {
        return Err(format!("HTTP {}", resp.status));
    }
    let val: serde_json::Value =
        serde_json::from_str(&resp.body).map_err(|e| format!("Invalid JSON response: {e}"))?;
    val.pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Empty completion content.".into())
}
