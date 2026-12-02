//! Bootstrap integration state under a profile home (FR-086, FR-092).

use std::path::Path;

use crate::{claude, codex, pkgtools};

#[derive(Debug, Clone, Copy, Default)]
pub struct IntegrationBootstrapOptions {
    pub claude_code: bool,
    pub codex: bool,
}

impl IntegrationBootstrapOptions {
    pub fn all_enabled() -> Self {
        Self {
            claude_code: true,
            codex: true,
        }
    }
}

pub fn bootstrap_profile_integrations(
    home: &Path,
    opts: IntegrationBootstrapOptions,
) -> Result<(), String> {
    if opts.claude_code {
        claude::bootstrap_profile(home)?;
    }
    if opts.codex {
        codex::bootstrap_profile(home)?;
    }
    pkgtools::bootstrap_profile(home)?;
    Ok(())
}

pub fn runtime_env_for_profile(
    home: &Path,
    opts: IntegrationBootstrapOptions,
) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    if opts.claude_code {
        pairs.extend(claude::runtime_env(home));
    }
    if opts.codex {
        pairs.extend(codex::runtime_env(home));
    }
    pairs.extend(pkgtools::npm_runtime_env(home));
    pairs.extend(pkgtools::docker_runtime_env(home));
    pairs
}
