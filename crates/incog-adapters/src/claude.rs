//! Claude Code profile-scoped configuration (FR-087, FR-092).

use std::path::{Path, PathBuf};

use crate::model::{IntegrationAvailability, IntegrationId, IntegrationProbe};
use crate::util::{detect_in_path, ensure_dir};

pub const ENV_CONFIG_DIR: &str = "CLAUDE_CONFIG_DIR";

/// Profile-local Claude config root (`$HOME/.config/claude` inside the sandbox).
pub fn profile_config_dir(home: &Path) -> PathBuf {
    home.join(".config").join("claude")
}

pub fn bootstrap_profile(home: &Path) -> Result<(), String> {
    let dir = profile_config_dir(home);
    ensure_dir(&dir)?;
    let settings = dir.join("settings.json");
    if !settings.exists() {
        std::fs::write(&settings, "{\n  \"incog\": { \"managed\": true }\n}\n")
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Environment variables so Claude Code never reads the host `~/.claude`.
pub fn runtime_env(home: &Path) -> Vec<(String, String)> {
    let dir = profile_config_dir(home);
    vec![(ENV_CONFIG_DIR.into(), dir.display().to_string())]
}

pub fn detect_binary() -> Option<PathBuf> {
    detect_in_path(&["claude", "claude-code"])
}

pub fn probe_integration() -> IntegrationProbe {
    let binary = detect_binary();
    IntegrationProbe {
        id: IntegrationId::ClaudeCode,
        name: "Claude Code",
        availability: match &binary {
            Some(_) => IntegrationAvailability::Installed,
            None => IntegrationAvailability::Optional {
                note: "install Claude Code CLI to use in sessions; isolation via CLAUDE_CONFIG_DIR"
                    .into(),
            },
        },
        binary,
        isolation_summary: "CLAUDE_CONFIG_DIR → $HOME/.config/claude per profile",
    }
}
