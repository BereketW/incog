use incog_storage::{SessionRecord, SessionStore};

use crate::error::CoreError;

pub fn list_active_sessions() -> Result<Vec<SessionRecord>, CoreError> {
    let store = SessionStore::open_default()?;
    Ok(store.list_running()?)
}

pub fn list_recent_sessions(limit: usize) -> Result<Vec<SessionRecord>, CoreError> {
    let store = SessionStore::open_default()?;
    Ok(store.list_recent(limit)?)
}
