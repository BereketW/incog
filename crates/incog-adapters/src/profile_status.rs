//! Per-profile integration layout checks (FR-091, FR-092).

use std::path::Path;

use serde::Serialize;

use crate::model::IntegrationId;
use crate::{claude, codex};

#[derive(Debug, Clone, Serialize)]
pub struct ProfileIntegrationStatus {
    pub id: IntegrationId,
    pub configured: bool,
    pub path: String,
}

pub fn status_for_profile_home(
    home: &Path,
    claude_on: bool,
    codex_on: bool,
) -> Vec<ProfileIntegrationStatus> {
    let mut rows = Vec::new();
    let git_cfg = home.join(".gitconfig");
    rows.push(ProfileIntegrationStatus {
        id: IntegrationId::Git,
        configured: git_cfg.is_file(),
        path: git_cfg.display().to_string(),
    });
    if claude_on {
        let dir = claude::profile_config_dir(home);
        rows.push(ProfileIntegrationStatus {
            id: IntegrationId::ClaudeCode,
            configured: dir.is_dir(),
            path: dir.display().to_string(),
        });
    }
    if codex_on {
        let dir = codex::profile_codex_home(home);
        rows.push(ProfileIntegrationStatus {
            id: IntegrationId::Codex,
            configured: dir.is_dir(),
            path: dir.display().to_string(),
        });
    }
    rows
}
