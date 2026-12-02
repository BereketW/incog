use std::fs;
use std::path::PathBuf;

use incog_adapters::git::{write_profile_git_config, GitIdentity};
use incog_environment::bootstrap_ephemeral_home;
use serde::Serialize;
use thiserror::Error;

use incog_credentials::{
    add_command_reference, add_reference, import_file_to_profile, validate_references,
    CredentialError,
};

use crate::document::{ProfileDocument, ProfileUpdate};
use crate::paths::{
    ensure_profile_dirs, profile_config_dir, profile_config_path, profile_data_root, profile_home,
    validate_profile_name,
};

#[derive(Debug, Error)]
pub enum ProfileError {
    #[error("profile not found: {0}")]
    NotFound(String),

    #[error("profile already exists: {0}")]
    AlreadyExists(String),

    #[error("{0}")]
    Invalid(String),

    #[error(transparent)]
    Lock(#[from] crate::lock::LockError),

    #[error(transparent)]
    Credential(#[from] CredentialError),

    #[error("{0}")]
    Io(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileSummary {
    pub name: String,
    pub id: String,
    pub description: Option<String>,
    pub default_policy: String,
    pub home: PathBuf,
}

pub struct ProfileStore;

impl ProfileStore {
    pub fn create(
        name: &str,
        description: Option<String>,
    ) -> Result<ProfileDocument, ProfileError> {
        Self::create_with_options(name, description, false)
    }

    pub fn create_with_options(
        name: &str,
        description: Option<String>,
        copy_shell_config: bool,
    ) -> Result<ProfileDocument, ProfileError> {
        validate_profile_name(name).map_err(ProfileError::Invalid)?;
        ensure_profile_dirs().map_err(|e| ProfileError::Io(e.to_string()))?;
        let path = profile_config_path(name);
        if profile_exists(name) {
            return Err(ProfileError::AlreadyExists(name.to_string()));
        }
        let mut doc = ProfileDocument::new(name, description).map_err(ProfileError::Invalid)?;
        if copy_shell_config {
            doc = doc.with_copy_host_shell();
        }
        let home = profile_home(name);
        incog_storage::ensure_private_dir(&home).map_err(|e| ProfileError::Io(e.to_string()))?;
        bootstrap_profile_tree(&home, &doc)?;
        save_document(&path, &doc)?;
        Ok(doc)
    }

    pub fn list() -> Result<Vec<ProfileSummary>, ProfileError> {
        ensure_profile_dirs().map_err(|e| ProfileError::Io(e.to_string()))?;
        let dir = profile_config_dir();
        let Ok(read) = fs::read_dir(dir) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("toml") {
                continue;
            }
            if let Ok(doc) = load_document(&path) {
                out.push(ProfileSummary {
                    name: doc.name.clone(),
                    id: doc.id.clone(),
                    description: doc.description.clone(),
                    default_policy: doc.default_policy.clone(),
                    home: profile_home(&doc.name),
                });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    pub fn load(name: &str) -> Result<ProfileDocument, ProfileError> {
        let path = profile_config_path(name);
        if !path.exists() {
            return Err(ProfileError::NotFound(name.to_string()));
        }
        load_document(&path)
    }

    pub fn save(doc: &ProfileDocument) -> Result<(), ProfileError> {
        let path = profile_config_path(&doc.name);
        let mut stamped = doc.clone();
        stamped.updated_at = Some(incog_domain::ids::unix_now());
        save_document(&path, &stamped)
    }

    pub fn update(name: &str, patch: ProfileUpdate) -> Result<ProfileDocument, ProfileError> {
        let mut doc = Self::load(name)?;
        doc.apply_update(&patch);
        doc.validate().map_err(ProfileError::Invalid)?;
        validate_references(&doc.credentials)?;
        let home = profile_home(name);
        bootstrap_profile_tree(&home, &doc)?;
        if patch.copy_shell_config == Some(true) {
            crate::shell_bootstrap::import_host_shell_config(&home, &doc)
                .map_err(ProfileError::Io)?;
        }
        Self::save(&doc)?;
        Ok(doc)
    }

    pub fn import_shell_config(name: &str) -> Result<ProfileDocument, ProfileError> {
        let mut doc = Self::load(name)?;
        doc.shell_bootstrap.mode = crate::document::ShellBootstrapMode::CopyHost;
        doc.shell_bootstrap.copy_host_on_create = true;
        let home = profile_home(name);
        crate::shell_bootstrap::import_host_shell_config(&home, &doc).map_err(ProfileError::Io)?;
        Self::save(&doc)?;
        Ok(doc)
    }

    pub fn add_credential(
        name: &str,
        cred_name: &str,
        host_path: &str,
        target: Option<&str>,
        import: bool,
    ) -> Result<ProfileDocument, ProfileError> {
        let mut doc = Self::load(name)?;
        let mut cred = add_reference(&mut doc.credentials, cred_name, host_path, target)?;
        if import {
            import_file_to_profile(&profile_home(name), &cred)?;
            cred.imported = true;
            if let Some(entry) = doc.credentials.iter_mut().find(|c| c.name == cred.name) {
                entry.imported = true;
            }
        }
        validate_references(&doc.credentials)?;
        Self::save(&doc)?;
        Ok(doc)
    }

    /// FR-044: a secret fetched at session start by a host command.
    pub fn add_command_credential(
        name: &str,
        cred_name: &str,
        command: Vec<String>,
        env: &str,
    ) -> Result<ProfileDocument, ProfileError> {
        let mut doc = Self::load(name)?;
        if doc.environment.contains_key(env) {
            return Err(ProfileError::Invalid(format!(
                "{env} is already a plain profile environment variable"
            )));
        }
        add_command_reference(&mut doc.credentials, cred_name, command, env)?;
        validate_references(&doc.credentials)?;
        Self::save(&doc)?;
        Ok(doc)
    }

    /// FR-093: register a tool whose config lives inside the profile home.
    pub fn set_tool(
        profile: &str,
        tool: crate::document::ToolAdapter,
    ) -> Result<ProfileDocument, ProfileError> {
        let mut doc = Self::load(profile)?;
        doc.tools.retain(|t| t.name != tool.name);
        doc.tools.push(tool);
        doc.validate().map_err(ProfileError::Invalid)?;
        bootstrap_profile_tree(&profile_home(profile), &doc)?;
        Self::save(&doc)?;
        Ok(doc)
    }

    pub fn remove_tool(profile: &str, name: &str) -> Result<ProfileDocument, ProfileError> {
        let mut doc = Self::load(profile)?;
        let before = doc.tools.len();
        doc.tools.retain(|t| t.name != name);
        if doc.tools.len() == before {
            return Err(ProfileError::Invalid(format!("tool not found: {name}")));
        }
        Self::save(&doc)?;
        Ok(doc)
    }

    pub fn remove_credential(
        profile: &str,
        cred_name: &str,
    ) -> Result<ProfileDocument, ProfileError> {
        let mut doc = Self::load(profile)?;
        let before = doc.credentials.len();
        doc.credentials.retain(|c| c.name != cred_name);
        if doc.credentials.len() == before {
            return Err(ProfileError::Invalid(format!(
                "credential not found: {cred_name}"
            )));
        }
        Self::save(&doc)?;
        Ok(doc)
    }

    pub fn delete(name: &str) -> Result<(), ProfileError> {
        let doc = Self::load(name)?;
        let _lock = crate::lock::ProfileLock::try_acquire(name, "profile-delete")?;
        let home = profile_home(name);
        let marker = fs::read_to_string(home.join(".incog-session"))
            .map_err(|e| ProfileError::Io(e.to_string()))?;
        if marker.trim() != doc.id {
            return Err(ProfileError::Invalid(
                "profile ownership marker does not match; refusing deletion".into(),
            ));
        }
        let config = profile_config_path(name);
        if !config.exists() {
            return Err(ProfileError::NotFound(name.to_string()));
        }
        let home = profile_home(name);
        if home.exists() {
            fs::remove_dir_all(&home).map_err(|e| ProfileError::Io(e.to_string()))?;
        }
        fs::remove_file(&config).map_err(|e| ProfileError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn home_path(name: &str) -> PathBuf {
        profile_home(name)
    }

    pub fn apply_runtime_env(doc: &ProfileDocument) -> Vec<(String, String)> {
        let mut pairs = Vec::new();
        pairs.push(("INCOG_PROFILE".into(), doc.name.clone()));
        pairs.push(("INCOG_IDENTITY".into(), doc.name.clone()));
        for (k, v) in &doc.environment {
            pairs.push((k.clone(), v.clone()));
        }
        let home = profile_home(&doc.name);
        let opts = doc.integration_options();
        pairs.extend(incog_adapters::git::runtime_env(&home));
        pairs.extend(incog_adapters::runtime_env_for_profile(&home, opts));
        for tool in &doc.tools {
            for (var, path) in &tool.env {
                pairs.push((var.clone(), home.join(path).display().to_string()));
            }
        }
        pairs
    }
}

fn bootstrap_profile_tree(
    home: &std::path::Path,
    doc: &ProfileDocument,
) -> Result<(), ProfileError> {
    bootstrap_ephemeral_home(home, &doc.id).map_err(|e| ProfileError::Io(e.to_string()))?;
    let git = GitIdentity {
        user_name: doc.git.user_name.clone(),
        user_email: doc.git.user_email.clone(),
        signing_key: doc.git.signing_key.clone(),
        signing_format: doc.git.signing_format.clone(),
        sign_commits: doc.git.sign_commits,
    };
    for tool in &doc.tools {
        for path in tool.env.values() {
            if let Some(parent) = home.join(path).parent() {
                fs::create_dir_all(parent).map_err(|e| ProfileError::Io(e.to_string()))?;
            }
        }
    }
    write_profile_git_config(home, &git).map_err(|e| ProfileError::Io(e.to_string()))?;
    incog_adapters::bootstrap_profile_integrations(home, doc.integration_options())
        .map_err(ProfileError::Io)?;
    write_shell_identity(home, doc)?;
    crate::shell_bootstrap::apply_shell_bootstrap(home, doc).map_err(ProfileError::Io)?;
    Ok(())
}

fn write_shell_identity(home: &std::path::Path, doc: &ProfileDocument) -> Result<(), ProfileError> {
    incog_environment::write_prompt_files(home, "profile", &doc.name)
        .map_err(|e| ProfileError::Io(e.to_string()))?;
    let marker = home.join(".profile.incog");
    let mut body = fs::read_to_string(&marker).map_err(|e| ProfileError::Io(e.to_string()))?;
    for (k, v) in &doc.environment {
        body.push_str(&format!("export {k}='{}'\n", escape_single(v)));
    }
    fs::write(&marker, body).map_err(|e| ProfileError::Io(e.to_string()))?;
    Ok(())
}

fn escape_single(value: &str) -> String {
    value.replace('\'', "'\\''")
}

fn load_document(path: &std::path::Path) -> Result<ProfileDocument, ProfileError> {
    let text = fs::read_to_string(path).map_err(|e| ProfileError::Io(e.to_string()))?;
    let doc: ProfileDocument =
        toml::from_str(&text).map_err(|e| ProfileError::Invalid(e.to_string()))?;
    incog_domain::format::check_format_version(&format!("profile {}", doc.name), Some(doc.version))
        .map_err(ProfileError::Invalid)?;
    doc.validate()
        .map_err(|e| ProfileError::Invalid(format!("profile {}: {e}", doc.name)))?;
    Ok(doc)
}

fn save_document(path: &std::path::Path, doc: &ProfileDocument) -> Result<(), ProfileError> {
    let text = toml::to_string_pretty(doc).map_err(|e| ProfileError::Invalid(e.to_string()))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| ProfileError::Io(e.to_string()))?;
    }
    fs::write(path, text).map_err(|e| ProfileError::Io(e.to_string()))?;
    Ok(())
}

pub(crate) fn profile_exists(name: &str) -> bool {
    profile_config_path(name).exists()
}

#[allow(dead_code)]
pub fn profile_data_root_dir() -> PathBuf {
    profile_data_root()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn create_list_roundtrip() {
        let _env = crate::testing::env_test_lock();
        let tmp = TempDir::new().unwrap();
        unsafe {
            std::env::set_var("XDG_CONFIG_HOME", tmp.path().join("config"));
            std::env::set_var("XDG_DATA_HOME", tmp.path().join("data"));
        }
        let doc = ProfileStore::create("work", Some("day job".into())).expect("create");
        assert_eq!(doc.name, "work");
        let list = ProfileStore::list().expect("list");
        assert_eq!(list.len(), 1);
        assert!(ProfileStore::home_path("work").is_dir());
        assert!(profile_exists("work"));

        let patch = ProfileUpdate {
            description: Some(Some("updated".into())),
            default_policy: Some("restricted".into()),
            shell: None,
            git_user_name: None,
            git_user_email: Some(Some("work@example.com".into())),
            environment_set: vec![("TEAM_ROLE".into(), "engineer".into())],
            environment_unset: vec![],
            claude_code: None,
            codex: None,
            ssh_agent: Some(true),
            copy_shell_config: None,
            ..ProfileUpdate::default()
        };
        let updated = ProfileStore::update("work", patch).expect("update");
        assert_eq!(updated.default_policy, "restricted");
        assert_eq!(updated.git.user_email.as_deref(), Some("work@example.com"));
        assert!(updated.integrations.ssh_agent);
        assert!(ProfileStore::load("work").unwrap().integrations.ssh_agent);
    }
}
