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
            }
        }
        store.mark_completed(&record.id, SessionLifecycleState::Interrupted)?;
        incog_storage::remove_supervisor_pid(&record.id);
        if let Some(ref name) = record.profile_name {
            incog_profile::ProfileLock::release_stale(name);
        }
        report.stale_marked += 1;
    }

    report.orphan_tmp_removed = cleanup_orphan_tmp_dirs(PathBuf::from("/tmp").as_path(), &still_running);
    Ok(report)
}