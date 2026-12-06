//! Integration adapters; all permissions flow through the policy engine.
//!
//! Layers:
//! - `detection` — what is installed on the host
//! - `profile` — per-profile bootstrap and runtime env
//! - `execution` — sandbox mounts and env applied at session start
//! - `inspect` — resolved binary, mounts, and effective configuration

pub mod bootstrap;
pub mod claude;
pub mod claude_import;
pub mod claude_workspaces;
pub mod codex;
pub mod detection;
pub mod execution;
pub mod git;
pub mod inspect;
pub mod model;
pub mod pkgtools;
pub mod profile;
pub mod profile_status;
pub mod ssh;
mod util;

pub use bootstrap::IntegrationBootstrapOptions;
pub use claude_import::{
    claude_project_dir_name, describe_import_item, host_claude_config_dir, import_claude_workspace,
    ClaudeImportOptions, ClaudeImportReport, ImportItem,
};
pub use claude_workspaces::workspace_mounts_for_profile;
pub use detection::{find_probe, probe_host_integrations};
pub use execution::tool_execution_mounts;
pub use inspect::{inspect_for_profile, inspect_integration};
pub use model::{
    adapter_spec, parse_tool_name, AdapterSpec, IntegrationAvailability, IntegrationId,
    IntegrationInspectReport, IntegrationProbe, MountLine,
};
pub use profile::{bootstrap_profile_integrations, runtime_env_for_profile};
pub use profile_status::{status_for_profile_home, ProfileIntegrationStatus};

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn bootstrap_separates_claude_and_codex_trees() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().join("home");
        bootstrap_profile_integrations(&home, IntegrationBootstrapOptions::all_enabled())
            .expect("bootstrap");
        assert!(claude::profile_config_dir(&home).is_dir());
        assert!(codex::profile_codex_home(&home).is_dir());
        let env = runtime_env_for_profile(&home, IntegrationBootstrapOptions::all_enabled());
        assert!(env.iter().any(|(k, _)| k == claude::ENV_CONFIG_DIR));
        assert!(env.iter().any(|(k, _)| k == codex::ENV_HOME));
        for (_, v) in env {
            assert!(v.starts_with(home.to_string_lossy().as_ref()));
        }
    }
}
