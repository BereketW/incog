use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

use incog_domain::ids::SessionId;
use incog_domain::policy::SecurityPolicy;
use incog_domain::session::{SessionLifecycleState, SessionType};
use incog_environment::resolve_shell;
use incog_policy::{compile_policy, validate_deny_vs_mounts};
use incog_credentials::{mounts_for_references, validate_references};
use incog_profile::{ProfileLock, ProfileStore};
use incog_sandbox::traits::{CommandSpec, SandboxBackend, default_backend};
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

impl<B: SandboxBackend> SessionService<B> {
    #[instrument(skip_all, fields(temporary = request.temporary, policy = %request.policy_name))]
    pub fn create(&self, request: CreateSessionRequest) -> Result<SessionResult, CoreError> {
        if request.temporary && request.profile_name.is_some() {
            return Err(CoreError::InvalidRequest(
                "`--profile` uses a persistent managed home; omit `--temporary`".into(),
            ));
        }

        let profile_doc = if let Some(ref name) = request.profile_name {
            Some(ProfileStore::load(name)?)
        } else {
            None
        };

        let session_type = if request.temporary {
            SessionType::Ephemeral
        } else if profile_doc.is_some() {
            SessionType::Persistent
        } else {
            SessionType::Persistent
        };

        let command = build_command_spec(&request, profile_doc.as_ref())?;

        let mut session = SessionManager::begin_create(session_type, command.program.clone());
        if let Some(ref doc) = profile_doc {
            session.profile_id = Some(
                doc.profile_id()
                    .map_err(|e| CoreError::InvalidRequest(e))?,
            );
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

        let mut plan = compile_policy(&request.policy)?;
        plan.launch_cwd = std::env::current_dir()
            .ok()
            .map(|p| p.display().to_string());
        plan.ephemeral = request.temporary;
        plan.session_marker_id = Some(session.id.to_string());
        if request.temporary && request.profile_name.is_none() {
            plan.mounts.extend(incog_adapters::tool_execution_mounts(true, true));
            plan.extra_env.insert("INCOG_SESSION".into(), "ephemeral".into());
            plan.extra_env.insert("INCOG_SANDBOX".into(), "1".into());
            plan.extra_env.insert("INCOG_INDICATOR".into(), "incognito".into());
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
            plan.extra_env.insert("INCOG_SESSION".into(), "profile".into());
            plan.extra_env.insert("INCOG_SANDBOX".into(), "1".into());
            plan.extra_env.insert("INCOG_INDICATOR".into(), doc.name.clone());
            validate_references(&doc.credentials)?;
            let home_path = ProfileStore::home_path(&doc.name);
            let cred_mounts = mounts_for_references(&home_path, &doc.credentials)?;
            plan.mounts.extend(cred_mounts);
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
                plan.mounts
                    .extend(incog_profile::shell_runtime_mounts(&home_path, &host_home));
            }
        }
        validate_deny_vs_mounts(&request.policy, &plan)?;
        let report = self.backend.validate(&plan)?;
        for warning in &report.warnings {
            eprintln!("warning: {warning}");
        }

        SessionManager::transition(&mut session, SessionLifecycleState::Preparing)?;
        let prepared = self.backend.prepare(&plan)?;

        SessionManager::transition(&mut session, SessionLifecycleState::Running)?;

        let ephemeral_home = if request.temporary {
            Some(prepared.home.display().to_string())
        } else {
            None
        };
        let ephemeral_home_probe = ephemeral_home.clone();

        let store = SessionStore::open_default().ok();
        if let Some(store) = &store {
            let _ = store.upsert_running(&RunningSessionInsert {
                id: &session.id.to_string(),
                session_type: session_type_label(session.session_type, request.profile_name.as_deref()),
                shell: &command.program,
                policy_name: &request.policy_name,
                supervisor_pid: None,
                ephemeral_home: ephemeral_home.as_deref(),
                profile_name: request.profile_name.as_deref(),
            });
        }

        let child = self.backend.execute(prepared, command)?;

        if let Some(store) = &store {
            let id = session.id.to_string();
            let _ = store.mark_completed(&id, SessionLifecycleState::Completed);
            incog_storage::remove_supervisor_pid(&id);
        }

        if request.temporary {
            if let Some(home) = ephemeral_home_probe {
                let path = std::path::PathBuf::from(&home);
                if path.exists() {
                    tracing::warn!(
                        "ephemeral home still present after session: {}",
                        path.display()
                    );
                }
            }
        }

        SessionManager::transition(&mut session, SessionLifecycleState::Terminating)?;
        SessionManager::transition(&mut session, SessionLifecycleState::Cleaning)?;
        SessionManager::transition(&mut session, SessionLifecycleState::Completed)?;

        Ok(SessionResult {
            id: session.id,
            exit_code: child.exit_code,
        })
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