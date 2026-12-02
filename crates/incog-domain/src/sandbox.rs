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
}
