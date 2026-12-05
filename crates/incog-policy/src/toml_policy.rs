use serde::Deserialize;

use incog_domain::ids::PolicyId;
use incog_domain::policy::{FilesystemAccess, FilesystemDefault, FilesystemRule, SecurityPolicy};

#[derive(Debug, Deserialize)]
pub struct PolicyFile {
    /// File format version (NFR-033); absent means 1.
    #[serde(default)]
    pub version: Option<u32>,
    pub name: String,
    #[serde(default)]
    pub filesystem: FilesystemSection,
    #[serde(default)]
    pub network: NetworkSection,
    #[serde(default)]
    pub process: ProcessSection,
    #[serde(default)]
    pub limits: incog_domain::policy::ResourceLimits,
}

#[derive(Debug, Default, Deserialize)]
pub struct FilesystemSection {
    #[serde(default)]
    pub default: FilesystemDefaultToml,
    #[serde(default)]
    pub rules: Vec<RuleToml>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilesystemDefaultToml {
    #[default]
    Allow,
    Deny,
}

impl From<FilesystemDefaultToml> for FilesystemDefault {
    fn from(value: FilesystemDefaultToml) -> Self {
        match value {
            FilesystemDefaultToml::Allow => FilesystemDefault::Allow,
            FilesystemDefaultToml::Deny => FilesystemDefault::Deny,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RuleToml {
    pub path: String,
    pub access: AccessToml,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessToml {
    Deny,
    Read,
    #[serde(alias = "read-write")]
    ReadWrite,
}

impl From<AccessToml> for FilesystemAccess {
    fn from(value: AccessToml) -> Self {
        match value {
            AccessToml::Deny => FilesystemAccess::Deny,
            AccessToml::Read => FilesystemAccess::Read,
            AccessToml::ReadWrite => FilesystemAccess::ReadWrite,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct NetworkSection {
    #[serde(default)]
    pub mode: NetworkModeToml,
    /// `mode = "restricted"`: TCP ports the session may connect to.
    #[serde(default)]
    pub allow_tcp_ports: Vec<u16>,
    /// `mode = "restricted"`: hosts the session may reach, through Incog's
    /// proxy (`github.com`, `*.npmjs.org`). Empty: limit by port only.
    #[serde(default)]
    pub allow_domains: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkModeToml {
    #[default]
    Host,
    Disabled,
    Restricted,
}

#[derive(Debug, Default, Deserialize)]
pub struct ProcessSection {
    #[serde(default)]
    pub new_privileges: bool,
    #[serde(default)]
    pub allow_ssh_agent: bool,
    #[serde(default)]
    pub allow_gpg_agent: bool,
    #[serde(default = "default_sanitize_host_env")]
    pub sanitize_host_env: bool,
    #[serde(default)]
    pub landlock: incog_domain::policy::HardeningMode,
    #[serde(default)]
    pub seccomp: incog_domain::policy::HardeningMode,
}

pub fn policy_from_toml(document: &PolicyFile) -> SecurityPolicy {
    let rules = document
        .filesystem
        .rules
        .iter()
        .map(|r| FilesystemRule {
            path: r.path.clone(),
            access: r.access.clone().into(),
        })
        .collect();

    SecurityPolicy {
        id: PolicyId::new_v4(),
        name: document.name.clone(),
        filesystem_default: document.filesystem.default.into(),
        filesystem_rules: rules,
        network_disabled: matches!(document.network.mode, NetworkModeToml::Disabled),
        no_new_privileges: !document.process.new_privileges,
        allow_ssh_agent: document.process.allow_ssh_agent,
        allow_gpg_agent: document.process.allow_gpg_agent,
        sanitize_host_env: document.process.sanitize_host_env,
        enforce_landlock: document.process.landlock,
        enforce_seccomp: document.process.seccomp,
        allowed_tcp_ports: matches!(document.network.mode, NetworkModeToml::Restricted)
            .then(|| document.network.allow_tcp_ports.clone()),
        allowed_domains: (matches!(document.network.mode, NetworkModeToml::Restricted)
            && !document.network.allow_domains.is_empty())
        .then(|| {
            document
                .network
                .allow_domains
                .iter()
                .filter_map(|d| incog_domain::netrule::normalize_domain_pattern(d).ok())
                .collect()
        }),
        limits: document.limits.clone(),
    }
}

fn default_sanitize_host_env() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use incog_domain::policy::HardeningMode;
    #[test]
    fn hardening_modes_and_legacy_boolean_are_explicit() {
        let document: PolicyFile =
            toml::from_str("name = 'test'\n[process]\nlandlock = true\nseccomp = 'best_effort'")
                .unwrap();
        let policy = policy_from_toml(&document);
        assert_eq!(policy.enforce_landlock, HardeningMode::Required);
        assert_eq!(policy.enforce_seccomp, HardeningMode::BestEffort);
        assert!(
            toml::from_str::<PolicyFile>("name = 'bad'\n[process]\nlandlock = 'typo'").is_err()
        );
    }
}
