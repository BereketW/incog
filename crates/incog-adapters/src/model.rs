//! Shared integration types (detection / profile / execution).

use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationId {
    Git,
    SshAgent,
    ClaudeCode,
    Codex,
    Npm,
    Docker,
}

impl IntegrationId {
    pub const ALL: [IntegrationId; 6] = [
        IntegrationId::Git,
        IntegrationId::SshAgent,
        IntegrationId::ClaudeCode,
        IntegrationId::Codex,
        IntegrationId::Npm,
        IntegrationId::Docker,
    ];
}

/// What an adapter declares about the tool it handles (SRS 14.2).
#[derive(Debug, Clone, Serialize)]
pub struct AdapterSpec {
    pub application: &'static str,
    pub supported_versions: &'static str,
    pub config_paths: &'static str,
    pub authentication: &'static str,
    pub credential_references: &'static str,
    pub environment: &'static str,
    pub persistent_state: &'static str,
    pub cleanup: &'static str,
    pub limitations: &'static str,
}

pub fn adapter_spec(id: IntegrationId) -> AdapterSpec {
    match id {
        IntegrationId::Git => AdapterSpec {
            application: "Git",
            supported_versions: "2.x (gpg.format=ssh signing needs 2.34+)",
            config_paths: "$HOME/.gitconfig in the profile home",
            authentication: "SSH keys via the forwarded agent, HTTPS via credential helpers in the profile",
            credential_references: "signing key; `incog profile credential` for tokens",
            environment: "GIT_CONFIG_GLOBAL",
            persistent_state: "profile home; nothing kept from incognito sessions",
            cleanup: "removed with the temporary home",
            limitations: "a repo's own .git/config still applies; system /etc/gitconfig is read",
        },
        IntegrationId::SshAgent => AdapterSpec {
            application: "OpenSSH agent",
            supported_versions: "any agent speaking the ssh-agent protocol",
            config_paths: "none; ~/.ssh is never mounted",
            authentication: "keys stay in the host agent; sessions can use them, not read them",
            credential_references: "the agent socket only",
            environment: "SSH_AUTH_SOCK=/run/incog/ssh-auth.sock",
            persistent_state: "none",
            cleanup: "socket unmounted when the session ends",
            limitations: "off by default; default-deny policies need allow_ssh_agent in the policy",
        },
        IntegrationId::ClaudeCode => AdapterSpec {
            application: "Claude Code",
            supported_versions: "versions that honour CLAUDE_CONFIG_DIR",
            config_paths: "$HOME/.config/claude in the profile home",
            authentication: "its own login, stored under CLAUDE_CONFIG_DIR",
            credential_references: "none; log in inside the profile or import with `incog integrations import claude`",
            environment: "CLAUDE_CONFIG_DIR",
            persistent_state: "profile home; incognito logins vanish with the session",
            cleanup: "removed with the temporary home",
            limitations: "host install mounted read-only to run it; host ~/.claude is not shared",
        },
        IntegrationId::Codex => AdapterSpec {
            application: "Codex CLI",
            supported_versions: "versions that honour CODEX_HOME",
            config_paths: "$HOME/.codex in the profile home",
            authentication: "its own login, stored under CODEX_HOME",
            credential_references: "none; log in inside the profile",
            environment: "CODEX_HOME",
            persistent_state: "profile home; incognito logins vanish with the session",
            cleanup: "removed with the temporary home",
            limitations: "host install mounted read-only to run it",
        },
        IntegrationId::Npm => AdapterSpec {
            application: "npm and pnpm",
            supported_versions: "npm 7+, pnpm 7+",
            config_paths: "$HOME/.npmrc; pnpm under $XDG_CONFIG_HOME/pnpm",
            authentication: "registry tokens in the profile's .npmrc",
            credential_references: "`incog profile credential add P NAME --env NPM_TOKEN -- ...` with `${NPM_TOKEN}` in .npmrc",
            environment: "npm_config_userconfig, npm_config_cache",
            persistent_state: "profile home (config, cache); host ~/.npmrc is not read",
            cleanup: "removed with the temporary home",
            limitations: "a project's own .npmrc still applies",
        },
        IntegrationId::Docker => AdapterSpec {
            application: "Docker CLI",
            supported_versions: "any version that honours DOCKER_CONFIG",
            config_paths: "$HOME/.docker in the profile home (0700)",
            authentication: "registry logins in the profile's config.json",
            credential_references: "credential helpers configured in the profile",
            environment: "DOCKER_CONFIG",
            persistent_state: "profile home; host ~/.docker is not read",
            cleanup: "removed with the temporary home",
            limitations: "the daemon socket is not mounted, so only daemon-less commands (login, context, buildx config) work unless a policy grants the socket explicitly; secret-service credential helpers need D-Bus, which sessions do not get",
        },
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationAvailability {
    Installed,
    NotFound,
    Optional { note: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationProbe {
    pub id: IntegrationId,
    pub name: &'static str,
    pub availability: IntegrationAvailability,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary: Option<PathBuf>,
    pub isolation_summary: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct MountLine {
    pub host: String,
    pub target: String,
    pub access: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntegrationInspectReport {
    pub id: IntegrationId,
    pub name: &'static str,
    pub resolved_binary: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_line: Option<String>,
    pub execution_mounts: Vec<MountLine>,
    pub sandbox_environment: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_config_root: Option<String>,
    pub notes: Vec<String>,
}

pub fn parse_tool_name(raw: &str) -> Option<IntegrationId> {
    match raw.trim().to_lowercase().as_str() {
        "git" => Some(IntegrationId::Git),
        "ssh" | "ssh-agent" | "ssh_agent" => Some(IntegrationId::SshAgent),
        "claude" | "claude-code" | "claude_code" | "claudecode" => Some(IntegrationId::ClaudeCode),
        "codex" => Some(IntegrationId::Codex),
        "npm" | "pnpm" => Some(IntegrationId::Npm),
        "docker" => Some(IntegrationId::Docker),
        _ => None,
    }
}
