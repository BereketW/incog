//! Backend-independent sandbox enforcement.

pub mod bubblewrap;
pub mod doctor;
pub mod env_filter;
pub mod error;
pub mod harden;
pub mod landlock;
pub mod netproxy;
pub mod seccomp;
pub mod traits;

pub use error::SandboxError;
pub use traits::{SandboxBackend, SandboxCapabilities};
