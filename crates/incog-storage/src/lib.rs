//! Persistence: profiles, policies, session metadata (`~/.local/share/incog/incog.db`).

mod db;
mod paths;
pub mod runtime;

pub use db::{RunningSessionInsert, SessionRecord, SessionResource, SessionStore, StorageError};
pub use paths::{data_dir, ensure_private_dir, make_private_file};
pub use runtime::{
    read_supervisor_pid, remove_supervisor_pid, runtime_dir, supervisor_pid_path,
    write_supervisor_pid,
};
