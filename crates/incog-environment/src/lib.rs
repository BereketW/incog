//! Allowlist-oriented environment builder (HOME, XDG, PATH, TERM, etc.).

pub mod incognito_theme;
pub mod prompt;
pub mod shell;
mod shell_mounts;
pub mod xdg;

pub use incognito_theme::{
    host_shell_summary, incognito_theme_mounts, profile_has_own_omz, remove_profile_host_theme,
    shared_identity_paths, write_incognito_theme_rc, write_profile_host_theme, KNOWN_PLUGIN_FILES,
    PROFILE_HOST_THEME,
};
pub use prompt::{write_minimal_shell_rc, write_prompt_files, POSIX_ENV_FILE};
pub use shell::{detect_user_shell, resolve_shell, ShellError};
pub use shell_mounts::shell_runtime_mounts;
pub use xdg::{bootstrap_ephemeral_home, EnvError};
