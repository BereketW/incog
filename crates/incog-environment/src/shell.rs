use std::ffi::OsString;
use std::path::{Path, PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ShellError {
    #[error("no usable shell found (set SHELL or install bash/zsh)")]
    NotFound,
    #[error("--shell {0}: not found or not executable")]
    NotExecutable(String),
}

/// Resolve the user's interactive shell: `SHELL`, then `/etc/passwd`, then `/bin/bash`.
pub fn detect_user_shell() -> Result<PathBuf, ShellError> {
    if let Ok(shell) = std::env::var("SHELL") {
        let path = PathBuf::from(&shell);
        if path.is_executable() {
            return Ok(path);
        }
    }

    if let Some(shell) = shell_from_passwd() {
        if shell.is_executable() {
            return Ok(shell);
        }
    }

    for fallback in ["/bin/bash", "/bin/zsh", "/bin/sh"] {
        let path = PathBuf::from(fallback);
        if path.is_executable() {
            return Ok(path);
        }
    }

    Err(ShellError::NotFound)
}

pub fn resolve_shell(explicit: Option<OsString>) -> Result<PathBuf, ShellError> {
    match explicit {
        Some(s) => {
            let path = PathBuf::from(&s);
            if path.is_executable() {
                return Ok(path);
            }
            // A bare name (`--shell fish`): look it up on PATH.
            if path.components().count() == 1 {
                if let Some(found) = std::env::var_os("PATH").and_then(|dirs| {
                    std::env::split_paths(&dirs)
                        .map(|d| d.join(&path))
                        .find(|p| p.is_executable())
                }) {
                    return Ok(found);
                }
            }
            Err(ShellError::NotExecutable(s.to_string_lossy().into_owned()))
        }
        None => detect_user_shell(),
    }
}

fn current_uid() -> u32 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find_map(|line| {
                let mut parts = line.split_whitespace();
                match (parts.next(), parts.next()) {
                    (Some("Uid:"), Some(uid)) => uid.parse().ok(),
                    _ => None,
                }
            })
        })
        .unwrap_or(0)
}

fn shell_from_passwd() -> Option<PathBuf> {
    let uid = current_uid();
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    for line in passwd.lines() {
        let mut fields = line.split(':');
        let _name = fields.next()?;
        let _pass = fields.next()?;
        let user_uid: u32 = fields.next()?.parse().ok()?;
        let _gid = fields.next()?;
        let _gecos = fields.next()?;
        let _dir = fields.next()?;
        let shell = fields.next()?;
        if user_uid == uid && !shell.is_empty() {
            return Some(PathBuf::from(shell));
        }
    }
    None
}

trait IsExecutable {
    fn is_executable(&self) -> bool;
}

impl IsExecutable for Path {
    fn is_executable(&self) -> bool {
        self.is_file() && {
            use std::os::unix::fs::PermissionsExt;
            self.metadata()
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        }
    }
}
