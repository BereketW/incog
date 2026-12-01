use serde::{Deserialize, Serialize};

/// External secret reference — never auto-imported (FR-044).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CredentialReference {
    pub name: String,
    /// `file` is the only supported provider in MVP.
    pub provider: String,
    /// Host path to the secret material.
    pub path: String,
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
