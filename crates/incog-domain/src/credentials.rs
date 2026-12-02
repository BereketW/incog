use serde::{Deserialize, Serialize};

/// External secret reference — never auto-imported (FR-044).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CredentialReference {
    /// SRS 11.4. Absent in references written before 0.1.6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    pub name: String,
    /// `file` (a host file, mounted read-only) or `command` (a secret manager
    /// command run on the host at session start; FR-044).
    pub provider: String,
    /// Host path to the secret material (`file` provider).
    #[serde(default)]
    pub path: String,
    /// `command` provider: argv run on the host, no shell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    /// `command` provider: the session environment variable that receives the secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    /// Path inside profile `HOME` when mounted or imported.
    #[serde(default = "default_cred_target")]
    pub target: String,
    /// When true, material was copied into the profile home via explicit import (FR-045).
    #[serde(default)]
    pub imported: bool,
}

fn default_cred_target() -> String {
    ".credentials/secret".into()
}
