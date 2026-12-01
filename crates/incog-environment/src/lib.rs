//! Allowlist-oriented environment builder (HOME, XDG, PATH, TERM, etc.).

pub mod prompt;
pub mod shell;
pub mod xdg;

pub use prompt::{write_minimal_shell_rc, write_prompt_files};
pub use shell::{detect_user_shell, resolve_shell, ShellError};
pub use xdg::{bootstrap_ephemeral_home, EnvError};
