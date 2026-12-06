mod launch;

use std::path::PathBuf;

use incog_domain::sandbox::SandboxPlan;
use incog_environment::bootstrap_ephemeral_home;
use tempfile::Builder;
use tracing::instrument;

use crate::error::SandboxError;
use crate::traits::{
    ChildProcess, CommandSpec, PreparedSandbox, SandboxBackend, SandboxCapabilities,
    ValidationReport,
};

pub use launch::{bubblewrap_path, bubblewrap_smoke, incog_exec_path};

#[derive(Debug, Default)]
pub struct BubblewrapBackend {
    capabilities: SandboxCapabilities,
}

impl BubblewrapBackend {
    pub fn new() -> Self {
        Self {
            capabilities: SandboxCapabilities {
                user_namespaces: true,
                mount_namespaces: true,
                ..SandboxCapabilities::default()
            },
        }
    }
}

impl SandboxBackend for BubblewrapBackend {
    fn capabilities(&self) -> SandboxCapabilities {
        self.capabilities.clone()
    }

    #[instrument(skip(self, plan))]
    fn validate(&self, plan: &SandboxPlan) -> Result<ValidationReport, SandboxError> {
        if plan.effective_policy.name.is_empty() {
            return Err(SandboxError::ValidationFailed(
                "policy name is required".into(),
            ));
        }
        if bubblewrap_path().is_none() {
            return Err(SandboxError::BackendUnavailable(
                "`bwrap` (bubblewrap) not found in PATH; install bubblewrap".into(),
            ));
        }
        for mount in &plan.mounts {
            let path = std::path::Path::new(&mount.host);
            if !path.exists() {
                return Err(SandboxError::ValidationFailed(format!(
                    "mount source does not exist: {}",
                    path.display()
                )));
            }
        }
        if plan.filesystem_default_deny && plan.mounts.is_empty() {
            return Err(SandboxError::ValidationFailed(
                "restrictive policy has no filesystem mounts".into(),
            ));
        }
        let needs_exec = plan.effective_policy.no_new_privileges
            || plan.effective_policy.enforce_landlock.enabled()
            || plan.effective_policy.enforce_seccomp.enabled();
        if needs_exec && incog_exec_path().is_none() {
            return Err(SandboxError::ValidationFailed(
                "incog-exec helper missing; required for process hardening".into(),
            ));
        }
        let mut warnings = Vec::new();
        let policy = &plan.effective_policy;
        if policy.enforce_landlock.enabled() && crate::landlock::abi_version().is_none() {
            if policy.enforce_landlock.required() {
                return Err(SandboxError::ValidationFailed(
                    "required Landlock is unavailable".into(),
                ));
            }
            warnings.push(
                "policy requests Landlock but this kernel has no Landlock ABI; \
                 mount namespaces only (see `incog doctor`)"
                    .into(),
            );
        }
        if policy.enforce_seccomp.enabled() && !crate::seccomp::kernel_supports_basic_filter() {
            if policy.enforce_seccomp.required() {
                return Err(SandboxError::ValidationFailed(
                    "required seccomp filter cannot be installed".into(),
                ));
            }
            warnings.push(
                "policy requests seccomp but the kernel probe failed; syscall filter not applied"
                    .into(),
            );
        }
        Ok(ValidationReport { warnings })
    }

    fn prepare(&self, plan: &SandboxPlan) -> Result<PreparedSandbox, SandboxError> {
        let policy = &plan.effective_policy;
        let mut exec_helper = None;
        let mut theme_mounts = Vec::new();
        let (home, session_home) = if plan.ephemeral {
            let dir = Builder::new()
                .prefix("incog-")
                .tempdir()
                .map_err(|e| SandboxError::InitializationFailed(e.to_string()))?;
            let home = dir.path().to_path_buf();
            let session_id = plan
                .session_marker_id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            bootstrap_ephemeral_home(&home, &session_id)
                .map_err(|e| SandboxError::InitializationFailed(e.to_string()))?;
            if plan.ephemeral_shell_theme {
                // Host theme/plugins, read-only; the host .zshrc itself never enters.
                if let Some(host_home) = std::env::var_os("HOME").map(PathBuf::from) {
                    if incog_environment::write_incognito_theme_rc(&home, &host_home)
                        .map_err(|e| SandboxError::InitializationFailed(e.to_string()))?
                    {
                        theme_mounts = incog_environment::incognito_theme_mounts(&home, &host_home)
                            .map_err(|e| SandboxError::InitializationFailed(e.to_string()))?;
                    }
                }
            }
            incog_environment::write_prompt_files(&home, "ephemeral", "incognito")
                .and_then(|()| incog_environment::write_minimal_shell_rc(&home))
                .map_err(|e| SandboxError::InitializationFailed(e.to_string()))?;
            if policy.no_new_privileges
                || policy.enforce_landlock.enabled()
                || policy.enforce_seccomp.enabled()
                || policy.allowed_tcp_ports.is_some()
                || policy.allowed_domains.is_some()
            {
                exec_helper = incog_exec_path();
            }
            if plan.keep_ephemeral_home {
                // `cleanup_on_exit = false`: the directory outlives the session.
                let _ = dir.keep();
                (home.clone(), None)
            } else {
                (home.clone(), Some(dir))
            }
        } else if let Some(ref path) = plan.isolated_home {
            (PathBuf::from(path), None)
        } else {
            let home = std::env::var("HOME").map(PathBuf::from).map_err(|_| {
                SandboxError::InitializationFailed("HOME is not set; cannot prepare sandbox".into())
            })?;
            (home, None)
        };

        Ok(PreparedSandbox {
            backend_tag: "bubblewrap".into(),
            home,
            ephemeral: plan.ephemeral,
            no_new_privileges: policy.no_new_privileges,
            filesystem_default_deny: plan.filesystem_default_deny,
            mounts: plan.mounts.iter().cloned().chain(theme_mounts).collect(),
            network_disabled: plan.network_disabled,
            session_id: plan.session_marker_id.clone(),
            exec_helper,
            _session_home: session_home,
            extra_env: plan
                .extra_env
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            persistent_profile: plan.isolated_home.is_some() && !plan.ephemeral,
            allow_ssh_agent: policy.allow_ssh_agent,
            allow_gpg_agent: policy.allow_gpg_agent,
            sanitize_host_env: policy.sanitize_host_env,
            enforce_landlock: policy.enforce_landlock.enabled()
                && (policy.enforce_landlock.required() || crate::landlock::is_available()),
            enforce_seccomp: policy.enforce_seccomp.enabled()
                && (policy.enforce_seccomp.required()
                    || crate::seccomp::kernel_supports_basic_filter()),
            landlock_required: policy.enforce_landlock.required(),
            seccomp_required: policy.enforce_seccomp.required(),
            launch_cwd: plan.launch_cwd.as_ref().map(std::path::PathBuf::from),
            masked_paths: plan.masked_paths.iter().map(PathBuf::from).collect(),
            // With a host allow-list the ports are the proxy's to enforce;
            // the session has no route out, so no Landlock port rules.
            allowed_tcp_ports: if plan.network_disabled || policy.allowed_domains.is_some() {
                None
            } else {
                policy.allowed_tcp_ports.clone()
            },
            net_proxy: if plan.network_disabled {
                None
            } else {
                policy.allowed_domains.clone().map(|domains| {
                    crate::netproxy::ProxyRules::new(domains, policy.allowed_tcp_ports.as_deref())
                })
            },
            limits: policy.limits.clone(),
            max_age: plan.max_age_secs.map(std::time::Duration::from_secs),
            idle_timeout: plan.idle_timeout_secs.map(std::time::Duration::from_secs),
            on_spawn: None,
        })
    }

    fn execute(
        &self,
        prepared: PreparedSandbox,
        command: CommandSpec,
    ) -> Result<ChildProcess, SandboxError> {
        let (pid, exit_code) = launch::run_interactive(&prepared, &command)?;
        Ok(ChildProcess { pid, exit_code })
    }
}
