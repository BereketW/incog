use thiserror::Error;

#[derive(Debug, Error)]
pub enum SandboxError {
    #[error("sandbox backend not available: {0}")]
    BackendUnavailable(String),

    #[error("plan validation failed: {0}")]
    ValidationFailed(String),

    #[error("sandbox initialization failed: {0}")]
    InitializationFailed(String),

    #[error("execution failed: {0}")]
    ExecutionFailed(String),
}
