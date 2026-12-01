//! SSH agent forwarding policy surface (FR-090).

use std::path::PathBuf;

use crate::model::{IntegrationAvailability, IntegrationId, IntegrationProbe};

pub fn host_agent_socket() -> Option<PathBuf> {
    std::env::var_os("SSH_AUTH_SOCK").map(PathBuf::from)
}

pub fn probe_integration() -> IntegrationProbe {
    let sock = host_agent_socket();
    let availability = if sock.is_some() {
        IntegrationAvailability::Installed
    } else {
        IntegrationAvailability::Optional {
            note: "no SSH agent on host; enable with policy `allow_ssh_agent = true` when needed"
                .into(),
        }
    };
    IntegrationProbe {
        id: IntegrationId::SshAgent,
        name: "SSH agent",
        availability,
        binary: sock,
        isolation_summary: "SSH_AUTH_SOCK not forwarded unless policy allow_ssh_agent (AC-010)",
    }
}

pub fn forwarding_allowed(policy_allows: bool) -> bool {
    policy_allows && host_agent_socket().is_some()
}