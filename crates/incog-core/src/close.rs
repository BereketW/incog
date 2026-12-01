use std::path::PathBuf;

use incog_cleanup::cleanup_if_owned;
use incog_domain::session::SessionLifecycleState;
use incog_process::{is_alive, terminate_process_tree};
use incog_storage::SessionStore;

use crate::error::CoreError;

const SUPERVISOR_PID_FILE: &str = ".incog-supervisor-pid";

/// Terminate every session currently marked `running`.
pub fn close_all_sessions() -> Result<usize, CoreError> {
    let active = crate::sessions::list_active_sessions()?;
    let mut closed = 0usize;
    for record in active {
        if close_session(&record.id).is_ok() {
            closed += 1;
        }
    }
    Ok(closed)
}

pub fn close_session(session_id: &str) -> Result<(), CoreError> {
    let store = SessionStore::open_default()?;
    let Some(record) = store.get_session(session_id)? else {
        return Err(CoreError::InvalidRequest(format!(
            "session not found: {session_id}"
        )));
    };

    if record.lifecycle_state != "running" {
        return Err(CoreError::InvalidRequest(format!(
            "session {session_id} is not running (state={})",
            record.lifecycle_state
        )));
    }

    let pid = resolve_supervisor_pid(&record);
    if let Some(pid) = pid {
        if is_alive(pid) {
            terminate_process_tree(pid)?;
        }
    }

    if let Some(home) = record.ephemeral_home {
        let path = PathBuf::from(home);
        let _ = cleanup_if_owned(&path, session_id);
    }

    store.mark_completed(session_id, SessionLifecycleState::Interrupted)?;
    incog_storage::remove_supervisor_pid(session_id);
    Ok(())
}

pub fn resolve_supervisor_pid(record: &incog_storage::SessionRecord) -> Option<u32> {
    if let Some(pid) = record.supervisor_pid.filter(|p| *p > 0) {
        return Some(pid);
    }
    if let Some(pid) = incog_storage::read_supervisor_pid(&record.id) {
        return Some(pid);
    }
    let home = record.ephemeral_home.as_ref()?;
    let pid_path = PathBuf::from(home).join(SUPERVISOR_PID_FILE);
    let text = std::fs::read_to_string(pid_path).ok()?;
    text.trim().parse().ok()
}