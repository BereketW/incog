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
pub fn write_profile_git_config(home: &Path, settings: &GitIdentity) -> Result<(), GitAdapterError> {
    if settings.user_name.is_none() && settings.user_email.is_none() {
        return Ok(());
    }
    let mut body = String::from("[user]\n");
    if let Some(name) = &settings.user_name {
        body.push_str(&format!("    name = {:?}\n", name));
    }
    if let Some(email) = &settings.user_email {
        body.push_str(&format!("    email = {:?}\n", email));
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