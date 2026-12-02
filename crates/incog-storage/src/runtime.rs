use std::path::PathBuf;

use crate::paths::data_dir;

/// Per-boot runtime files (supervisor PIDs): `$XDG_RUNTIME_DIR/incog` (SRS
/// 10.1), a private tmpfs cleared at logout. Falls back to the data dir when
/// the session has no runtime dir (e.g. `su`, cron).
pub fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|d| d.is_absolute() && d.is_dir())
        .map(|d| d.join("incog"))
        .unwrap_or_else(|| data_dir().join("runtime"))
}

pub fn supervisor_pid_path(session_id: &str) -> PathBuf {
    runtime_dir().join(format!("{session_id}.pid"))
}

pub fn write_supervisor_pid(session_id: &str, pid: u32) -> std::io::Result<()> {
    let dir = runtime_dir();
    if dir.starts_with(data_dir()) {
        crate::paths::ensure_private_dir(&data_dir())?;
    }
    crate::paths::ensure_private_dir(&dir)?;
    std::fs::write(supervisor_pid_path(session_id), pid.to_string())
}

pub fn read_supervisor_pid(session_id: &str) -> Option<u32> {
    let text = std::fs::read_to_string(supervisor_pid_path(session_id)).ok()?;
    text.trim().parse().ok()
}

pub fn remove_supervisor_pid(session_id: &str) {
    let path = supervisor_pid_path(session_id);
    let _ = std::fs::remove_file(path);
}
