//! Process supervisor: launch, track, terminate owned process trees.

use std::process::{Child, ExitStatus};
use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("{0}")]
    Io(String),

    #[error("timeout waiting for process {pid}")]
    TerminationTimeout { pid: u32 },
}

pub fn supervise_wait(child: &mut Child) -> Result<ExitStatus, ProcessError> {
    child.wait().map_err(|e| ProcessError::Io(e.to_string()))
}

pub fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or(if status.success() { 0 } else { 1 })
}

fn checked_pid(pid: u32) -> Result<libc::pid_t, ProcessError> {
    if pid == 0 || pid > i32::MAX as u32 {
        return Err(ProcessError::Io("invalid process ID".into()));
    }
    Ok(pid as libc::pid_t)
}

pub fn is_alive(pid: u32) -> bool {
    let Ok(raw) = checked_pid(pid) else {
        return false;
    };
    // A zombie has exited, even though kill(0) still sees its unreaped PID.
    if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        if stat
            .rsplit_once(") ")
            .is_some_and(|(_, tail)| tail.starts_with('Z'))
        {
            return false;
        }
    }
    (unsafe { libc::kill(raw, 0) == 0 })
        || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Bubblewrap owns the PID namespace; terminating its supervisor tears it down.
pub fn terminate_process_tree(pid: u32) -> Result<(), ProcessError> {
    signal_pid(pid, libc::SIGTERM)?;
    if wait_for_exit(pid) {
        return Ok(());
    }
    signal_pid(pid, libc::SIGKILL)?;
    if wait_for_exit(pid) {
        return Ok(());
    }
    Err(ProcessError::TerminationTimeout { pid })
}

fn wait_for_exit(pid: u32) -> bool {
    for _ in 0..20 {
        if !is_alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    !is_alive(pid)
}

fn signal_pid(pid: u32, signal: libc::c_int) -> Result<(), ProcessError> {
    let pid = checked_pid(pid)?;
    if unsafe { libc::kill(pid, signal) } == 0 {
        return Ok(());
    }
    let err = std::io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::ESRCH) {
        return Ok(());
    }
    Err(ProcessError::Io(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terminates_owned_child() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let result = terminate_process_tree(child.id());
        if result.is_err() {
            let _ = child.kill();
        }
        child.wait().unwrap();
        result.unwrap();
        assert!(!is_alive(child.id()));
    }
    #[test]
    fn rejects_process_group_ids() {
        assert!(terminate_process_tree(0).is_err());
        assert!(terminate_process_tree(u32::MAX).is_err());
    }
}
