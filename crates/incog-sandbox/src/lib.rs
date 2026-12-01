//! Backend-independent sandbox enforcement.

pub mod bubblewrap;
pub mod doctor;
pub mod env_filter;
pub mod harden;
pub mod error;
pub mod landlock;
pub mod seccomp;
pub mod traits;

pub use error::SandboxError;
pub use traits::{SandboxBackend, SandboxCapabilities};