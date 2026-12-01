//! Allowlist-oriented environment builder (HOME, XDG, PATH, TERM, etc.).

pub mod prompt;
pub mod shell;
pub mod xdg;

pub use prompt::write_prompt_files;
pub use shell::{ShellError, detect_user_shell, resolve_shell};
pub use xdg::{EnvError, bootstrap_ephemeral_home};