use std::path::Path;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum EnvError {
    #[error("{0}")]
    Io(String),
}

/// Create minimal XDG dirs inside an ephemeral home.
pub fn bootstrap_ephemeral_home(home: &Path, session_id: &str) -> Result<(), EnvError> {
    for sub in [
        ".config",
        ".cache",
        ".local/share",
        ".local/state",
        ".local/run",
    ] {
        let dir = home.join(sub);
        std::fs::create_dir_all(&dir).map_err(|e| EnvError::Io(e.to_string()))?;
    }
    std::fs::write(
        home.join(".incog-session"),
        session_id,
    )
    .map_err(|e| EnvError::Io(e.to_string()))?;
    Ok(())
}