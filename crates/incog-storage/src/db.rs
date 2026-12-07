use std::path::Path;

use incog_domain::session::SessionLifecycleState;
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use crate::paths::data_dir;

/// Version 2 (0.1.6): profile_id, started_at, cleanup_state,
/// policy_snapshot columns and the session_resources table.
const SCHEMA_VERSION: i64 = 2;
/// Must match `incog_cleanup`'s marker file name.
const OWNERSHIP_MARKER: &str = ".incog-session";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),

    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub id: String,
    pub session_type: String,
    pub shell: String,
    pub policy_name: String,
    pub lifecycle_state: String,
    pub created_at: String,
    pub supervisor_pid: Option<u32>,
    pub ephemeral_home: Option<String>,
    pub profile_name: Option<String>,
    pub name: Option<String>,
    pub working_dir: Option<String>,
    pub ended_at: Option<String>,
    pub profile_id: Option<String>,
    /// When the sandbox process started (`created_at` is when setup began).
    pub started_at: Option<String>,
    /// `pending`, `removed`, `kept`, `failed`, or `none` (no temporary home).
    pub cleanup_state: Option<String>,
    /// The effective policy at launch, as JSON.
    pub policy_snapshot: Option<String>,
}

/// SRS 11.5: a resource a session owns and must clean up.
#[derive(Debug, Clone)]
pub struct SessionResource {
    pub id: i64,
    pub session_id: String,
    pub resource_type: String,
    pub resource_path: String,
    pub ownership_marker: String,
    pub cleanup_status: String,
}

pub struct SessionStore {
    conn: Connection,
}

impl SessionStore {
    pub fn open_default() -> Result<Self, StorageError> {
        let dir = data_dir();
        crate::paths::ensure_private_dir(&dir).map_err(|e| StorageError::Message(e.to_string()))?;
        let path = dir.join("incog.db");
        let store = Self::open(&path)?;
        // Session history (paths, profile names) is private too.
        let _ = crate::paths::make_private_file(&path);
        Ok(store)
    }

    pub fn open(path: &Path) -> Result<Self, StorageError> {
        let conn = Connection::open(path)?;
        // Sessions start side by side; one that finds the database locked waits for it
        // (rusqlite's default, set here because the locked migration relies on it).
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // Deleted incognito rows are overwritten, not left in free pages.
        conn.execute_batch("PRAGMA secure_delete = ON;")?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    /// Brings the schema up to date. Concurrent starts all run this: the write
    /// lock is taken first (`BEGIN IMMEDIATE`), so the columns are checked and
    /// added by one process at a time and never twice.
    fn migrate(&self) -> Result<(), StorageError> {
        self.conn.execute_batch("BEGIN IMMEDIATE;")?;
        match self.migrate_locked() {
            Ok(()) => {
                self.conn.execute_batch("COMMIT;")?;
                Ok(())
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK;");
                Err(e)
            }
        }
    }

    fn migrate_locked(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);
             INSERT INTO schema_version (version)
             SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM schema_version);
             CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                session_type TEXT NOT NULL,
                shell TEXT NOT NULL,
                policy_name TEXT NOT NULL,
                lifecycle_state TEXT NOT NULL,
                created_at TEXT NOT NULL,
                ended_at TEXT,
                supervisor_pid INTEGER,
                ephemeral_home TEXT
             );
             CREATE TABLE IF NOT EXISTS session_resources (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id TEXT NOT NULL,
                resource_type TEXT NOT NULL,
                resource_path TEXT NOT NULL,
                ownership_marker TEXT NOT NULL,
                cleanup_status TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS session_resources_session
                ON session_resources (session_id);",
        )?;
        self.ensure_columns()?;
        self.conn.execute(
            "UPDATE schema_version SET version = ?1 WHERE version < ?1",
            params![SCHEMA_VERSION],
        )?;
        Ok(())
    }

    fn ensure_columns(&self) -> Result<(), StorageError> {
        let existing: Vec<String> = {
            let mut stmt = self.conn.prepare("PRAGMA table_info(sessions)")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
            rows.flatten().collect()
        };
        for (column, kind) in [
            ("supervisor_pid", "INTEGER"),
            ("ephemeral_home", "TEXT"),
            ("profile_name", "TEXT"),
            ("name", "TEXT"),
            ("working_dir", "TEXT"),
            ("profile_id", "TEXT"),
            ("started_at", "TEXT"),
            ("cleanup_state", "TEXT"),
            ("policy_snapshot", "TEXT"),
        ] {
            if !existing.iter().any(|c| c == column) {
                self.conn.execute(
                    &format!("ALTER TABLE sessions ADD COLUMN {column} {kind}"),
                    [],
                )?;
            }
        }
        Ok(())
    }

    /// Records a session that is being set up. It becomes `running` only when
    /// the sandbox process exists (`set_supervisor_pid`), per the SAD.
    pub fn insert_starting(&self, record: &RunningSessionInsert) -> Result<(), StorageError> {
        let now = time_now();
        self.conn.execute(
            "INSERT INTO sessions (id, session_type, shell, policy_name, lifecycle_state, created_at, supervisor_pid, ephemeral_home, profile_name, name, working_dir, profile_id, cleanup_state, policy_snapshot)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(id) DO UPDATE SET
               lifecycle_state=excluded.lifecycle_state,
               supervisor_pid=excluded.supervisor_pid,
               ephemeral_home=excluded.ephemeral_home,
               profile_name=excluded.profile_name",
            params![
                record.id,
                record.session_type,
                record.shell,
                record.policy_name,
                "starting",
                now,
                record.supervisor_pid.map(|p| p as i64),
                record.ephemeral_home,
                record.profile_name,
                record.name,
                record.working_dir,
                record.profile_id,
                if record.ephemeral_home.is_some() { "pending" } else { "none" },
                record.policy_snapshot,
            ],
        )?;
        if let Some(home) = record.ephemeral_home {
            self.conn.execute(
                "INSERT INTO session_resources (session_id, resource_type, resource_path, ownership_marker, cleanup_status)
                 VALUES (?1, 'home', ?2, ?3, 'pending')",
                params![record.id, home, format!("{home}/{}", OWNERSHIP_MARKER)],
            )?;
        }
        Ok(())
    }

    /// Attaches the temporary home created after the session was recorded.
    pub fn attach_home(&self, id: &str, home: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE sessions SET ephemeral_home = ?1, cleanup_state = 'pending' WHERE id = ?2",
            params![home, id],
        )?;
        self.conn.execute(
            "INSERT INTO session_resources (session_id, resource_type, resource_path, ownership_marker, cleanup_status)
             VALUES (?1, 'home', ?2, ?3, 'pending')",
            params![id, home, format!("{home}/{}", OWNERSHIP_MARKER)],
        )?;
        Ok(())
    }

    /// Records a lifecycle step (`terminating`, `cleaning`) so `incog sessions`
    /// shows it (FR-016). `ended_at` marks when the session began to end.
    pub fn set_state(&self, id: &str, state: SessionLifecycleState) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE sessions SET lifecycle_state = ?1, ended_at = ?2 WHERE id = ?3",
            params![lifecycle_label(state), time_now(), id],
        )?;
        Ok(())
    }

    /// Outcome of removing the session's temporary resources (FR-031).
    pub fn set_cleanup_state(&self, id: &str, state: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE sessions SET cleanup_state = ?1 WHERE id = ?2",
            params![state, id],
        )?;
        self.conn.execute(
            "UPDATE session_resources SET cleanup_status = ?1 WHERE session_id = ?2",
            params![state, id],
        )?;
        Ok(())
    }

    pub fn list_resources(&self, session_id: &str) -> Result<Vec<SessionResource>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_id, resource_type, resource_path, ownership_marker, cleanup_status
             FROM session_resources WHERE session_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map([session_id], |row| {
            Ok(SessionResource {
                id: row.get(0)?,
                session_id: row.get(1)?,
                resource_type: row.get(2)?,
                resource_path: row.get(3)?,
                ownership_marker: row.get(4)?,
                cleanup_status: row.get(5)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn set_supervisor_pid(&self, id: &str, pid: u32) -> Result<(), StorageError> {
        let changed = self.conn.execute(
            "UPDATE sessions SET supervisor_pid = ?1, lifecycle_state = 'running',
               started_at = COALESCE(started_at, ?3)
             WHERE id = ?2 AND lifecycle_state IN ('starting', 'running')",
            params![pid as i64, id, time_now()],
        )?;
        if changed != 1 {
            return Err(StorageError::Message("session is no longer running".into()));
        }
        Ok(())
    }

    pub fn mark_completed(
        &self,
        id: &str,
        state: SessionLifecycleState,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE sessions SET lifecycle_state = ?1, ended_at = ?2, supervisor_pid = NULL WHERE id = ?3",
            params![lifecycle_label(state), time_now(), id],
        )?;
        Ok(())
    }

    /// Ends a session. Incognito sessions whose temporary home is gone are
    /// deleted rather than kept as history (FR-033); one whose home could not
    /// be removed stays recorded so `incog recover` can find it.
    pub fn finish_session(
        &self,
        id: &str,
        state: SessionLifecycleState,
    ) -> Result<(), StorageError> {
        let home: Option<String> = self
            .conn
            .query_row(
                "SELECT ephemeral_home FROM sessions WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        match home {
            Some(home) if !Path::new(&home).exists() => {
                self.conn
                    .execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
                self.conn.execute(
                    "DELETE FROM session_resources WHERE session_id = ?1",
                    params![id],
                )?;
                Ok(())
            }
            _ => self.mark_completed(id, state),
        }
    }

    pub fn get_session(&self, id: &str) -> Result<Option<SessionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_type, shell, policy_name, lifecycle_state, created_at, supervisor_pid, ephemeral_home, profile_name, name, working_dir, ended_at, profile_id, started_at, cleanup_state, policy_snapshot
             FROM sessions WHERE id = ?1",
        )?;
        let mut rows = stmt.query([id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row_to_record(row)?))
        } else {
            Ok(None)
        }
    }

    /// Finds a session by full id, unique id prefix, or exact name (newest
    /// running session with that name first).
    pub fn find_session(&self, key: &str) -> Result<Option<SessionRecord>, StorageError> {
        if let Some(record) = self.get_session(key)? {
            return Ok(Some(record));
        }
        let mut stmt = self.conn.prepare(
            "SELECT id FROM sessions WHERE name = ?1
             ORDER BY lifecycle_state = 'running' DESC, created_at DESC LIMIT 1",
        )?;
        if let Some(id) = stmt
            .query_row([key], |row| row.get::<_, String>(0))
            .optional()?
        {
            return self.get_session(&id);
        }
        if key.len() < 4 || !key.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            return Ok(None);
        }
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM sessions WHERE id LIKE ?1 || '%' LIMIT 2")?;
        let ids: Vec<String> = stmt
            .query_map([key], |row| row.get(0))?
            .filter_map(Result::ok)
            .collect();
        match ids.as_slice() {
            [id] => self.get_session(id),
            [] => Ok(None),
            _ => Err(StorageError::Message(format!(
                "session id prefix {key} is ambiguous; give more characters"
            ))),
        }
    }

    pub fn list_recent(&self, limit: usize) -> Result<Vec<SessionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_type, shell, policy_name, lifecycle_state, created_at, supervisor_pid, ephemeral_home, profile_name, name, working_dir, ended_at, profile_id, started_at, cleanup_state, policy_snapshot
             FROM sessions ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], row_to_record)?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    /// Ended incognito sessions whose temporary home still exists on purpose
    /// (`cleanup_on_exit = false`); recovery must not sweep these.
    pub fn list_kept_homes(&self) -> Result<Vec<(String, String)>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ephemeral_home FROM sessions
             WHERE lifecycle_state IN ('completed', 'failed') AND ephemeral_home IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows
            .filter_map(Result::ok)
            .filter(|(_, home): &(String, String)| Path::new(home).exists())
            .collect())
    }

    pub fn list_running(&self) -> Result<Vec<SessionRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_type, shell, policy_name, lifecycle_state, created_at, supervisor_pid, ephemeral_home, profile_name, name, working_dir, ended_at, profile_id, started_at, cleanup_state, policy_snapshot
             FROM sessions WHERE lifecycle_state IN ('starting', 'running', 'terminating', 'cleaning')
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], row_to_record)?;
        Ok(rows.filter_map(Result::ok).collect())
    }
}

pub struct RunningSessionInsert<'a> {
    pub id: &'a str,
    pub session_type: &'a str,
    pub shell: &'a str,
    pub policy_name: &'a str,
    pub supervisor_pid: Option<u32>,
    pub ephemeral_home: Option<&'a str>,
    pub profile_name: Option<&'a str>,
    pub name: Option<&'a str>,
    pub working_dir: Option<&'a str>,
    pub profile_id: Option<&'a str>,
    pub policy_snapshot: Option<&'a str>,
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRecord> {
    let pid: Option<i64> = row.get(6)?;
    Ok(SessionRecord {
        id: row.get(0)?,
        session_type: row.get(1)?,
        shell: row.get(2)?,
        policy_name: row.get(3)?,
        lifecycle_state: row.get(4)?,
        created_at: row.get(5)?,
        supervisor_pid: pid.map(|p| p as u32),
        ephemeral_home: row.get(7)?,
        profile_name: row.get(8)?,
        name: row.get(9)?,
        working_dir: row.get(10)?,
        ended_at: row.get(11)?,
        profile_id: row.get(12)?,
        started_at: row.get(13)?,
        cleanup_state: row.get(14)?,
        policy_snapshot: row.get(15)?,
    })
}

fn lifecycle_label(state: SessionLifecycleState) -> &'static str {
    match state {
        SessionLifecycleState::Creating => "creating",
        SessionLifecycleState::Validating => "validating",
        SessionLifecycleState::Preparing => "preparing",
        SessionLifecycleState::Running => "running",
        SessionLifecycleState::Terminating => "terminating",
        SessionLifecycleState::Cleaning => "cleaning",
        SessionLifecycleState::Completed => "completed",
        SessionLifecycleState::Failed => "failed",
        SessionLifecycleState::Interrupted => "interrupted",
        SessionLifecycleState::Closed => "closed",
    }
}

fn time_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_opens_upgrade_an_old_database_once() {
        // A schema-1 database, as 0.1.5 left it, opened by many sessions at the same moment.
        // The race window is small, so try it on many fresh databases.
        for round in 0..5 {
            upgrade_race_round(round);
        }
    }

    fn upgrade_race_round(round: usize) {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("t.db");
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                "CREATE TABLE schema_version (version INTEGER NOT NULL);
                 INSERT INTO schema_version (version) VALUES (1);
                 CREATE TABLE sessions (
                    id TEXT PRIMARY KEY, session_type TEXT NOT NULL, shell TEXT NOT NULL,
                    policy_name TEXT NOT NULL, lifecycle_state TEXT NOT NULL,
                    created_at TEXT NOT NULL, ended_at TEXT);",
            )
            .unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(16));
        let opens: Vec<_> = (0..16)
            .map(|_| {
                let (path, barrier) = (path.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    SessionStore::open(&path).map(|_| ())
                })
            })
            .collect();
        for open in opens {
            if let Err(e) = open.join().unwrap() {
                panic!("round {round}: a concurrent open failed: {e}");
            }
        }
        let conn = Connection::open(&path).unwrap();
        let columns: Vec<String> = conn
            .prepare("PRAGMA table_info(sessions)")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(columns.iter().filter(|c| *c == "name").count(), 1);
        let version: i64 = conn
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    #[test]
    fn session_is_starting_until_its_process_exists() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = SessionStore::open(&dir.path().join("t.db")).unwrap();
        store
            .insert_starting(&RunningSessionInsert {
                id: "s1",
                session_type: "ephemeral",
                shell: "sh",
                policy_name: "private",
                supervisor_pid: None,
                ephemeral_home: None,
                profile_name: None,
                name: Some("build"),
                working_dir: Some("/tmp"),
                profile_id: None,
                policy_snapshot: Some("{}"),
            })
            .unwrap();
        assert_eq!(
            store.get_session("s1").unwrap().unwrap().lifecycle_state,
            "starting"
        );
        assert_eq!(store.list_running().unwrap().len(), 1);
        store.set_supervisor_pid("s1", 42).unwrap();
        let row = store.find_session("build").unwrap().unwrap();
        assert_eq!(
            (row.lifecycle_state.as_str(), row.supervisor_pid),
            ("running", Some(42))
        );
        assert!(row.started_at.is_some());
        assert_eq!(row.policy_snapshot.as_deref(), Some("{}"));
        store
            .set_state("s1", SessionLifecycleState::Terminating)
            .unwrap();
        assert_eq!(
            store.list_running().unwrap()[0].lifecycle_state,
            "terminating"
        );
        store
            .set_state("s1", SessionLifecycleState::Cleaning)
            .unwrap();
        store
            .mark_completed("s1", SessionLifecycleState::Completed)
            .unwrap();
        assert!(store.set_supervisor_pid("s1", 43).is_err());
    }

    #[test]
    fn temporary_home_is_tracked_as_a_resource() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = SessionStore::open(&dir.path().join("t.db")).unwrap();
        store
            .insert_starting(&RunningSessionInsert {
                id: "s2",
                session_type: "ephemeral",
                shell: "sh",
                policy_name: "private",
                supervisor_pid: None,
                ephemeral_home: Some("/tmp/incog-x-not-there"),
                profile_name: None,
                name: None,
                working_dir: None,
                profile_id: None,
                policy_snapshot: None,
            })
            .unwrap();
        let res = store.list_resources("s2").unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(
            res[0].ownership_marker,
            "/tmp/incog-x-not-there/.incog-session"
        );
        assert_eq!(res[0].cleanup_status, "pending");
        store.set_cleanup_state("s2", "removed").unwrap();
        assert_eq!(
            store.list_resources("s2").unwrap()[0].cleanup_status,
            "removed"
        );
        // The home is gone, so an incognito session leaves no trace (FR-033).
        store
            .finish_session("s2", SessionLifecycleState::Completed)
            .unwrap();
        assert!(store.get_session("s2").unwrap().is_none());
        assert!(store.list_resources("s2").unwrap().is_empty());
    }
}
