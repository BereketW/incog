//! Secret and sensitive-value redaction for diagnostics (FR-102).

const REDACTED: &str = "[REDACTED]";

/// Environment variable names that must never appear verbatim in diagnostic output.
pub const SENSITIVE_ENV_NAMES: &[&str] = &[
    "SSH_AUTH_SOCK",
    "SSH_AGENT_PID",
    "SSH_AGENT_FD",
    "GPG_AGENT_INFO",
    "GPG_TTY",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "AWS_SESSION_TOKEN",
    "AZURE_CLIENT_SECRET",
    "GOOGLE_APPLICATION_CREDENTIALS",
    "DOCKER_AUTH_CONFIG",
    "KUBECONFIG",
    "NPM_TOKEN",
    "GITHUB_TOKEN",
    "GH_TOKEN",
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
];

/// Whether a host env key is treated as secret for sandbox and logging purposes.
pub fn is_sensitive_env_key(key: &str) -> bool {
    let upper = key.to_uppercase();
    if SENSITIVE_ENV_NAMES.iter().any(|k| upper == *k) {
        return true;
    }
    upper.starts_with("AWS_")
        || upper.starts_with("AZURE_")
        || upper.contains("SECRET")
        || upper.contains("TOKEN")
        || upper.contains("PASSWORD")
        || upper.contains("API_KEY")
}

/// Redact sensitive `KEY=value` segments and obvious bearer tokens in free text.
pub fn redact_text(input: &str) -> String {
    let mut out = input.to_string();
    for name in SENSITIVE_ENV_NAMES {
        for pattern in [
            format!("{name}="),
            format!("{name}: "),
            format!("\"{name}\":\""),
        ] {
            if let Some(start) = out.find(&pattern) {
                let value_start = start + pattern.len();
                let rest = &out[value_start..];
                let value_end = rest
                    .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',')
                    .unwrap_or(rest.len());
                out.replace_range(value_start..value_start + value_end, REDACTED);
            }
        }
    }
    for marker in ["Bearer ", "bearer "] {
        if let Some(idx) = out.find(marker) {
            let start = idx + marker.len();
            let rest = &out[start..];
            let len = rest
                .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
                .unwrap_or(rest.len().min(80));
            if len > 8 {
                out.replace_range(start..start + len, REDACTED);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_env_assignment() {
        let raw = "failed: AWS_SECRET_ACCESS_KEY=abc123xyz done";
        assert!(!redact_text(raw).contains("abc123xyz"));
        assert!(redact_text(raw).contains(REDACTED));
    }

    #[test]
    fn sensitive_key_detection() {
        assert!(is_sensitive_env_key("MY_API_KEY"));
        assert!(!is_sensitive_env_key("TERM"));
    }
}
