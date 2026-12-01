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
    child
        .wait()
        .map_err(|e| ProcessError::Io(e.to_string()))
}

pub fn exit_code(status: ExitStatus) -> i32 {
    status.code().unwrap_or(if status.success() { 0 } else { 1 })
}

pub fn is_alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// `SIGTERM`, brief wait, then `SIGKILL`.
pub fn terminate_process_tree(pid: u32) -> Result<(), ProcessError> {
    signal_pid(pid, "TERM")?;
    for _ in 0..20 {
        if !is_alive(pid) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    signal_pid(pid, "KILL")?;
    Ok(())
}

fn signal_pid(pid: u32, signal: &str) -> Result<(), ProcessError> {
    let status = std::process::Command::new("kill")
        .args(["-", signal, &pid.to_string()])
        .status()
        .map_err(|e| ProcessError::Io(e.to_string()))?;
    if !status.success() && signal == "TERM" {
        // Process may already be gone.
        if !is_alive(pid) {
            return Ok(());
        }
    }
    Ok(())
}