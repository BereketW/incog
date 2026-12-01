use incog_domain::{redact::redact_text, ExitCode};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Domain(#[from] incog_domain::error::DomainError),

    #[error(transparent)]
    Session(#[from] incog_session::SessionError),

    #[error(transparent)]
    Sandbox(#[from] incog_sandbox::SandboxError),

    #[error(transparent)]
    Shell(#[from] incog_environment::ShellError),

    #[error("{0}")]
    InvalidRequest(String),

    #[error(transparent)]
    Storage(#[from] incog_storage::StorageError),

    #[error(transparent)]
    Cleanup(#[from] incog_cleanup::CleanupError),

    #[error(transparent)]
    Process(#[from] incog_process::ProcessError),

    #[error(transparent)]
    Profile(#[from] incog_profile::ProfileError),

    #[error(transparent)]
    ProfileLock(#[from] incog_profile::LockError),

    #[error(transparent)]
    Credential(#[from] incog_credentials::CredentialError),
}

impl CoreError {
    /// Stable exit code for the CLI (NFR-034).
    pub fn exit_code(&self) -> i32 {
        match self {
            CoreError::InvalidRequest(_) => ExitCode::Usage.as_i32(),
            CoreError::Domain(e) => match e {
                incog_domain::DomainError::PolicyValidation(_)
                | incog_domain::DomainError::AmbiguousPolicy(_) => ExitCode::Policy.as_i32(),
                incog_domain::DomainError::CapabilityUnavailable(_) => ExitCode::Sandbox.as_i32(),
                incog_domain::DomainError::InvalidSessionTransition { .. } => {
                    ExitCode::Session.as_i32()
                }
            },
            CoreError::Sandbox(e) => match e {
                incog_sandbox::SandboxError::BackendUnavailable(_) => ExitCode::Sandbox.as_i32(),
                incog_sandbox::SandboxError::ValidationFailed(_) => ExitCode::Policy.as_i32(),
                _ => ExitCode::Sandbox.as_i32(),
            },
            CoreError::ProfileLock(_) | CoreError::Session(_) => ExitCode::Session.as_i32(),
            CoreError::Profile(_)
            | CoreError::Credential(_)
            | CoreError::Storage(_)
            | CoreError::Cleanup(_) => ExitCode::Config.as_i32(),
            CoreError::Shell(_) | CoreError::Process(_) => ExitCode::General.as_i32(),
        }
    }

    /// User-facing message with secrets redacted (FR-102).
    pub fn display_redacted(&self) -> String {
        redact_text(&self.to_string())
    }
}

/// Print a redacted error and exit with a stable code.
pub fn die(err: CoreError) -> ! {
    eprintln!("error: {}", err.display_redacted());
    std::process::exit(err.exit_code());
}
