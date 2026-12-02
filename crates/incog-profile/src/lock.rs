use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;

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
}

impl ProfileLock {
    pub fn try_acquire(profile_name: &str, session_id: &str) -> Result<Self, LockError> {
        let path = profile_active_lock(profile_name);
        if let Some(parent) = path.parent() {
            incog_storage::ensure_private_dir(parent).map_err(|e| LockError::Io(e.to_string()))?;
        }

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| LockError::Io(e.to_string()))?;

        if !try_flock_exclusive(&file) {
            return Err(LockError::AlreadyActive {
                name: profile_name.to_string(),
            });
        }

        let mut file = file;
        file.set_len(0).map_err(|e| LockError::Io(e.to_string()))?;
        writeln!(file, "{session_id}").map_err(|e| LockError::Io(e.to_string()))?;
        file.flush().map_err(|e| LockError::Io(e.to_string()))?;

        Ok(Self { _file: file })
    }
}

fn try_flock_exclusive(file: &File) -> bool {
    let fd = file.as_raw_fd();
    let ret = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
    ret == 0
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
        std::fs::create_dir_all(crate::paths::profile_home("work")).unwrap();
        let first = ProfileLock::try_acquire("work", "session-a").expect("first lock");
        let second = ProfileLock::try_acquire("work", "session-b");
        assert!(matches!(second, Err(LockError::AlreadyActive { .. })));
        drop(first);
        let _third = ProfileLock::try_acquire("work", "no-database-row").unwrap();
    }
}
