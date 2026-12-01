use serde::{Deserialize, Serialize};

use crate::ids::PolicyId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilesystemAccess {
    Deny,
    Read,
    ReadWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FilesystemDefault {
    #[default]
    Allow,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemRule {
    pub path: String,
    pub access: FilesystemAccess,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityPolicy {
    pub id: PolicyId,
    pub name: String,
    pub filesystem_default: FilesystemDefault,
    pub filesystem_rules: Vec<FilesystemRule>,
    pub network_disabled: bool,
    pub no_new_privileges: bool,
    /// Forward host SSH agent socket (default off, AC-010).
    #[serde(default)]
    pub allow_ssh_agent: bool,
    /// Strip sensitive host environment variables (default on, AC-011).
    #[serde(default = "default_sanitize_host_env")]
    pub sanitize_host_env: bool,
    /// Apply Landlock inside the sandbox (restricted policies).
    #[serde(default)]
    pub enforce_landlock: bool,
    /// Apply seccomp syscall filter inside the sandbox.
    #[serde(default)]
    pub enforce_seccomp: bool,
}

fn default_sanitize_host_env() -> bool {
    true
}