use serde::{Deserialize, Serialize};

use crate::ids::{PolicyId, ProfileId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: ProfileId,
    pub name: String,
    pub description: Option<String>,
    pub policy_id: PolicyId,
    pub shell: Option<String>,
}
