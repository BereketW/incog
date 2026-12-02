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
    add_profile_credential, create_profile, create_profile_with_options, delete_profile,
    import_profile_shell_config, list_profile_credentials, list_profiles, profile_runtime_env,
    remove_profile_credential, remove_profile_tool, set_profile_tool, show_profile, update_profile,
};
pub use recovery::{recover_interrupted_sessions, RecoveryReport};
pub use session_service::{CreateSessionRequest, SessionResult, SessionService};
pub use sessions::{find_session, list_active_sessions, list_recent_sessions};
