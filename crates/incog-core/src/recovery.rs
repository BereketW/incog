use std::collections::HashSet;
use std::path::PathBuf;

use incog_cleanup::cleanup_if_owned;
use incog_cleanup::cleanup_orphan_tmp_dirs;
use incog_domain::session::SessionLifecycleState;
use incog_process::{is_alive, terminate_process_tree};
use incog_storage::SessionStore;

use crate::error::CoreError;

#[derive(Debug, Default)]
pub struct RecoveryReport {
    pub stale_marked: usize,
    pub processes_terminated: usize,
    pub directories_removed: usize,
    pub orphan_tmp_removed: usize,
}

pub fn recover_interrupted_sessions() -> Result<RecoveryReport, CoreError> {
    let store = SessionStore::open_default()?;
    let running = store.list_running()?;
    let mut report = RecoveryReport::default();

    let mut still_running = HashSet::new();

    for record in running {
        // A session still being set up has no PID yet; leave it a minute.
        if record.lifecycle_state == "starting" && seconds_since(&record.created_at) < 60 {
            still_running.insert(record.id.clone());
            continue;
        }
        // One that is ending is being cleaned up by its own supervisor.
        if matches!(record.lifecycle_state.as_str(), "terminating" | "cleaning")
            && record
                .ended_at
                .as_deref()
                .is_some_and(|t| seconds_since(t) < 60)
        {
            still_running.insert(record.id.clone());
            continue;
        }
        let pid = crate::close::resolve_supervisor_pid(&record);
        if let Some(pid) = pid {
            if is_alive(pid) {
                still_running.insert(record.id.clone());
                continue;
            }
        } else if record.ephemeral_home.is_none() {
            // Persistent session with no PID artifact yet — do not false-positive interrupt.
            continue;
        }

        if let Some(pid) = pid {
            if is_alive(pid) {
                let _ = terminate_process_tree(pid);
                report.processes_terminated += 1;
            }
        }
        if let Some(ref home) = record.ephemeral_home {
            let path = PathBuf::from(home);
            if cleanup_if_owned(&path, &record.id).is_ok() {
                report.directories_removed += 1;
                let _ = store.set_cleanup_state(&record.id, "removed");
            } else if path.exists() {
                let _ = store.set_cleanup_state(&record.id, "failed");
            }
        }
        store.finish_session(&record.id, SessionLifecycleState::Interrupted)?;
        incog_storage::remove_supervisor_pid(&record.id);
        report.stale_marked += 1;
    }

    for (id, _) in store.list_kept_homes()? {
        still_running.insert(id);
    }
    report.orphan_tmp_removed = cleanup_orphan_tmp_dirs(&std::env::temp_dir(), &still_running);
    Ok(report)
}

fn seconds_since(stored: &str) -> u64 {
    let Ok(then) = stored.trim().parse::<u64>() else {
        return u64::MAX;
    };
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().saturating_sub(then))
        .unwrap_or(u64::MAX)
}
