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
            // Same code as a missing profile found while starting a session.
            CoreError::InvalidRequest(msg) if msg.starts_with("profile not found") => {
                ExitCode::Config.as_i32()
            }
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

static OPERATION: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

/// Names what the CLI is doing, so an error can say which operation failed.
pub fn set_operation(name: &'static str) {
    if let Ok(mut op) = OPERATION.lock() {
        *op = Some(name);
    }
}

pub fn current_operation() -> Option<&'static str> {
    OPERATION.lock().ok().and_then(|op| *op)
}

impl CoreError {
    /// Stable diagnostic id and a safe suggested action (SRS 15).
    pub fn diagnostic(&self) -> (&'static str, &'static str) {
        use incog_domain::DomainError as D;
        use incog_sandbox::SandboxError as S;
        match self {
            CoreError::InvalidRequest(msg) if msg.starts_with("session not found") => (
                "E-SESSION-NOT-FOUND",
                "list sessions with `incog sessions` (or `--all` for ended ones)",
            ),
            CoreError::InvalidRequest(msg) if msg.contains("is not running") => (
                "E-SESSION-ENDED",
                "nothing to close; `incog sessions --all` lists ended sessions",
            ),
            CoreError::InvalidRequest(msg) if msg.starts_with("profile not found") => (
                "E-PROFILE-NOT-FOUND",
                "list profiles with `incog profile list`",
            ),
            CoreError::InvalidRequest(msg) if msg.starts_with("profile name") => (
                "E-REQUEST",
                "use letters, digits, `-` and `_` (e.g. `work`, `client-a`)",
            ),
            CoreError::InvalidRequest(msg) if msg.starts_with("profile already exists") => (
                "E-PROFILE-EXISTS",
                "open it with `incog --profile NAME`, or choose another name; `incog profile list` shows them",
            ),
            CoreError::InvalidRequest(msg) if msg.starts_with("credential not found") => (
                "E-CREDENTIAL-NOT-FOUND",
                "list them with `incog profile credential list PROFILE`",
            ),
            CoreError::InvalidRequest(_) => ("E-REQUEST", "check the command with `incog --help`"),
            CoreError::Domain(D::PolicyValidation(_)) => (
                "E-POLICY-INVALID",
                "fix the policy file; `incog policy validate <name>` checks it",
            ),
            CoreError::Domain(D::AmbiguousPolicy(_)) => (
                "E-POLICY-AMBIGUOUS",
                "remove the overlapping allow/deny rules from the policy",
            ),
            CoreError::Domain(D::CapabilityUnavailable(_)) => (
                "E-KERNEL-CAPABILITY",
                "run `incog doctor`; use a policy that does not require this feature",
            ),
            CoreError::Domain(D::InvalidSessionTransition { .. }) | CoreError::Session(_) => {
                ("E-SESSION-STATE", "run `incog recover`, then try again")
            }
            CoreError::Sandbox(S::BackendUnavailable(_)) => (
                "E-SANDBOX-UNAVAILABLE",
                "run `incog doctor` and install or enable what it reports missing",
            ),
            CoreError::Sandbox(S::ValidationFailed(_)) => {
                ("E-SANDBOX-PLAN", "check the policy with `incog policy inspect <name>`")
            }
            CoreError::Sandbox(S::InitializationFailed(_)) => (
                "E-SANDBOX-INIT",
                "run `incog doctor`; check free space and permissions under ~/.local/share/incog",
            ),
            CoreError::Sandbox(S::ExecutionFailed(_)) => (
                "E-LAUNCH",
                "check that the command exists inside the session; `incog doctor` checks the sandbox",
            ),
            CoreError::Shell(_) => (
                "E-SHELL",
                "pass an installed shell with --shell, as a path or a name (zsh, bash, fish); `incog doctor` lists them",
            ),
            CoreError::Storage(_) => (
                "E-STORAGE",
                "check ~/.local/share/incog is writable; `incog recover` repairs stale sessions",
            ),
            CoreError::Cleanup(_) => (
                "E-CLEANUP",
                "run `incog recover` to finish cleanup of leftover temporary homes",
            ),
            CoreError::Process(_) => ("E-PROCESS", "run `incog sessions`, then `incog close <id>`"),
            CoreError::Profile(incog_profile::ProfileError::NotFound(_)) => {
                ("E-PROFILE-NOT-FOUND", "list profiles with `incog profile list`")
            }
            CoreError::Profile(_) => (
                "E-PROFILE",
                "fix the profile with `incog profile edit <name>` (it validates on save)",
            ),
            CoreError::ProfileLock(_) => (
                "E-PROFILE-LOCKED",
                "find the session with `incog sessions`, then `incog close ID`; or work in that session",
            ),
            CoreError::Credential(_) => (
                "E-CREDENTIAL",
                "check the reference with `incog profile credential list <profile>`",
            ),
        }
    }
}

/// Print a redacted error with its diagnostic id, the failed operation and a
/// suggested action, then exit with a stable code.
pub fn die(err: CoreError) -> ! {
    let (id, hint) = err.diagnostic();
    eprintln!("error[{id}]: {}", err.display_redacted());
    if let Some(op) = current_operation() {
        eprintln!("  operation: {op}");
    }
    eprintln!("  try: {hint}");
    tracing::debug!(event = "error", id, exit_code = err.exit_code());
    std::process::exit(err.exit_code());
}
