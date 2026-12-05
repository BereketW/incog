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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HardeningMode {
    #[default]
    Off,
    BestEffort,
    Required,
}
impl HardeningMode {
    pub fn enabled(self) -> bool {
        self != Self::Off
    }
    pub fn required(self) -> bool {
        self == Self::Required
    }
}
impl<'de> Deserialize<'de> for HardeningMode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Legacy(bool),
            Mode(String),
        }
        match Value::deserialize(deserializer)? {
            Value::Legacy(false) => Ok(Self::Off),
            Value::Legacy(true) => Ok(Self::Required),
            Value::Mode(s) => match s.as_str() {
                "off" => Ok(Self::Off),
                "best_effort" => Ok(Self::BestEffort),
                "required" => Ok(Self::Required),
                _ => Err(serde::de::Error::custom(
                    "expected off, best_effort, or required",
                )),
            },
        }
    }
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
    /// Forward the host gpg-agent's restricted socket (signing only).
    #[serde(default)]
    pub allow_gpg_agent: bool,
    /// Strip sensitive host environment variables (default on, AC-011).
    #[serde(default = "default_sanitize_host_env")]
    pub sanitize_host_env: bool,
    /// Apply Landlock inside the sandbox (restricted policies).
    #[serde(default)]
    pub enforce_landlock: HardeningMode,
    /// Apply seccomp syscall filter inside the sandbox.
    #[serde(default)]
    pub enforce_seccomp: HardeningMode,
    /// Restricted network (FR-083): `Some(ports)` allows outgoing TCP only to
    /// these ports and no TCP listening, enforced with Landlock (Linux 6.7+).
    #[serde(default)]
    pub allowed_tcp_ports: Option<Vec<u16>>,
    /// Restricted network by host (`[network] allow_domains`): `Some(hosts)`
    /// gives the session its own empty network namespace whose only way out
    /// is Incog's filtering proxy, which connects to these hosts only, on the
    /// `allowed_tcp_ports` (default 80 and 443). Patterns are normalized.
    #[serde(default)]
    pub allowed_domains: Option<Vec<String>>,
    /// Resource limits (FR-068).
    #[serde(default)]
    pub limits: ResourceLimits,
}

/// Per-session resource limits. Processes, memory and CPU use a systemd user
/// scope (cgroup); open files use `RLIMIT_NOFILE`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceLimits {
    #[serde(default)]
    pub max_processes: Option<u32>,
    #[serde(default)]
    pub max_memory_mb: Option<u64>,
    /// 100 = one full core.
    #[serde(default)]
    pub max_cpu_percent: Option<u32>,
    #[serde(default)]
    pub max_open_files: Option<u64>,
}

impl ResourceLimits {
    /// Limits that need a cgroup (systemd scope).
    pub fn needs_scope(&self) -> bool {
        self.max_processes.is_some()
            || self.max_memory_mb.is_some()
            || self.max_cpu_percent.is_some()
    }

    pub fn is_empty(&self) -> bool {
        !self.needs_scope() && self.max_open_files.is_none()
    }
}

fn default_sanitize_host_env() -> bool {
    true
}
