//! Application layer use cases (CreateSession, TerminateSession, etc.).

pub mod close;
pub mod doctor;
pub mod error;
pub mod integrations;
pub mod profile_service;
pub mod recovery;
pub mod session_service;
pub mod sessions;

pub use close::{close_all_sessions, close_session, resolve_supervisor_pid};
pub use doctor::{print_doctor, run_doctor};
pub use error::{die as die_error, set_operation, CoreError};
pub use incog_profile::ProfileUpdate;
pub use integrations::{
    import_claude_workspace_to_profile, inspect_tool, list_host_integrations,
    list_profile_integrations,
};
pub use profile_service::{
    add_profile_command_credential, add_profile_credential, create_profile,
    create_profile_with_options, delete_profile, import_profile_shell_config,
    list_profile_credentials, list_profiles, profile_runtime_env, remove_profile_credential,
    remove_profile_tool, set_profile_tool, show_profile, update_profile,
};
pub use recovery::{recover_interrupted_sessions, RecoveryReport};
pub use session_service::{CreateSessionRequest, SessionDetails, SessionResult, SessionService};
pub use sessions::{find_session, list_active_sessions, list_recent_sessions};

/// Ports a host allow-list policy permits through the proxy.
pub fn netproxy_ports(policy_ports: Option<&[u16]>) -> Vec<u16> {
    incog_sandbox::netproxy::ProxyRules::new(Vec::new(), policy_ports).ports
}

/// Policy loading and compilation, for the CLI (SAD 14: CLI → core).
pub mod policy {
    pub use incog_policy::{
        compile_policy, list_policy_names, load_config, load_policy_by_name, policy_text,
        resolve_policy_path, validate_deny_vs_mounts, DefaultNetwork, IncogConfig,
        BUILTIN_POLICIES,
    };
}

/// Profile types and paths, for the CLI.
pub mod profile {
    pub use incog_profile::{
        profile_config_path, validate_home_relative, validate_profile_name, ProfileDocument,
        ShellBootstrapMode, ToolAdapter,
    };

    pub fn home_path(name: &str) -> std::path::PathBuf {
        incog_profile::ProfileStore::home_path(name)
    }
}

/// Tool integration types, for the CLI.
pub mod tools {
    pub use incog_adapters::{
        adapter_spec, describe_import_item, AdapterSpec, ClaudeImportOptions, ClaudeImportReport,
        IntegrationAvailability, IntegrationId, IntegrationInspectReport, IntegrationProbe,
    };
    pub use incog_credentials::list_import_block_reason;
}

/// The sandbox program in use, for `incog version`.
pub fn sandbox_backend_path() -> Option<std::path::PathBuf> {
    incog_sandbox::bubblewrap::bubblewrap_path()
}

/// Session records, for the CLI.
pub mod storage {
    pub use incog_storage::SessionRecord;
}

/// What sessions get from the host's shell setup, for messages.
pub fn host_shell_summary() -> Option<String> {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    incog_environment::host_shell_summary(&home)
}
