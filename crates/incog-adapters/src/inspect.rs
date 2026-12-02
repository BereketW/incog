//! Resolved binary, mounts, and sandbox env for one integration (FR-091).

use std::path::PathBuf;
use std::process::Command;

use incog_domain::sandbox::MountSpec;

use crate::execution::tool_execution_mounts;
use crate::model::{IntegrationId, IntegrationInspectReport, MountLine};
use crate::profile::IntegrationBootstrapOptions;
use crate::{claude, codex, git, pkgtools};

pub fn inspect_integration(
    id: IntegrationId,
    profile_home: Option<&std::path::Path>,
    profile_name: Option<&str>,
    claude_on: bool,
    codex_on: bool,
) -> IntegrationInspectReport {
    let (name, binary) = match id {
        IntegrationId::Git => ("Git", git::detect_binary()),
        IntegrationId::SshAgent => ("SSH agent", None),
        IntegrationId::ClaudeCode => ("Claude Code", claude::detect_binary()),
        IntegrationId::Codex => ("Codex CLI", codex::detect_binary()),
        IntegrationId::Npm => ("npm / pnpm", pkgtools::detect_npm()),
        IntegrationId::Docker => ("Docker CLI", pkgtools::detect_docker()),
    };

    let version_line = binary.as_ref().and_then(|b| read_version(b, id));
    let mount_specs = execution_mounts_for(id, claude_on, codex_on);
    let execution_mounts: Vec<MountLine> = mount_specs
        .iter()
        .map(|m| MountLine {
            host: m.host.clone(),
            target: m.target.clone(),
            access: if m.read_only { "ro" } else { "rw" },
        })
        .collect();

    let mut sandbox_environment = Vec::new();
    let mut profile_config_root = None;
    if let Some(home) = profile_home {
        match id {
            IntegrationId::Git => sandbox_environment.extend(git::runtime_env(home)),
            IntegrationId::ClaudeCode if claude_on => {
                sandbox_environment.extend(claude::runtime_env(home));
                profile_config_root = Some(claude::profile_config_dir(home).display().to_string());
            }
            IntegrationId::Codex if codex_on => {
                sandbox_environment.extend(codex::runtime_env(home));
                profile_config_root = Some(codex::profile_codex_home(home).display().to_string());
            }
            IntegrationId::Npm => sandbox_environment.extend(pkgtools::npm_runtime_env(home)),
            IntegrationId::Docker => {
                sandbox_environment.extend(pkgtools::docker_runtime_env(home));
                profile_config_root = Some(pkgtools::docker_config_dir(home).display().to_string());
            }
            _ => {}
        }
    }

    let mut notes = Vec::new();
    match id {
        IntegrationId::SshAgent => {
            notes.push(
                "SSH agent is not forwarded unless the profile enables it (`incog profile update NAME --ssh-agent`) \
                 or the policy sets allow_ssh_agent = true; restricted policies only via the policy (FR-090)."
                    .into(),
            );
            notes.push("Host SSH keys are never copied into profile homes.".into());
        }
        IntegrationId::ClaudeCode => {
            notes.push(
                "Host install is bind-mounted read-only for execution only; credentials belong under CLAUDE_CONFIG_DIR."
                    .into(),
            );
            if let Some(home) = std::env::var_os("HOME") {
                let host_cfg = PathBuf::from(home).join(".claude");
                if host_cfg.exists() {
                    notes.push(format!(
                        "Host {} is not mounted into profile sessions.",
                        host_cfg.display()
                    ));
                }
            }
        }
        IntegrationId::Codex => {
            notes.push(
                "CODEX_HOME in the sandbox points at the profile (or ephemeral) home.".into(),
            );
        }
        IntegrationId::Git => {
            notes.push("GIT_CONFIG_GLOBAL isolates git identity per profile.".into());
        }
        IntegrationId::Npm => {
            notes.push("Registry tokens in the host ~/.npmrc are not visible in sessions.".into());
        }
        IntegrationId::Docker => {
            notes.push(
                "The Docker daemon socket is not mounted; adapters never grant access (SRS 14.4)."
                    .into(),
            );
        }
    }

    IntegrationInspectReport {
        id,
        name,
        resolved_binary: binary,
        version_line,
        execution_mounts,
        sandbox_environment,
        profile: profile_name.map(str::to_string),
        profile_config_root,
        notes,
    }
}

fn execution_mounts_for(id: IntegrationId, claude_on: bool, codex_on: bool) -> Vec<MountSpec> {
    match id {
        IntegrationId::ClaudeCode if claude_on => tool_execution_mounts(true, false),
        IntegrationId::Codex if codex_on => tool_execution_mounts(false, true),
        IntegrationId::ClaudeCode | IntegrationId::Codex => Vec::new(),
        IntegrationId::Git
        | IntegrationId::SshAgent
        | IntegrationId::Npm
        | IntegrationId::Docker => Vec::new(),
    }
}

fn read_version(binary: &std::path::Path, id: IntegrationId) -> Option<String> {
    if !matches!(
        id,
        IntegrationId::ClaudeCode
            | IntegrationId::Codex
            | IntegrationId::Git
            | IntegrationId::Npm
            | IntegrationId::Docker
    ) {
        return None;
    }
    let output = Command::new(binary).arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if line.is_empty() {
        None
    } else {
        Some(line)
    }
}

/// Build inspect report for a profile document's integration flags.
pub fn inspect_for_profile(
    id: IntegrationId,
    profile_home: &std::path::Path,
    profile_name: &str,
    opts: IntegrationBootstrapOptions,
) -> IntegrationInspectReport {
    let claude_on = opts.claude_code;
    let codex_on = opts.codex;
    inspect_integration(
        id,
        Some(profile_home),
        Some(profile_name),
        claude_on,
        codex_on,
    )
}
