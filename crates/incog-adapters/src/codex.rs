//! OpenAI Codex CLI profile-scoped state (FR-088, FR-092).

use std::path::{Path, PathBuf};

use crate::model::{IntegrationAvailability, IntegrationId, IntegrationProbe};
use crate::util::{detect_in_path, ensure_dir};

pub const ENV_HOME: &str = "CODEX_HOME";

pub fn profile_codex_home(home: &Path) -> PathBuf {
    home.join(".codex")
}

pub fn bootstrap_profile(home: &Path) -> Result<(), String> {
    let dir = profile_codex_home(home);
    ensure_dir(&dir)?;
    let config = dir.join("config.toml");
    if !config.exists() {
        std::fs::write(
            &config,
            "# Managed by incog — per-profile Codex defaults\n# model = \"gpt-5\"\n",
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn runtime_env(home: &Path) -> Vec<(String, String)> {
    vec![(
        ENV_HOME.into(),
        profile_codex_home(home).display().to_string(),
    )]
}

pub fn detect_binary() -> Option<PathBuf> {
    detect_in_path(&["codex"])
}

pub fn probe_integration() -> IntegrationProbe {
    let binary = detect_binary();
    IntegrationProbe {
        id: IntegrationId::Codex,
        name: "Codex CLI",
        availability: match &binary {
            Some(_) => IntegrationAvailability::Installed,
            None => IntegrationAvailability::Optional {
                note: "install Codex CLI to use in sessions; isolation via CODEX_HOME".into(),
            },
        },
        binary,
        isolation_summary: "CODEX_HOME → $HOME/.codex per profile",
    }
}
