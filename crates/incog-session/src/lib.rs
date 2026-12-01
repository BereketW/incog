//! Session manager: IDs, lifecycle transitions, and metadata.

use incog_domain::ids::SessionId;
use incog_domain::session::{Session, SessionLifecycleState, SessionType};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("invalid lifecycle transition")]
    InvalidTransition,
}

pub struct SessionManager;

impl SessionManager {
    pub fn begin_create(
        session_type: SessionType,
        shell: String,
        policy_id: incog_domain::ids::PolicyId,
    ) -> Session {
        Session {
            id: SessionId::new_v4(),
            profile_id: None,
            policy_id,
            session_type,
            lifecycle_state: SessionLifecycleState::Creating,
            shell,
            working_directory: None,
        }
    }

    pub fn transition(
        session: &mut Session,
        next: SessionLifecycleState,
    ) -> Result<(), SessionError> {
        if !allowed_transition(session.lifecycle_state, next) {
            return Err(SessionError::InvalidTransition);
        }
        session.lifecycle_state = next;
        Ok(())
    }
}

fn allowed_transition(from: SessionLifecycleState, to: SessionLifecycleState) -> bool {
    use SessionLifecycleState as S;
    matches!(
        (from, to),
        (S::Creating, S::Validating)
            | (S::Validating, S::Preparing)
            | (S::Preparing, S::Running)
            | (S::Running, S::Terminating)
            | (S::Running, S::Failed)
            | (S::Terminating, S::Cleaning)
            | (S::Failed, S::Cleaning)
            | (S::Cleaning, S::Completed)
            | (S::Cleaning, S::Failed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use incog_domain::session::SessionType;

    #[test]
    fn happy_path_to_running() {
        let mut s = SessionManager::begin_create(
            SessionType::Ephemeral,
            "zsh".into(),
            incog_domain::ids::PolicyId::new_v4(),
        );
        SessionManager::transition(&mut s, SessionLifecycleState::Validating).unwrap();
        SessionManager::transition(&mut s, SessionLifecycleState::Preparing).unwrap();
        SessionManager::transition(&mut s, SessionLifecycleState::Running).unwrap();
        assert_eq!(s.lifecycle_state, SessionLifecycleState::Running);
    }

    #[test]
    fn reject_skip_validating() {
        let mut s = SessionManager::begin_create(
            SessionType::Ephemeral,
            "zsh".into(),
            incog_domain::ids::PolicyId::new_v4(),
        );
        assert!(SessionManager::transition(&mut s, SessionLifecycleState::Running).is_err());
    }
}
