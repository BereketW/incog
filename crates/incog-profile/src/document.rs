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
    /// Forward the host gpg-agent (its restricted "extra" socket) so commits
    /// can be signed with OpenPGP keys that stay on the host. Same rules as
    /// `ssh_agent`.
    #[serde(default)]
    pub gpg_agent: bool,
}

impl Default for ProfileIntegrations {
    fn default() -> Self {
        Self {
            claude_code: true,
            codex: true,
            ssh_agent: false,
            gpg_agent: false,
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
    /// `user.signingkey`: a GPG key id, or for SSH a public key (`key::ssh-ed25519 ...`)
    /// or a path inside the profile home.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_key: Option<String>,
    /// `gpg.format`: `openpgp`, `ssh` or `x509`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing_format: Option<String>,
    /// `commit.gpgsign` and `tag.gpgsign`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sign_commits: bool,
}

/// FR-093: a CLI tool whose configuration lives inside the profile home.
/// Each env var points at a path relative to the profile home.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolAdapter {
    pub name: String,
    #[serde(default)]
    pub env: std::collections::BTreeMap<String, String>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolAdapter>,
    /// Unix seconds (SRS 11.1). Absent in profiles written before 0.1.6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ProfileUpdate {
    pub description: Option<Option<String>>,
    pub default_policy: Option<String>,
    pub shell: Option<Option<String>>,
    pub git_user_name: Option<Option<String>>,
    pub git_user_email: Option<Option<String>>,
    pub git_signing_key: Option<Option<String>>,
    pub git_signing_format: Option<Option<String>>,
    pub git_sign_commits: Option<bool>,
    pub environment_set: Vec<(String, String)>,
    pub environment_unset: Vec<String>,
    pub claude_code: Option<bool>,
    pub codex: Option<bool>,
    pub ssh_agent: Option<bool>,
    pub gpg_agent: Option<bool>,
    pub copy_shell_config: Option<bool>,
}

/// A path that stays inside the profile home: relative, no `..`.
pub fn validate_home_relative(path: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    if path.is_empty() || p.is_absolute() {
        return Err(format!(
            "{path:?} must be a path relative to the profile home"
        ));
    }
    if p.components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(format!("{path:?} must not contain `..` or `.`"));
    }
    Ok(())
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
                ..GitProfileSettings::default()
            },
            credentials: Vec::new(),
            integrations: ProfileIntegrations::default(),
            shell_bootstrap: ProfileShellBootstrap::default(),
            tools: Vec::new(),
            created_at: Some(incog_domain::ids::unix_now()),
            updated_at: None,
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

    /// Checks what serde cannot: env names, signing format, tool paths.
    pub fn validate(&self) -> Result<(), String> {
        for (k, v) in &self.environment {
            incog_domain::redact::validate_env_entry(k, v)?;
        }
        if let Some(format) = &self.git.signing_format {
            if !matches!(format.as_str(), "openpgp" | "ssh" | "x509") {
                return Err(format!(
                    "git signing_format {format:?}: use openpgp, ssh or x509"
                ));
            }
        }
        let mut names = std::collections::HashSet::new();
        for tool in &self.tools {
            if tool.name.is_empty() || !names.insert(tool.name.as_str()) {
                return Err(format!("tool name {:?} is empty or repeated", tool.name));
            }
            if tool.env.is_empty() {
                return Err(format!("tool {}: give at least one VAR=path", tool.name));
            }
            for (var, path) in &tool.env {
                incog_domain::redact::validate_env_entry(var, path)?;
                validate_home_relative(path)
                    .map_err(|e| format!("tool {} {var}: {e}", tool.name))?;
            }
        }
        Ok(())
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
        if let Some(ref k) = patch.git_signing_key {
            self.git.signing_key = k.clone();
        }
        if let Some(ref f) = patch.git_signing_format {
            self.git.signing_format = f.clone();
        }
        if let Some(on) = patch.git_sign_commits {
            self.git.sign_commits = on;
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
        if let Some(on) = patch.gpg_agent {
            self.integrations.gpg_agent = on;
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

#[cfg(test)]
mod validation_tests {
    use super::*;

    #[test]
    fn rejects_bad_env_tools_and_signing_format() {
        let mut doc = ProfileDocument::new("work", None).unwrap();
        assert!(doc.validate().is_ok());
        doc.environment.insert("INCOG_PROFILE".into(), "x".into());
        assert!(doc.validate().is_err());
        doc.environment.clear();
        doc.environment.insert("GOOD_NAME".into(), "x".into());
        assert!(doc.validate().is_ok());
        doc.git.signing_format = Some("pgp".into());
        assert!(doc.validate().is_err());
        doc.git.signing_format = Some("ssh".into());
        for path in ["../x", "/etc", "a/../b", "./a", ""] {
            doc.tools = vec![ToolAdapter {
                name: "t".into(),
                env: [("T_DIR".to_string(), path.to_string())].into(),
            }];
            assert!(doc.validate().is_err(), "{path}");
        }
        doc.tools[0].env = [("T_DIR".to_string(), ".config/t".to_string())].into();
        assert!(doc.validate().is_ok());
    }
}
