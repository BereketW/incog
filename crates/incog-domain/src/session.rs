use serde::{Deserialize, Serialize};

use crate::ids::{PolicyId, ProfileId, SessionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionType {
    Ephemeral,
    Persistent,
    Restricted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionLifecycleState {
    Creating,
    Validating,
    Preparing,
    Running,
    Terminating,
    Cleaning,
    Completed,
    Failed,
    Interrupted,
    /// Ended on request (`incog close`, a time limit), not by a crash.
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: SessionId,
    pub profile_id: Option<ProfileId>,
    pub policy_id: PolicyId,
    pub session_type: SessionType,
    pub lifecycle_state: SessionLifecycleState,
    pub shell: String,
    pub working_directory: Option<String>,
}
