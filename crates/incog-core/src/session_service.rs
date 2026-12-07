use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

use incog_credentials::{mounts_for_references, resolve_command_references, validate_references};
use incog_domain::ids::SessionId;
use incog_domain::policy::SecurityPolicy;
use incog_domain::session::{SessionLifecycleState, SessionType};
use incog_environment::resolve_shell;
use incog_policy::{compile_policy, validate_deny_vs_mounts};
use incog_profile::{ProfileLock, ProfileStore};
use incog_sandbox::traits::{default_backend, CommandSpec, SandboxBackend};
use incog_session::SessionManager;
use incog_storage::{RunningSessionInsert, SessionStore};
use tracing::instrument;

use crate::error::CoreError;

#[derive(Debug, Clone)]
pub struct CreateSessionRequest {
    pub temporary: bool,
    pub shell: Option<OsString>,
    pub policy: SecurityPolicy,
    pub policy_name: String,
    pub profile_name: Option<String>,
    /// When set, run this executable instead of an interactive shell.
    pub run_command: Option<Vec<String>>,
    /// Descriptive session name (FR-017), shown by `incog sessions`.
    pub name: Option<String>,
    /// Close after this many seconds (overrides `max_session_age`).
    pub max_age_secs: Option<u64>,
    /// Close after this many idle seconds (overrides `idle_timeout`).
    pub idle_timeout_secs: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct SessionResult {
    pub id: SessionId,
    pub exit_code: i32,
}

pub struct SessionService<B: SandboxBackend> {
    backend: B,
}

impl SessionService<incog_sandbox::bubblewrap::BubblewrapBackend> {
    pub fn new() -> Self {
        Self {
            backend: default_backend(),
        }
    }
}

impl Default for SessionService<incog_sandbox::bubblewrap::BubblewrapBackend> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: SandboxBackend> SessionService<B> {
    #[instrument(skip_all, fields(temporary = request.temporary, policy = %request.policy_name))]
    pub fn create(&self, mut request: CreateSessionRequest) -> Result<SessionResult, CoreError> {
        if request.temporary && request.profile_name.is_some() {
            return Err(CoreError::InvalidRequest(
                "`--profile` uses a persistent managed home; omit `--temporary`".into(),
            ));
        }

        if request.profile_name.is_none() && request.policy.name != "standard" {
            request.temporary = true;
        }
        let profile_doc = if let Some(ref name) = request.profile_name {
            Some(ProfileStore::load(name)?)
        } else {
            None
        };

        let session_type =
            if request.policy.filesystem_default == incog_domain::policy::FilesystemDefault::Deny {
                SessionType::Restricted
            } else if request.temporary {
                SessionType::Ephemeral
            } else {
                SessionType::Persistent
            };

        let command = build_command_spec(&request, profile_doc.as_ref())?;

        let mut session =
            SessionManager::begin_create(session_type, command.program.clone(), request.policy.id);
        if let Some(ref doc) = profile_doc {
            session.profile_id = Some(doc.profile_id().map_err(CoreError::InvalidRequest)?);
        }

        SessionManager::transition(&mut session, SessionLifecycleState::Validating)?;

        let _profile_lock = if let Some(ref name) = request.profile_name {
            Some(
                ProfileLock::try_acquire(name, &session.id.to_string())
                    .map_err(CoreError::ProfileLock)?,
            )
        } else {
            None
        };

        let config = incog_policy::load_config().unwrap_or_default();
        let mut plan = compile_policy(&request.policy)?;
        if config.defaults.network == incog_policy::DefaultNetwork::Disabled {
            // A global default can only take network away, never grant it.
            plan.network_disabled = true;
        }
        let keep_home = request.temporary && !config.general.cleanup_on_exit;
        plan.keep_ephemeral_home = keep_home;
        // Config expiry applies to incognito sessions; flags to any session.
        let from_config = |v: &Option<String>| {
            v.as_deref()
                .filter(|_| request.temporary)
                .and_then(|v| incog_domain::sandbox::parse_duration_secs(v).ok())
        };
        plan.max_age_secs = request
            .max_age_secs
            .or_else(|| from_config(&config.general.max_session_age));
        plan.idle_timeout_secs = request
            .idle_timeout_secs
            .or_else(|| from_config(&config.general.idle_timeout));
        plan.launch_cwd =
            incog_domain::sandbox::shareable_launch_dir().map(|p| p.display().to_string());
        plan.ephemeral = request.temporary;
        plan.session_marker_id = Some(session.id.to_string());
        if request.temporary && request.profile_name.is_none() {
            plan.ephemeral_shell_theme = config.shell.host_theme;
            plan.mounts
                .extend(incog_adapters::tool_execution_mounts(true, true));
            plan.extra_env
                .insert("INCOG_SESSION".into(), "ephemeral".into());
            plan.extra_env.insert("INCOG_SANDBOX".into(), "1".into());
            plan.extra_env
                .insert("INCOG_INDICATOR".into(), "incognito".into());
        }
        if let Some(ref doc) = profile_doc {
            let home = ProfileStore::home_path(&doc.name);
            if !home.is_dir() {
                return Err(CoreError::InvalidRequest(format!(
                    "profile home missing: {}; re-run `incog profile create`",
                    home.display()
                )));
            }
            plan.isolated_home = Some(home.display().to_string());
            plan.profile_name = Some(doc.name.clone());
            let home_path = ProfileStore::home_path(&doc.name);
            let _ = incog_environment::write_prompt_files(&home_path, "profile", &doc.name);
            let env_pairs = ProfileStore::apply_runtime_env(doc);
            plan.extra_env = env_pairs.into_iter().collect::<HashMap<_, _>>();
            plan.extra_env
                .insert("INCOG_SESSION".into(), "profile".into());
            plan.extra_env.insert("INCOG_SANDBOX".into(), "1".into());
            plan.extra_env
                .insert("INCOG_INDICATOR".into(), doc.name.clone());
            validate_references(&doc.credentials)?;
            let home_path = ProfileStore::home_path(&doc.name);
            let cred_mounts = mounts_for_references(&home_path, &doc.credentials)?;
            plan.mounts.extend(cred_mounts);
            // FR-044/046: secrets from external managers go only into this
            // session's environment, never to disk or the session database.
            plan.extra_env
                .extend(resolve_command_references(&doc.credentials)?);
            match profile_ssh_agent(
                doc.integrations.ssh_agent,
                plan.effective_policy.allow_ssh_agent,
                plan.filesystem_default_deny,
            ) {
                SshAgentDecision::Forward => plan.effective_policy.allow_ssh_agent = true,
                SshAgentDecision::BlockedByPolicy => eprintln!(
                    "warning: profile `{}` enables the SSH agent, but policy `{}` denies the \
                     filesystem by default; agent not forwarded (set allow_ssh_agent in the policy \
                     to allow it)",
                    doc.name, request.policy_name
                ),
                SshAgentDecision::Unchanged => {}
            }
            match profile_ssh_agent(
                doc.integrations.gpg_agent,
                plan.effective_policy.allow_gpg_agent,
                plan.filesystem_default_deny,
            ) {
                SshAgentDecision::Forward => plan.effective_policy.allow_gpg_agent = true,
                SshAgentDecision::BlockedByPolicy => eprintln!(
                    "warning: profile `{}` enables the gpg agent, but policy `{}` denies the \
                     filesystem by default; agent not forwarded (set allow_gpg_agent in the policy \
                     to allow it)",
                    doc.name, request.policy_name
                ),
                SshAgentDecision::Unchanged => {}
            }
            if plan.effective_policy.allow_gpg_agent {
                import_signing_public_key(&home_path, doc);
            }
            let opts = doc.integration_options();
            plan.mounts.extend(incog_adapters::tool_execution_mounts(
                opts.claude_code,
                opts.codex,
            ));
            if opts.claude_code {
                plan.mounts
                    .extend(incog_adapters::workspace_mounts_for_profile(&home_path));
            }
            let host_home = std::env::var("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default();
            if !host_home.as_os_str().is_empty() {
                if doc.shell_bootstrap.mode == incog_profile::ShellBootstrapMode::CopyHost {
                    // A copied host rc: mount what it references.
                    plan.mounts
                        .extend(incog_profile::shell_runtime_mounts(&home_path, &host_home));
                } else {
                    // Starter rc: the host's Oh My Zsh theme and plugins, the same
                    // narrow read-only binds as incognito (no .zshrc, no custom/*.zsh).
                    incog_profile::upgrade_starter_zshrc(&home_path);
                    let themed = config.shell.host_theme
                        && incog_environment::write_profile_host_theme(&home_path, &host_home)
                            .map_err(|e| {
                                CoreError::InvalidRequest(format!("profile shell: {e}"))
                            })?;
                    if themed {
                        plan.mounts.extend(
                            incog_environment::incognito_theme_mounts(&home_path, &host_home)
                                .map_err(|e| {
                                    CoreError::InvalidRequest(format!("profile shell: {e}"))
                                })?,
                        );
                    } else {
                        incog_environment::remove_profile_host_theme(&home_path);
                    }
                }
            }
        }
        validate_deny_vs_mounts(&request.policy, &plan)?;
        validate_implicit_mounts(&plan)?;
        let report = self.backend.validate(&plan)?;
        for warning in &report.warnings {
            eprintln!("warning: {warning}");
        }

        SessionManager::transition(&mut session, SessionLifecycleState::Preparing)?;
        // Record the session before its temporary home exists: every start
        // runs a recovery sweep, and a home whose session is not in the
        // database yet would be swept as an orphan by a concurrent start.
        let store = SessionStore::open_default()?;
        let profile_id = session.profile_id.map(|id| id.as_uuid().to_string());
        let policy_snapshot = serde_json::to_string(&plan.effective_policy).ok();
        store.insert_starting(&RunningSessionInsert {
            id: &session.id.to_string(),
            session_type: session_type_label(session.session_type, request.profile_name.as_deref()),
            shell: &command.program,
            policy_name: &request.policy_name,
            supervisor_pid: None,
            ephemeral_home: None,
            profile_name: request.profile_name.as_deref(),
            name: request.name.as_deref(),
            working_dir: plan.launch_cwd.as_deref(),
            profile_id: profile_id.as_deref(),
            policy_snapshot: policy_snapshot.as_deref(),
        })?;
        let mut prepared = match self.backend.prepare(&plan) {
            Ok(prepared) => prepared,
            Err(err) => {
                let _ =
                    store.finish_session(&session.id.to_string(), SessionLifecycleState::Failed);
                return Err(err.into());
            }
        };
        if request.temporary {
            store.attach_home(
                &session.id.to_string(),
                &prepared.home.display().to_string(),
            )?;
        }
        if request.temporary {
            // Tool integrations (Claude Code, Codex) scoped to the temporary home.
            let opts = incog_adapters::IntegrationBootstrapOptions::all_enabled();
            incog_adapters::bootstrap_profile_integrations(&prepared.home, opts)
                .map_err(|e| CoreError::InvalidRequest(format!("integration setup: {e}")))?;
            let env = incog_adapters::runtime_env_for_profile(&prepared.home, opts);
            prepared.extra_env.extend(env);
        }
        let tracked_id = session.id.to_string();
        prepared.on_spawn = Some(Box::new(move |pid| {
            let store = SessionStore::open_default().map_err(|e| e.to_string())?;
            store
                .set_supervisor_pid(&tracked_id, pid)
                .map_err(|e| e.to_string())?;
            let _ = incog_storage::write_supervisor_pid(&tracked_id, pid);
            Ok(())
        }));

        SessionManager::transition(&mut session, SessionLifecycleState::Running)?;

        let ephemeral_home = if request.temporary {
            Some(prepared.home.display().to_string())
        } else {
            None
        };

        let prepared_home = prepared.home.clone();
        tracing::info!(
            event = "session.start",
            session_id = %session.id,
            kind = session_type_label(session.session_type, request.profile_name.as_deref()),
            policy = %request.policy_name,
            profile = request.profile_name.as_deref().unwrap_or(""),
            temporary = request.temporary,
        );
        let execution = self.backend.execute(prepared, command);
        let id = session.id.to_string();
        let _ = store.set_state(&id, SessionLifecycleState::Terminating);
        let _ = store.set_state(&id, SessionLifecycleState::Cleaning);
        let cleanup = match ephemeral_home.as_deref() {
            Some(_) if keep_home => {
                let _ = store.set_cleanup_state(&id, "kept");
                Ok(())
            }
            Some(home) => {
                let path = PathBuf::from(home);
                let result = if path.exists() {
                    incog_cleanup::cleanup_if_owned(&path, &id)
                } else {
                    Ok(())
                };
                if let Err(err) = &result {
                    eprintln!(
                        "incog: could not remove the temporary home {} ({err}); run `incog recover`",
                        path.display()
                    );
                }
                let _ =
                    store.set_cleanup_state(&id, if result.is_ok() { "removed" } else { "failed" });
                result
            }
            None => Ok(()),
        };
        // A shell's exit status is that of the last command typed in it, so a
        // non-zero exit only marks the session failed for `incog run -- cmd`.
        let interactive = request.run_command.is_none();
        let failed = execution
            .as_ref()
            .map_or(true, |child| !interactive && child.exit_code != 0)
            || cleanup.is_err();
        SessionManager::transition(
            &mut session,
            if failed {
                SessionLifecycleState::Failed
            } else {
                SessionLifecycleState::Terminating
            },
        )?;
        SessionManager::transition(&mut session, SessionLifecycleState::Cleaning)?;
        let state = if failed {
            SessionLifecycleState::Failed
        } else {
            SessionLifecycleState::Completed
        };
        SessionManager::transition(&mut session, state)?;
        tracing::info!(
            event = "session.end",
            session_id = %session.id,
            state = ?state,
            exit_code = execution.as_ref().map(|c| c.exit_code).unwrap_or(-1),
            cleanup_ok = cleanup.is_ok(),
            home_kept = keep_home,
        );
        // The promise of an incognito shell, said out loud when you leave it.
        if request.temporary
            && interactive
            && !keep_home
            && cleanup.is_ok()
            && !prepared_home.exists()
            && std::io::IsTerminal::is_terminal(&std::io::stderr())
        {
            eprintln!("incog: removed {} (verified gone)", prepared_home.display());
        }
        if keep_home {
            store.mark_completed(&session.id.to_string(), state)?;
            eprintln!(
                "incog: cleanup_on_exit = false; temporary home kept at {}",
                prepared_home.display()
            );
        } else if request.temporary && config.privacy.persist_ephemeral_metadata {
            store.mark_completed(&session.id.to_string(), state)?;
        } else {
            store.finish_session(&session.id.to_string(), state)?;
        }
        incog_storage::remove_supervisor_pid(&session.id.to_string());
        cleanup?;
        let child = execution?;

        Ok(SessionResult {
            id: session.id,
            exit_code: child.exit_code,
        })
    }
}

/// A session record plus what is known about its process right now.
#[derive(Debug, Clone)]
pub struct SessionDetails {
    pub record: incog_storage::SessionRecord,
    pub pid: Option<u32>,
    pub process_alive: bool,
    /// Temporary resources the session owns (SRS 11.5).
    pub resources: Vec<incog_storage::SessionResource>,
}

impl<B: SandboxBackend> SessionService<B> {
    /// Running sessions, or recent history with `include_ended`.
    pub fn list(
        &self,
        include_ended: bool,
    ) -> Result<Vec<incog_storage::SessionRecord>, CoreError> {
        if include_ended {
            crate::sessions::list_recent_sessions(50)
        } else {
            crate::sessions::list_active_sessions()
        }
    }

    /// One session by id, unique id prefix or name.
    pub fn inspect(&self, key: &str) -> Result<Option<SessionDetails>, CoreError> {
        let Some(record) = crate::sessions::find_session(key)? else {
            return Ok(None);
        };
        let pid = crate::close::resolve_supervisor_pid(&record);
        let process_alive = pid.is_some_and(incog_process::is_alive);
        let resources = SessionStore::open_default()?.list_resources(&record.id)?;
        Ok(Some(SessionDetails {
            record,
            pid,
            process_alive,
            resources,
        }))
    }

    /// Stops a session's processes and cleans up its temporary home.
    pub fn terminate(&self, key: &str) -> Result<(), CoreError> {
        crate::close::close_session(key)
    }
}

fn session_type_label(session_type: SessionType, profile: Option<&str>) -> &'static str {
    if profile.is_some() {
        return "profile";
    }
    match session_type {
        SessionType::Ephemeral => "ephemeral",
        SessionType::Persistent => "persistent",
        SessionType::Restricted => "restricted",
    }
}

fn build_command_spec(
    request: &CreateSessionRequest,
    profile: Option<&incog_profile::ProfileDocument>,
) -> Result<CommandSpec, CoreError> {
    if let Some(argv) = &request.run_command {
        if argv.is_empty() {
            return Err(CoreError::InvalidRequest(
                "run command must not be empty".into(),
            ));
        }
        let mut args = argv.clone();
        let program = args.remove(0);
        return Ok(CommandSpec {
            program,
            args,
            cwd: None,
            non_interactive: true,
        });
    }

    let shell = if let Some(p) = profile {
        if let Some(ref sh) = p.shell {
            resolve_shell(Some(OsString::from(sh)))?
        } else {
            resolve_shell(request.shell.clone())?
        }
    } else {
        resolve_shell(request.shell.clone())?
    };
    Ok(CommandSpec {
        program: shell.display().to_string(),
        args: Vec::new(),
        cwd: None,
        non_interactive: false,
    })
}

pub fn resolve_shell_path(shell: Option<OsString>) -> Result<PathBuf, CoreError> {
    resolve_shell(shell).map_err(CoreError::from)
}
/// With the gpg agent forwarded, gpg in the session still needs the public
/// half of the signing key to sign. Copies it from the host keyring into the
/// profile's (public keys only; secret keys stay with the host agent).
fn import_signing_public_key(home: &std::path::Path, doc: &incog_profile::ProfileDocument) {
    let Some(key) = doc.git.signing_key.as_deref() else {
        return;
    };
    if !matches!(doc.git.signing_format.as_deref(), None | Some("openpgp"))
        || key.starts_with("key::")
    {
        return;
    }
    let gnupg = home.join(".gnupg");
    use std::os::unix::fs::PermissionsExt;
    if std::fs::create_dir_all(&gnupg).is_err()
        || std::fs::set_permissions(&gnupg, std::fs::Permissions::from_mode(0o700)).is_err()
    {
        return;
    }
    let exported = std::process::Command::new("gpg")
        .args(["--batch", "--no-autostart", "--export", key])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let Ok(exported) = exported.map(|o| o.stdout) else {
        return;
    };
    if exported.is_empty() {
        eprintln!(
            "warning: gpg signing key {key} not found in the host keyring; signing will fail"
        );
        return;
    }
    let child = std::process::Command::new("gpg")
        .arg("--homedir")
        .arg(&gnupg)
        .args(["--batch", "--no-autostart", "--import"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if let Ok(mut child) = child {
        use std::io::Write;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&exported);
        }
        let _ = child.wait();
    }
}

#[derive(Debug, PartialEq, Eq)]
enum SshAgentDecision {
    Forward,
    BlockedByPolicy,
    Unchanged,
}

/// Profile opt-in for SSH agent forwarding (FR-090).
///
/// A profile may add the agent to permissive policies, but never to a
/// default-deny policy: adapters must not widen a restrictive policy (SRS §14.4).
/// A policy that itself sets `allow_ssh_agent` keeps forwarding regardless.
fn profile_ssh_agent(
    profile_wants: bool,
    policy_allows: bool,
    policy_default_deny: bool,
) -> SshAgentDecision {
    match (profile_wants, policy_allows, policy_default_deny) {
        (true, false, false) => SshAgentDecision::Forward,
        (true, false, true) => SshAgentDecision::BlockedByPolicy,
        _ => SshAgentDecision::Unchanged,
    }
}

fn validate_implicit_mounts(plan: &incog_domain::sandbox::SandboxPlan) -> Result<(), CoreError> {
    if plan.effective_policy.name == "standard" {
        return Ok(());
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Ok(());
    };
    // Mount paths are canonical; HOME may hold `..` or a symlink.
    let home = std::fs::canonicalize(&home).unwrap_or(home);
    let profile = plan
        .profile_name
        .as_ref()
        .map(|name| ProfileStore::load(name))
        .transpose()?;
    let opts = profile
        .as_ref()
        .map(|p| p.integration_options())
        .unwrap_or_else(incog_adapters::IntegrationBootstrapOptions::all_enabled);
    let tool_mounts = incog_adapters::tool_execution_mounts(opts.claude_code, opts.codex);
    let shared_shell: Vec<PathBuf> = incog_environment::shared_identity_paths(&home)
        .into_iter()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .collect();
    for mount in &plan.mounts {
        // Explicit policy and credential grants are deliberate exceptions.
        if plan.effective_policy.filesystem_rules.iter().any(|r| {
            r.access != incog_domain::policy::FilesystemAccess::Deny
                && incog_policy::expand_policy_path(&r.path) == mount.host
        }) {
            continue;
        }
        if let Some(doc) = &profile {
            let profile_home = ProfileStore::home_path(&doc.name);
            if doc.credentials.iter().any(|c| {
                !c.imported
                    && incog_policy::expand_policy_path(&c.path) == mount.host
                    && profile_home.join(&c.target) == mount.target
            }) {
                continue;
            }
        }
        // These were narrowed and checked against secret stores by the execution adapter.
        if tool_mounts
            .iter()
            .any(|tool| tool.host == mount.host && tool.target == mount.target && mount.read_only)
        {
            continue;
        }
        let path =
            std::fs::canonicalize(&mount.host).unwrap_or_else(|_| PathBuf::from(&mount.host));
        // A known plugin's own directory or a shell tool's config file, which
        // may sit under ~/.config or ~/.local/share (see incognito_theme).
        if mount.read_only && shared_shell.contains(&path) {
            continue;
        }
        if plan
            .isolated_home
            .as_ref()
            .is_some_and(|h| path.starts_with(h))
        {
            continue;
        }
        for rel in incog_domain::sandbox::IDENTITY_DIRS {
            let denied = home.join(rel);
            if path.starts_with(&denied) || denied.starts_with(&path) {
                return Err(CoreError::InvalidRequest(format!(
                    "implicit mount exposes host identity data: {}",
                    path.display()
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_ssh_agent_never_widens_default_deny_policy() {
        use SshAgentDecision::*;
        assert_eq!(profile_ssh_agent(true, false, false), Forward);
        assert_eq!(profile_ssh_agent(true, false, true), BlockedByPolicy);
        assert_eq!(profile_ssh_agent(false, false, false), Unchanged);
        // Policy-level grant is left as is (already forwarding).
        assert_eq!(profile_ssh_agent(true, true, true), Unchanged);
        assert_eq!(profile_ssh_agent(false, true, false), Unchanged);
    }
}
