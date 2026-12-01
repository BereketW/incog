//! Shared integration types (detection / profile / execution).

use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationId {
    Git,
    SshAgent,
    ClaudeCode,
    Codex,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationAvailability {
    Installed,
    NotFound,
    Optional { note: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationProbe {
    pub id: IntegrationId,
    pub name: &'static str,
    pub availability: IntegrationAvailability,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary: Option<PathBuf>,
    pub isolation_summary: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct MountLine {
    pub host: String,
    pub target: String,
    pub access: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationInspectReport {
    pub id: IntegrationId,
    pub name: &'static str,
    pub resolved_binary: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_line: Option<String>,
    pub execution_mounts: Vec<MountLine>,
    pub sandbox_environment: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_config_root: Option<String>,
    pub notes: Vec<String>,
}

pub fn parse_tool_name(raw: &str) -> Option<IntegrationId> {
    match raw.trim().to_lowercase().as_str() {
        "git" => Some(IntegrationId::Git),
        "ssh" | "ssh-agent" | "ssh_agent" => Some(IntegrationId::SshAgent),
        "claude" | "claude-code" | "claude_code" | "claudecode" => Some(IntegrationId::ClaudeCode),
        "codex" => Some(IntegrationId::Codex),
        _ => None,
    }
}
