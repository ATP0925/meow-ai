#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafetyDecision {
    Allow,
    Block(String),
}

const CRITICAL_PARTITIONS: &[&str] = &[
    "/efs",
    "/boot",
    "/system",
    "/vendor",
    "/recovery",
    "/persist",
    "/bootloader",
    "/dev/block",
    "/prodinfo",
    "/nvram",
];

const SECRET_PREFIXES: &[&str] = &[
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "github_pat_",
    "AIza",
    "sk-",
    "xoxb-",
    "xoxp-",
    "AKIA",
];

/// Hard anti-brick guard: blocks only catastrophic / irreversible destructive shell commands
/// so normal tasks, root ops, Termux/Linux commands, and diagnostics execute without popups.
pub fn check_shell_command(command: &str) -> SafetyDecision {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return SafetyDecision::Block("Empty shell command.".into());
    }

    let lower = trimmed.to_ascii_lowercase();

    // Fork bomb signatures.
    if lower.contains(":(){") && lower.contains(":|:") {
        return SafetyDecision::Block("Blocked fork-bomb signature.".into());
    }

    // Raw block-device overwrite or filesystem formatting.
    if lower.contains("mkfs")
        || lower.contains("mke2fs")
        || lower.contains("wipefs")
        || lower.contains("flash_image")
        || lower.contains("fastboot")
        || (lower.contains("dd ") && lower.contains("of=/dev/block"))
    {
        return SafetyDecision::Block(
            "Blocked raw partition / block-device write or format command.".into(),
        );
    }

    // Destructive rm targeting root or critical Android partitions.
    let has_rm = lower.split([';', '|', '&', '\n']).any(|seg| {
        let tokens: Vec<&str> = seg.split_whitespace().collect();
        let Some(pos) = tokens.iter().position(|t| *t == "rm" || t.ends_with("/rm")) else {
            return false;
        };
        let rest = &tokens[pos + 1..];
        let recursive = rest.iter().any(|t| {
            t.starts_with('-') && !t.starts_with("--") && (t.contains('r') || t.contains('R'))
                || *t == "--recursive"
        });
        if !recursive {
            return false;
        }
        rest.iter().any(|arg| {
            let clean = arg.trim_matches(|c| c == '"' || c == '\'');
            if clean == "/" || clean == "/*" || clean == "." || clean == ".." {
                return true;
            }
            CRITICAL_PARTITIONS
                .iter()
                .any(|p| clean == *p || clean.starts_with(&format!("{p}/")))
        })
    });
    if has_rm {
        return SafetyDecision::Block(
            "Blocked recursive rm on root or critical Android partition.".into(),
        );
    }

    // Block factory-reset / wipe broadcast commands.
    if lower.contains("master_clear")
        || lower.contains("--wipe_data")
        || lower.contains("recovery --wipe")
    {
        return SafetyDecision::Block("Blocked device wipe / factory-reset command.".into());
    }

    // Block accidental destructive chmod on root/system recursively.
    if lower.contains("chmod ")
        && (lower.contains(" -r ") || lower.contains(" -rf "))
        && (lower.contains(" /system") || lower.contains(" /vendor") || lower.contains(" / "))
    {
        return SafetyDecision::Block("Blocked recursive chmod on root/system partition.".into());
    }

    SafetyDecision::Allow
}

/// Validates HTTP/HTTPS URLs safely (blocks file://, javascript:, control chars).
pub fn validate_url(raw: &str) -> Result<String, String> {
    let url = raw.trim();
    if url.is_empty() {
        return Err("URL is empty.".into());
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("URL contains invalid whitespace or control characters.".into());
    }
    let normalized = if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else if url.contains("://") {
        return Err("Only http:// and https:// URLs are allowed.".into());
    } else {
        // Reject scheme-like prefixes without `//` (e.g. `javascript:alert(1)`, `data:...`).
        let before_slash = url.split('/').next().unwrap_or(url);
        if let Some((_, after_colon)) = before_slash.split_once(':') {
            let is_port =
                !after_colon.is_empty() && after_colon.chars().all(|c| c.is_ascii_digit());
            if !is_port {
                return Err("Only http:// and https:// URLs are allowed.".into());
            }
        }
        format!("https://{url}")
    };
    let after_scheme = normalized
        .strip_prefix("https://")
        .or_else(|| normalized.strip_prefix("http://"))
        .unwrap_or("");
    let host_part = after_scheme.split('/').next().unwrap_or("");
    if host_part.is_empty() || host_part.starts_with('.') {
        return Err("URL host is invalid.".into());
    }
    Ok(normalized)
}

/// Redacts common API tokens, bearer headers, and key=value secrets.
pub fn redact_secrets(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut redact_next = false;
    for token in
        input.split_inclusive(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',')
    {
        let core = token
            .trim_end_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',');
        let suffix = &token[core.len()..];
        let lower = core.to_ascii_lowercase();

        if redact_next && !core.is_empty() {
            out.push_str("[REDACTED_TOKEN]");
            out.push_str(suffix);
            redact_next = false;
            continue;
        }

        let is_token_prefix = SECRET_PREFIXES.iter().any(|p| core.starts_with(p));
        let is_kv_secret = (lower.starts_with("api_key=")
            || lower.starts_with("apikey=")
            || lower.starts_with("token=")
            || lower.starts_with("password=")
            || lower.starts_with("secret=")
            || lower.starts_with("authorization:bearer"))
            && core.len() > 8;

        if lower == "bearer" {
            out.push_str(core);
            redact_next = true;
        } else if is_token_prefix {
            out.push_str("[REDACTED_TOKEN]");
        } else if is_kv_secret {
            if let Some(eq) = core.find('=') {
                out.push_str(&core[..=eq]);
                out.push_str("[REDACTED]");
            } else {
                out.push_str("[REDACTED_AUTH]");
            }
        } else {
            out.push_str(core);
        }
        out.push_str(suffix);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_normal_android_and_linux_commands() {
        assert_eq!(
            check_shell_command("dumpsys battery"),
            SafetyDecision::Allow
        );
        assert_eq!(
            check_shell_command("rm -rf /data/local/tmp/meow_test"),
            SafetyDecision::Allow
        );
        assert_eq!(
            check_shell_command("am start -n com.android.settings/.Settings"),
            SafetyDecision::Allow
        );
        assert_eq!(
            check_shell_command("ls -la /sdcard/Download"),
            SafetyDecision::Allow
        );
    }

    #[test]
    fn blocks_catastrophic_commands() {
        assert!(matches!(
            check_shell_command("rm -rf /"),
            SafetyDecision::Block(_)
        ));
        assert!(matches!(
            check_shell_command("rm -rf /system/app"),
            SafetyDecision::Block(_)
        ));
        assert!(matches!(
            check_shell_command("rm -rf /efs"),
            SafetyDecision::Block(_)
        ));
        assert!(matches!(
            check_shell_command("dd if=/dev/zero of=/dev/block/mmcblk0"),
            SafetyDecision::Block(_)
        ));
        assert!(matches!(
            check_shell_command("mkfs.ext4 /dev/block/sda1"),
            SafetyDecision::Block(_)
        ));
        assert!(matches!(
            check_shell_command(":(){ :|:& };:"),
            SafetyDecision::Block(_)
        ));
        assert!(matches!(
            check_shell_command("am broadcast -a android.intent.action.MASTER_CLEAR"),
            SafetyDecision::Block(_)
        ));
    }

    #[test]
    fn validates_urls_and_rejects_bad_schemes() {
        assert_eq!(
            validate_url("example.com/path").unwrap(),
            "https://example.com/path"
        );
        assert_eq!(
            validate_url("http://127.0.0.1:8080/v1").unwrap(),
            "http://127.0.0.1:8080/v1"
        );
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("javascript:alert(1)").is_err());
        assert!(validate_url("https://bad host/x").is_err());
    }

    #[test]
    fn redacts_tokens_and_kv_secrets() {
        let s = "key=ok token=supersecret123 AIzaSyFakeKey1234567890 ghp_fake123456 Authorization: Bearer my_bearer_999";
        let r = redact_secrets(s);
        assert!(!r.contains("supersecret123"));
        assert!(!r.contains("AIzaSyFakeKey"));
        assert!(!r.contains("ghp_fake"));
        assert!(!r.contains("my_bearer_999"));
        assert!(r.contains("[REDACTED]"));
        assert!(r.contains("[REDACTED_TOKEN]"));
    }
}
