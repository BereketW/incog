use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::Path;

use thiserror::Error;

use crate::paths::profile_active_lock;

#[derive(Debug, Error)]
pub enum LockError {
    #[error("profile `{name}` is already in use by another session")]
    AlreadyActive { name: String },

    #[error("{0}")]
    Io(String),
}

/// Exclusive lock for one writable profile session (FR-048). Held until dropped.
pub struct ProfileLock {
    _file: File,
    profile_name: String,
}

impl ProfileLock {
    pub fn try_acquire(profile_name: &str, session_id: &str) -> Result<Self, LockError> {
        let path = profile_active_lock(profile_name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| LockError::Io(e.to_string()))?;
        }

        if path.exists() && lock_stale(&path) {
            let _ = fs::remove_file(&path);
        }

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(&path)
            .map_err(|e| LockError::Io(e.to_string()))?;

        if !try_flock_exclusive(&file) {
            if lock_stale(&path) {
                drop(file);
                let _ = fs::remove_file(&path);
                return Self::try_acquire(profile_name, session_id);
            }
            return Err(LockError::AlreadyActive {
                name: profile_name.to_string(),
            });
        }

        let mut file = file;
        file.set_len(0).map_err(|e| LockError::Io(e.to_string()))?;
        writeln!(file, "{session_id}").map_err(|e| LockError::Io(e.to_string()))?;
        file.flush().map_err(|e| LockError::Io(e.to_string()))?;

        Ok(Self {
            _file: file,
            profile_name: profile_name.to_string(),
        })
    }

    pub fn release_stale(profile_name: &str) {
        let path = profile_active_lock(profile_name);
        if path.exists() && lock_stale(&path) {
            let _ = fs::remove_file(path);
        }
    }
}

impl Drop for ProfileLock {
    fn drop(&mut self) {
        let path = profile_active_lock(&self.profile_name);
        let _ = fs::remove_file(path);
    }
}

fn try_flock_exclusive(file: &File) -> bool {
    let fd = file.as_raw_fd();
    let ret = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
    ret == 0
}

fn lock_stale(path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(path) else {
        return false;
    };
    let session_id = content.lines().next().unwrap_or("").trim();
    if session_id.is_empty() {
        return true;
    }
    let Ok(store) = incog_storage::SessionStore::open_default() else {
        return false;
    };
    match store.get_session(session_id) {
        Ok(Some(row)) => row.lifecycle_state != "running",
        Ok(None) => false,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn second_acquire_fails_while_first_held() {
        let _env = crate::testing::env_test_lock();
        let tmp = TempDir::new().unwrap();
        unsafe {
            std::env::set_var("XDG_DATA_HOME", tmp.path().join("data"));
            std::env::set_var("XDG_CONFIG_HOME", tmp.path().join("config"));
        }
        fs::create_dir_all(crate::paths::profile_home("work")).unwrap();
        let _first = ProfileLock::try_acquire("work", "session-a").expect("first lock");
        let second = ProfileLock::try_acquire("work", "session-b");
        assert!(matches!(second, Err(LockError::AlreadyActive { .. })));
    }
}