use std::path::PathBuf;

use crate::paths::data_dir;

pub fn runtime_dir() -> PathBuf {
    data_dir().join("runtime")
}

pub fn supervisor_pid_path(session_id: &str) -> PathBuf {
    runtime_dir().join(format!("{session_id}.pid"))
}

pub fn write_supervisor_pid(session_id: &str, pid: u32) -> std::io::Result<()> {
    crate::paths::ensure_private_dir(&data_dir())?;
    crate::paths::ensure_private_dir(&runtime_dir())?;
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
