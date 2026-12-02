//! Cleanup manager: idempotent removal of session-owned resources only.

use std::collections::HashSet;
use std::path::Path;

use thiserror::Error;
use tracing::warn;

const MARKER: &str = ".incog-session";

#[derive(Debug, Error)]
pub enum CleanupError {
    #[error("refusing cleanup: directory not owned by session {session_id}")]
    NotOwned { session_id: String },

    #[error("{0}")]
    Io(String),
}

pub fn read_session_marker(root: &Path) -> Option<String> {
    let marker = root.join(MARKER);
    std::fs::read_to_string(marker)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn stamp_ownership(root: &Path, session_id: &str) -> Result<(), CleanupError> {
    std::fs::write(root.join(MARKER), session_id).map_err(|e| CleanupError::Io(e.to_string()))
}

pub fn cleanup_if_owned(root: &Path, session_id: &str) -> Result<(), CleanupError> {
    let marker = root.join(MARKER);
    let owned = std::fs::read_to_string(&marker)
        .map(|content| content.trim() == session_id)
        .unwrap_or(false);
    if !owned {
        return Err(CleanupError::NotOwned {
            session_id: session_id.to_string(),
        });
    }
    if root.exists() {
        std::fs::remove_dir_all(root).map_err(|e| CleanupError::Io(e.to_string()))?;
    }
    // FR-031: report success only for what is verifiably gone.
    if std::fs::symlink_metadata(root).is_ok() {
        return Err(CleanupError::Io(format!(
            "{} still exists after removal",
            root.display()
        )));
    }
    Ok(())
}

/// Minimum age before an unknown `incog-*` dir counts as an orphan.
const ORPHAN_GRACE: std::time::Duration = std::time::Duration::from_secs(120);

fn is_recent(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < ORPHAN_GRACE)
}

/// Remove `incog-*` temp dirs whose marker session is not in `still_running`
/// and that are older than the grace period.
pub fn cleanup_orphan_tmp_dirs(tmp_root: &Path, still_running: &HashSet<String>) -> usize {
    let mut cleaned = 0;
    let Ok(read) = std::fs::read_dir(tmp_root) else {
        return 0;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name.starts_with("incog-") {
            continue;
        }
        let Some(session_id) = read_session_marker(&path) else {
            continue;
        };
        if still_running.contains(&session_id) {
            continue;
        }
        // A home this young may belong to a session that is still starting.
        if is_recent(&path) {
            continue;
        }
        match cleanup_if_owned(&path, &session_id) {
            Ok(()) => cleaned += 1,
            Err(e) => warn!("skipped {}: {e}", path.display()),
        }
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use tempfile::TempDir;

    #[test]
    fn ac006_orphan_tmp_cleaned_when_session_not_running() {
        let tmp = TempDir::new().expect("tmpdir");
        let orphan = tmp.path().join("incog-dead-beef");
        std::fs::create_dir_all(&orphan).expect("mkdir");
        stamp_ownership(&orphan, "dead-beef").expect("stamp");
        let still_running = HashSet::new();
        // Too young: may belong to a session that is still starting.
        assert_eq!(cleanup_orphan_tmp_dirs(tmp.path(), &still_running), 0);
        assert!(orphan.exists());
        age(&orphan);
        let removed = cleanup_orphan_tmp_dirs(tmp.path(), &still_running);
        assert_eq!(removed, 1);
        assert!(!orphan.exists());
    }

    fn age(dir: &Path) {
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
        std::fs::File::open(dir)
            .and_then(|f| f.set_modified(old))
            .expect("backdate");
    }

    #[test]
    fn orphan_tmp_skipped_when_session_still_running() {
        let tmp = TempDir::new().expect("tmpdir");
        let dir = tmp.path().join("incog-live-cafe");
        std::fs::create_dir_all(&dir).expect("mkdir");
        stamp_ownership(&dir, "live-cafe").expect("stamp");
        let mut still_running = HashSet::new();
        still_running.insert("live-cafe".into());
        let removed = cleanup_orphan_tmp_dirs(tmp.path(), &still_running);
        assert_eq!(removed, 0);
        assert!(dir.exists());
    }
}
