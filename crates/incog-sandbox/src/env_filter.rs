//! Host environment propagation into sandboxes (AC-011, FR-081).

use std::process::Command;

/// Terminal/locale keys safe to forward when present on the host.
const SAFE_TERMINAL_KEYS: &[&str] = &[
    "TERM",
    "COLORTERM",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "LC_MESSAGES",
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_RUNTIME_DIR",
];

/// Keys that must not leak into sandboxes unless explicitly allowed.
pub const SENSITIVE_ENV_KEYS: &[&str] = incog_domain::redact::SENSITIVE_ENV_NAMES;

#[derive(Debug, Clone, Copy)]
pub struct SandboxEnvOptions {
    pub sanitize_host_env: bool,
    pub allow_ssh_agent: bool,
}

impl Default for SandboxEnvOptions {
    fn default() -> Self {
        Self {
            sanitize_host_env: true,
            allow_ssh_agent: false,
        }
    }
}

pub fn is_sensitive_env_key(key: &str) -> bool {
    incog_domain::redact::is_sensitive_env_key(key)
}

/// Apply a deliberate allowlist into bubblewrap and strip sensitive names (defense in depth).
pub fn apply_sandbox_env(cmd: &mut Command, opts: SandboxEnvOptions) {
    cmd.arg("--clearenv");

    for key in SAFE_TERMINAL_KEYS {
        if let Ok(value) = std::env::var(key) {
            cmd.arg("--setenv").arg(key).arg(value);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        cmd.arg("--setenv").arg("PATH").arg(path);
    }

    if opts.allow_ssh_agent {
        for key in ["SSH_AUTH_SOCK", "SSH_AGENT_PID"] {
            if let Ok(value) = std::env::var(key) {
                cmd.arg("--setenv").arg(key).arg(value);
            }
        }
    }

    if opts.sanitize_host_env {
        for key in SENSITIVE_ENV_KEYS {
            cmd.arg("--unsetenv").arg(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_sensitive_keys() {
        assert!(is_sensitive_env_key("SSH_AUTH_SOCK"));
        assert!(is_sensitive_env_key("AWS_SESSION_TOKEN"));
        assert!(is_sensitive_env_key("MY_API_KEY"));
        assert!(!is_sensitive_env_key("TERM"));
    }
}