//! Git identity scoped to a profile home (FR-089).

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::util::detect_in_path;

#[derive(Debug, Error)]
pub enum GitAdapterError {
    #[error("{0}")]
    Io(String),
}

#[derive(Debug, Clone, Default)]
pub struct GitIdentity {
    pub user_name: Option<String>,
    pub user_email: Option<String>,
}

/// Writes `~/.gitconfig` inside the profile home (never the host config).
pub fn write_profile_git_config(
    home: &Path,
    settings: &GitIdentity,
) -> Result<(), GitAdapterError> {
    if settings.user_name.is_none() && settings.user_email.is_none() {
        return Ok(());
    }
    let mut body = String::from("[user]\n");
    if let Some(name) = &settings.user_name {
        body.push_str(&format!("    name = {}\n", quote_config(name)));
    }
    if let Some(email) = &settings.user_email {
        body.push_str(&format!("    email = {}\n", quote_config(email)));
    }
    body.push_str("\n[init]\n    defaultBranch = main\n");
    let path = home.join(".gitconfig");
    std::fs::write(&path, body).map_err(|e| GitAdapterError::Io(e.to_string()))?;
    Ok(())
}

pub fn detect_binary() -> Option<PathBuf> {
    detect_in_path(&["git"])
}

pub fn runtime_env(home: &Path) -> Vec<(String, String)> {
    vec![(
        "GIT_CONFIG_GLOBAL".into(),
        home.join(".gitconfig").display().to_string(),
    )]
}
fn quote_config(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('\u{8}', "\\b");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_reads_quoted_unicode_identity() {
        let tmp = tempfile::TempDir::new().unwrap();
        let name = "Birat ሰላም \"quoted\"\nnext\tline\\path";
        write_profile_git_config(
            tmp.path(),
            &GitIdentity {
                user_name: Some(name.into()),
                user_email: None,
            },
        )
        .unwrap();
        let out = std::process::Command::new("git")
            .args(["config", "--file"])
            .arg(tmp.path().join(".gitconfig"))
            .args(["--get", "user.name"])
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(String::from_utf8(out.stdout).unwrap(), format!("{name}\n"));
    }
}
