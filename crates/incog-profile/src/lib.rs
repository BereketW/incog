//! Identity profiles: TOML definitions and managed homes (SAD §9).

mod document;
mod lock;
mod paths;
mod shell_bootstrap;

mod store;

pub mod testing;

pub use document::{
    validate_home_relative, GitProfileSettings, ProfileDocument, ProfileIntegrations,
    ProfileShellBootstrap, ProfileUpdate, ShellBootstrapMode, ToolAdapter,
};
pub use incog_environment::shell_runtime_mounts;
pub use lock::{LockError, ProfileLock};
pub use paths::{profile_config_path, profile_data_root, profile_home, validate_profile_name};
pub use shell_bootstrap::{import_host_shell_config, upgrade_starter_zshrc};
pub use store::{ProfileError, ProfileStore, ProfileSummary};
