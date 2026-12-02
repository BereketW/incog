use std::collections::HashMap;

use incog_domain::credentials::CredentialReference;
use incog_domain::ids::ProfileId;
use serde::{Deserialize, Serialize};

use crate::paths::validate_profile_name;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileIntegrations {
    #[serde(default = "default_integration_enabled")]
    pub claude_code: bool,
    #[serde(default = "default_integration_enabled")]
    pub codex: bool,
    /// Forward the host SSH agent socket into this profile's sessions (FR-090).
    /// Off by default; never overrides a default-deny (restricted) policy.
    #[serde(default)]
    pub ssh_agent: bool,
}

impl Default for ProfileIntegrations {
    fn default() -> Self {
        Self {
            claude_code: true,
            codex: true,
            ssh_agent: false,
        }
    }
}

fn default_integration_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShellBootstrapMode {
    #[default]
    Minimal,
    CopyHost,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileShellBootstrap {
    #[serde(default)]
    pub mode: ShellBootstrapMode,
    /// Set when create/import requested a host rc copy (informational in TOML).
    #[serde(default)]
    pub copy_host_on_create: bool,
}

impl Default for ProfileShellBootstrap {
    fn default() -> Self {
        Self {
            mode: ShellBootstrapMode::Minimal,
            copy_host_on_create: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitProfileSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDocument {
    /// File format version (NFR-033); absent in files from 0.1.x, meaning 1.
    #[serde(default = "format_version")]
    pub version: u32,
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default = "default_policy_name")]
    pub default_policy: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
    #[serde(default)]
    pub environment: HashMap<String, String>,
    #[serde(default)]
    pub git: GitProfileSettings,
    #[serde(default)]
    pub credentials: Vec<CredentialReference>,
    #[serde(default)]
    pub integrations: ProfileIntegrations,
    #[serde(default)]
    pub shell_bootstrap: ProfileShellBootstrap,
}

#[derive(Debug, Clone, Default)]
pub struct ProfileUpdate {
    pub description: Option<Option<String>>,
    pub default_policy: Option<String>,
    pub shell: Option<Option<String>>,
    pub git_user_name: Option<Option<String>>,
    pub git_user_email: Option<Option<String>>,
    pub environment_set: Vec<(String, String)>,
    pub environment_unset: Vec<String>,
    pub claude_code: Option<bool>,
    pub codex: Option<bool>,
    pub ssh_agent: Option<bool>,
    pub copy_shell_config: Option<bool>,
}

fn default_policy_name() -> String {
    "private".into()
}

fn format_version() -> u32 {
    incog_domain::format::FORMAT_VERSION
}

impl ProfileDocument {
    pub fn new(name: &str, description: Option<String>) -> Result<Self, String> {
        validate_profile_name(name)?;
        Ok(Self {
            version: format_version(),
            id: ProfileId::new_v4().as_uuid().to_string(),
            name: name.to_string(),
            description,
            default_policy: default_policy_name(),
            shell: None,
            environment: HashMap::new(),
            git: GitProfileSettings {
                user_name: Some(name.to_string()),
                user_email: None,
            },
            credentials: Vec::new(),
            integrations: ProfileIntegrations::default(),
            shell_bootstrap: ProfileShellBootstrap::default(),
        })
    }

    pub fn with_copy_host_shell(mut self) -> Self {
        self.shell_bootstrap.mode = ShellBootstrapMode::CopyHost;
        self.shell_bootstrap.copy_host_on_create = true;
        self
    }

    pub fn integration_options(&self) -> incog_adapters::IntegrationBootstrapOptions {
        incog_adapters::IntegrationBootstrapOptions {
            claude_code: self.integrations.claude_code,
            codex: self.integrations.codex,
        }
    }

    pub fn apply_update(&mut self, patch: &ProfileUpdate) {
        if let Some(ref desc) = patch.description {
            self.description = desc.clone();
        }
        if let Some(ref policy) = patch.default_policy {
            self.default_policy = policy.clone();
        }
        if let Some(ref shell) = patch.shell {
            self.shell = shell.clone();
        }
        if let Some(ref n) = patch.git_user_name {
            self.git.user_name = n.clone();
        }
        if let Some(ref e) = patch.git_user_email {
            self.git.user_email = e.clone();
        }
        for key in &patch.environment_unset {
            self.environment.remove(key);
        }
        for (k, v) in &patch.environment_set {
            self.environment.insert(k.clone(), v.clone());
        }
        if let Some(on) = patch.claude_code {
            self.integrations.claude_code = on;
        }
        if let Some(on) = patch.codex {
            self.integrations.codex = on;
        }
        if let Some(on) = patch.ssh_agent {
            self.integrations.ssh_agent = on;
        }
        if patch.copy_shell_config == Some(true) {
            self.shell_bootstrap.mode = ShellBootstrapMode::CopyHost;
            self.shell_bootstrap.copy_host_on_create = true;
        }
    }

    pub fn profile_id(&self) -> Result<ProfileId, String> {
        ProfileId::parse_str(&self.id).map_err(|e| e.to_string())
    }
}
