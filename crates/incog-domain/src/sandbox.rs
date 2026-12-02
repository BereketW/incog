use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::policy::SecurityPolicy;

/// Single host path exposure inside the sandbox.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountSpec {
    pub host: String,
    pub target: String,
    pub read_only: bool,
}

/// Backend-independent execution plan produced by the policy compiler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxPlan {
    pub effective_policy: SecurityPolicy,
    pub ephemeral: bool,
    pub isolated_home: Option<String>,
    pub allowed_env_keys: Vec<String>,
    pub filesystem_default_deny: bool,
    pub mounts: Vec<MountSpec>,
    pub network_disabled: bool,
    /// Written into ephemeral `HOME/.incog-session` for cleanup validation.
    pub session_marker_id: Option<String>,
    /// Profile-specific overrides (merged at launch).
    #[serde(default)]
    pub extra_env: HashMap<String, String>,
    /// Active profile name for session metadata.
    #[serde(default)]
    pub profile_name: Option<String>,
    /// Where the interactive shell should start (host cwd when the user launched incog).
    #[serde(default)]
    pub launch_cwd: Option<String>,
    /// Incognito only: load the host Oh My Zsh theme and plugins (config `[shell] incognito_theme`).
    #[serde(default)]
    pub ephemeral_shell_theme: bool,
    /// Paths from `deny` rules, hidden inside the sandbox even when a broader
    /// bind (the open-policy system dirs, the home or the working directory)
    /// would expose them.
    #[serde(default)]
    pub masked_paths: Vec<String>,
    /// Incognito with `cleanup_on_exit = false`: leave the temporary home behind.
    #[serde(default)]
    pub keep_ephemeral_home: bool,
    /// Close the session this many seconds after it starts (FR-029).
    #[serde(default)]
    pub max_age_secs: Option<u64>,
    /// Close the session after this many seconds without terminal input.
    #[serde(default)]
    pub idle_timeout_secs: Option<u64>,
}

/// Parses `90s`, `30m`, `2h`, `1d` (or plain seconds) into seconds.
pub fn parse_duration_secs(text: &str) -> Result<u64, String> {
    let t = text.trim();
    let (num, unit) = match t.find(|c: char| !c.is_ascii_digit()) {
        Some(i) => (&t[..i], &t[i..]),
        None => (t, "s"),
    };
    let n: u64 = num
        .parse()
        .map_err(|_| format!("bad duration {text:?} (try 90s, 30m, 2h, 1d)"))?;
    let mult = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86400,
        _ => return Err(format!("bad duration unit in {text:?} (use s, m, h or d)")),
    };
    match n.checked_mul(mult) {
        Some(0) | None => Err(format!("duration {text:?} must be positive")),
        Some(secs) => Ok(secs),
    }
}

/// Idle timeouts below a minute cannot be measured reliably (terminal times
/// move in 8 s steps).
pub fn parse_idle_timeout_secs(text: &str) -> Result<u64, String> {
    let secs = parse_duration_secs(text)?;
    if secs < 60 {
        return Err(format!("idle timeout {text:?} must be at least 1m"));
    }
    Ok(secs)
}

#[cfg(test)]
mod duration_tests {
    use super::parse_duration_secs;

    #[test]
    fn durations() {
        assert_eq!(parse_duration_secs("90s"), Ok(90));
        assert_eq!(parse_duration_secs("30m"), Ok(1800));
        assert_eq!(parse_duration_secs("2h"), Ok(7200));
        assert_eq!(parse_duration_secs("1d"), Ok(86400));
        assert_eq!(parse_duration_secs("45"), Ok(45));
        assert!(parse_duration_secs("0m").is_err());
        assert!(parse_duration_secs("2w").is_err());
        assert!(parse_duration_secs("h").is_err());
    }
}
