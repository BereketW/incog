use incog_domain::sandbox::{MountSpec, SandboxPlan};

use crate::bubblewrap::BubblewrapBackend;
use crate::error::SandboxError;

#[derive(Debug, Clone, Default)]
pub struct SandboxCapabilities {
    pub user_namespaces: bool,
    pub mount_namespaces: bool,
    pub landlock: bool,
    pub seccomp: bool,
    pub network_namespaces: bool,
}

pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    /// When true, do not add interactive shell flags.
    pub non_interactive: bool,
}

pub struct ValidationReport {
    pub warnings: Vec<String>,
}

pub struct PreparedSandbox {
    pub backend_tag: String,
    pub home: std::path::PathBuf,
    pub ephemeral: bool,
    pub no_new_privileges: bool,
    pub filesystem_default_deny: bool,
    pub mounts: Vec<MountSpec>,
    pub network_disabled: bool,
    pub session_id: Option<String>,
    /// Helper binary copied into ephemeral home (visible inside the sandbox).
    pub exec_helper: Option<std::path::PathBuf>,
    /// Holds ephemeral `$HOME` until the sandbox child exits.
    pub(crate) _session_home: Option<tempfile::TempDir>,
    pub extra_env: Vec<(String, String)>,
    /// Persistent managed profile home (history + dotfiles kept in profile tree).
    pub persistent_profile: bool,
    pub allow_ssh_agent: bool,
    pub allow_gpg_agent: bool,
    pub sanitize_host_env: bool,
    pub enforce_landlock: bool,
    pub enforce_seccomp: bool,
    pub landlock_required: bool,
    pub seccomp_required: bool,
    pub launch_cwd: Option<std::path::PathBuf>,
    /// `deny` rule paths, masked after every other mount.
    pub masked_paths: Vec<std::path::PathBuf>,
    /// Restricted network: outgoing TCP only to these ports.
    pub allowed_tcp_ports: Option<Vec<u16>>,
    /// Host allow-list: the session gets its own network namespace and
    /// reaches out only through Incog's filtering proxy.
    pub net_proxy: Option<crate::netproxy::ProxyRules>,
    pub limits: incog_domain::policy::ResourceLimits,
    pub max_age: Option<std::time::Duration>,
    pub idle_timeout: Option<std::time::Duration>,
    /// Called with the sandbox PID once it is spawned; an error stops the
    /// session. The application layer uses it to record the session as running.
    pub on_spawn: Option<SpawnHook>,
}

pub type SpawnHook = Box<dyn Fn(u32) -> Result<(), String> + Send>;

pub struct ChildProcess {
    pub pid: u32,
    pub exit_code: i32,
}

pub trait SandboxBackend: Send + Sync {
    fn capabilities(&self) -> SandboxCapabilities;

    fn validate(&self, plan: &SandboxPlan) -> Result<ValidationReport, SandboxError>;

    fn prepare(&self, plan: &SandboxPlan) -> Result<PreparedSandbox, SandboxError>;

    fn execute(
        &self,
        prepared: PreparedSandbox,
        command: CommandSpec,
    ) -> Result<ChildProcess, SandboxError>;
}

pub fn default_backend() -> BubblewrapBackend {
    BubblewrapBackend::new()
}
