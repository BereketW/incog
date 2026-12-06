//! Process supervisor: launch, track, terminate owned process trees.

use std::process::{Child, ExitStatus};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("{0}")]
    Io(String),

    #[error("timeout waiting for process {pid}")]
    TerminationTimeout { pid: u32 },
}

/// The sandbox being supervised, for the signal handler (0: none).
static SUPERVISED: AtomicI32 = AtomicI32::new(0);
/// The last termination signal received while supervising (0: none).
static TERMINATING: AtomicI32 = AtomicI32::new(0);

/// How long the sandbox gets to exit after a forwarded `SIGTERM`.
const TERM_GRACE: Duration = Duration::from_secs(3);

extern "C" fn on_terminate(sig: libc::c_int) {
    // Only async-signal-safe work here: atomics and kill(2).
    if sig == libc::SIGINT {
        // Ctrl+C reaches the session's own processes from the terminal; the
        // supervisor stays up so it can clean up once they exit.
        return;
    }
    TERMINATING.store(sig, Ordering::SeqCst);
    let pid = SUPERVISED.load(Ordering::SeqCst);
    if pid > 0 {
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
}

/// Waits for the sandbox to exit.
///
/// While waiting, a closed terminal (`SIGHUP`), `kill`/logout (`SIGTERM`) or
/// Ctrl+C (`SIGINT`) no longer kill the supervisor outright, which used to skip
/// session cleanup and leave an incognito home on disk. Instead the sandbox is
/// asked to stop (`SIGTERM`, then `SIGKILL` after a short grace period) and
/// this returns normally, so the caller's cleanup runs.
pub fn supervise_wait(child: &mut Child) -> Result<ExitStatus, ProcessError> {
    let pid = checked_pid(child.id())?;
    SUPERVISED.store(pid, Ordering::SeqCst);
    TERMINATING.store(0, Ordering::SeqCst);
    let signals = [libc::SIGHUP, libc::SIGTERM, libc::SIGINT];
    let mut previous: Vec<(libc::c_int, libc::sigaction)> = Vec::new();
    for sig in signals {
        // SAFETY: installing a handler that only touches atomics and kill(2).
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_terminate as extern "C" fn(libc::c_int) as usize;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            let mut old: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(sig, &action, &mut old) == 0 {
                previous.push((sig, old));
            }
        }
    }
    let done = Arc::new(AtomicBool::new(false));
    let escalate = {
        let done = done.clone();
        std::thread::Builder::new()
            .name("incog-term-escalate".into())
            .spawn(move || {
                let mut since: Option<std::time::Instant> = None;
                while !done.load(Ordering::SeqCst) {
                    if TERMINATING.load(Ordering::SeqCst) != 0 {
                        let start = *since.get_or_insert_with(std::time::Instant::now);
                        if start.elapsed() >= TERM_GRACE {
                            unsafe { libc::kill(pid, libc::SIGKILL) };
                            break;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            })
            .ok()
    };
    let status = child.wait().map_err(|e| ProcessError::Io(e.to_string()));
    done.store(true, Ordering::SeqCst);
    SUPERVISED.store(0, Ordering::SeqCst);
    if let Some(t) = escalate {
        let _ = t.join();
    }
    for (sig, old) in previous {
        unsafe { libc::sigaction(sig, &old, std::ptr::null_mut()) };
    }
    status
}

/// The termination signal (`SIGHUP`/`SIGTERM`) that ended the last
/// [`supervise_wait`], if one did.
pub fn termination_signal() -> Option<i32> {
    match TERMINATING.load(Ordering::SeqCst) {
        0 => None,
        sig => Some(sig),
    }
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
    fn sigterm_to_the_supervisor_stops_the_child_and_returns() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let me = std::process::id() as libc::pid_t;
        let kicker = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            unsafe { libc::kill(me, libc::SIGTERM) };
        });
        let started = std::time::Instant::now();
        let status = supervise_wait(&mut child).unwrap();
        kicker.join().unwrap();
        assert!(!status.success());
        assert_eq!(termination_signal(), Some(libc::SIGTERM));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn rejects_process_group_ids() {
        assert!(terminate_process_tree(0).is_err());
        assert!(terminate_process_tree(u32::MAX).is_err());
    }
}
