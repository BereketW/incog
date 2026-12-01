//! Allowlist-oriented environment builder (HOME, XDG, PATH, TERM, etc.).

pub mod incognito_theme;
pub mod prompt;
pub mod shell;
mod shell_mounts;
pub mod xdg;

pub use incognito_theme::write_incognito_theme_rc;
pub use prompt::{write_minimal_shell_rc, write_prompt_files};
pub use shell::{detect_user_shell, resolve_shell, ShellError};
pub use shell_mounts::shell_runtime_mounts;
pub use xdg::{bootstrap_ephemeral_home, EnvError};
