use thiserror::Error;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid session state transition: {from} -> {to}")]
    InvalidSessionTransition { from: String, to: String },

    #[error("policy validation failed: {0}")]
    PolicyValidation(String),

    #[error("ambiguous policy configuration: {0}")]
    AmbiguousPolicy(String),

    #[error("mandatory security restriction unavailable: {0}")]
    CapabilityUnavailable(String),
}
