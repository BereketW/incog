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
    pub signing_key: Option<String>,
    pub signing_format: Option<String>,
    pub sign_commits: bool,
}

/// Writes `~/.gitconfig` inside the profile home (never the host config).
pub fn write_profile_git_config(
    home: &Path,
    settings: &GitIdentity,
) -> Result<(), GitAdapterError> {
    if settings.user_name.is_none()
        && settings.user_email.is_none()
        && settings.signing_key.is_none()
        && !settings.sign_commits
    {
        return Ok(());
    }
    let mut body = String::from("[user]\n");
    if let Some(name) = &settings.user_name {
        body.push_str(&format!("    name = {}\n", quote_config(name)));
    }
    if let Some(email) = &settings.user_email {
        body.push_str(&format!("    email = {}\n", quote_config(email)));
    }
    if let Some(key) = &settings.signing_key {
        body.push_str(&format!("    signingkey = {}\n", quote_config(key)));
    }
    if let Some(format) = &settings.signing_format {
        body.push_str(&format!("\n[gpg]\n    format = {}\n", quote_config(format)));
    }
    if settings.sign_commits {
        body.push_str("\n[commit]\n    gpgsign = true\n\n[tag]\n    gpgsign = true\n");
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
                ..GitIdentity::default()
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

    #[test]
    fn signing_settings_reach_git() {
        let tmp = tempfile::TempDir::new().unwrap();
        write_profile_git_config(
            tmp.path(),
            &GitIdentity {
                user_email: Some("a@example.com".into()),
                signing_key: Some("key::ssh-ed25519 AAAA test".into()),
                signing_format: Some("ssh".into()),
                sign_commits: true,
                ..GitIdentity::default()
            },
        )
        .unwrap();
        let get = |key: &str| {
            let out = std::process::Command::new("git")
                .args(["config", "--file"])
                .arg(tmp.path().join(".gitconfig"))
                .args(["--get", key])
                .output()
                .unwrap();
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        assert_eq!(get("user.signingkey"), "key::ssh-ed25519 AAAA test");
        assert_eq!(get("gpg.format"), "ssh");
        assert_eq!(get("commit.gpgsign"), "true");
        assert_eq!(get("tag.gpgsign"), "true");
    }
}
