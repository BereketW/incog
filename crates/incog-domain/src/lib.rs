//! Domain layer: sessions, profiles, policies, and sandbox plans.
//! Must not depend on Bubblewrap, SQLite, or terminal implementations.

pub mod credentials;
pub mod error;
pub mod exit;
pub mod format;
pub mod ids;
pub mod netrule;
pub mod policy;
pub mod profile;
pub mod redact;
pub mod sandbox;
pub mod session;

pub use credentials::CredentialReference;
pub use error::DomainError;
pub use exit::ExitCode;
pub use ids::{PolicyId, ProfileId, SessionId};
pub use policy::SecurityPolicy;
pub use profile::Profile;
pub use redact::{is_sensitive_env_key, redact_text};
pub use sandbox::SandboxPlan;
pub use session::{Session, SessionLifecycleState, SessionType};
