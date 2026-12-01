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
            note: "no SSH agent on host; start one, then enable per profile with `--ssh-agent`"
                .into(),
        }
    };
    IntegrationProbe {
        id: IntegrationId::SshAgent,
        name: "SSH agent",
        availability,
        binary: sock,
        isolation_summary: "off by default; per profile `--ssh-agent` or policy allow_ssh_agent → /run/incog/ssh-auth.sock (AC-010)",
    }
}

pub fn forwarding_allowed(policy_allows: bool) -> bool {
    policy_allows && host_agent_socket().is_some()
}
