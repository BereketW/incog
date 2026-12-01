use std::path::{Path, PathBuf};

/// Expand `~`, `$HOME`, and `$USER` in configured paths.
pub fn expand_policy_path(raw: &str) -> PathBuf {
    let mut s = raw.to_string();
    if let Ok(home) = std::env::var("HOME") {
        if let Ok(user) = std::env::var("USER") {
            s = s.replace("$USER", &user);
        }
        s = s.replace("$HOME", &home);
        if let Some(rest) = s.strip_prefix("~/") {
            s = format!("{home}/{rest}");
        } else if s == "~" {
            s = home;
        }
    }
    PathBuf::from(s)
}

pub fn canonicalize_for_policy(path: &Path) -> Result<PathBuf, String> {
    if !path.exists() {
        return Err(format!("path does not exist: {}", path.display()));
    }
    std::fs::canonicalize(path).map_err(|e| e.to_string())
}
