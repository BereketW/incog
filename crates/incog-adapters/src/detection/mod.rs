//! Host integration detection (FR-091).

use crate::model::{IntegrationAvailability, IntegrationId, IntegrationProbe};
use crate::{claude, codex, git, pkgtools, ssh};

pub fn probe_host_integrations() -> Vec<IntegrationProbe> {
    vec![
        probe_git(),
        ssh::probe_integration(),
        claude::probe_integration(),
        codex::probe_integration(),
        pkgtools::probe_npm(),
        pkgtools::probe_docker(),
    ]
}

pub fn find_probe(probes: &[IntegrationProbe], id: IntegrationId) -> Option<&IntegrationProbe> {
    probes.iter().find(|p| p.id == id)
}

fn probe_git() -> IntegrationProbe {
    let binary = git::detect_binary();
    IntegrationProbe {
        id: IntegrationId::Git,
        name: "Git",
        availability: if binary.is_some() {
            IntegrationAvailability::Installed
        } else {
            IntegrationAvailability::NotFound
        },
        binary,
        isolation_summary: "GIT_CONFIG_GLOBAL and ~/.gitconfig under profile HOME (FR-089)",
    }
}
