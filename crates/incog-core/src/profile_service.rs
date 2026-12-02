use incog_domain::credentials::CredentialReference;
use incog_profile::{ProfileDocument, ProfileError, ProfileStore, ProfileSummary, ProfileUpdate};

use crate::error::CoreError;

pub fn create_profile(name: &str, description: Option<&str>) -> Result<ProfileDocument, CoreError> {
    ProfileStore::create(name, description.map(str::to_string)).map_err(map_profile_error)
}

pub fn create_profile_with_options(
    name: &str,
    description: Option<&str>,
    copy_shell_config: bool,
) -> Result<ProfileDocument, CoreError> {
    ProfileStore::create_with_options(name, description.map(str::to_string), copy_shell_config)
        .map_err(map_profile_error)
}

pub fn import_profile_shell_config(name: &str) -> Result<ProfileDocument, CoreError> {
    ProfileStore::import_shell_config(name).map_err(map_profile_error)
}

pub fn list_profiles() -> Result<Vec<ProfileSummary>, CoreError> {
    ProfileStore::list().map_err(map_profile_error)
}

pub fn show_profile(name: &str) -> Result<ProfileDocument, CoreError> {
    ProfileStore::load(name).map_err(map_profile_error)
}

pub fn update_profile(name: &str, patch: ProfileUpdate) -> Result<ProfileDocument, CoreError> {
    ProfileStore::update(name, patch).map_err(map_profile_error)
}

pub fn set_profile_tool(
    profile: &str,
    tool: incog_profile::ToolAdapter,
) -> Result<ProfileDocument, CoreError> {
    ProfileStore::set_tool(profile, tool).map_err(map_profile_error)
}

pub fn remove_profile_tool(profile: &str, name: &str) -> Result<ProfileDocument, CoreError> {
    ProfileStore::remove_tool(profile, name).map_err(map_profile_error)
}

/// FR-072: the variables a profile session gets from Incog and the profile.
pub fn profile_runtime_env(name: &str) -> Result<Vec<(String, String)>, CoreError> {
    let doc = ProfileStore::load(name).map_err(map_profile_error)?;
    let mut pairs = ProfileStore::apply_runtime_env(&doc);
    pairs.sort();
    pairs.dedup_by(|a, b| a.0 == b.0);
    Ok(pairs)
}

pub fn delete_profile(name: &str) -> Result<(), CoreError> {
    ProfileStore::delete(name).map_err(map_profile_error)
}

pub fn add_profile_credential(
    profile: &str,
    cred_name: &str,
    host_path: &str,
    target: Option<&str>,
    import: bool,
) -> Result<ProfileDocument, CoreError> {
    ProfileStore::add_credential(profile, cred_name, host_path, target, import)
        .map_err(map_profile_error)
}

pub fn add_profile_command_credential(
    profile: &str,
    cred_name: &str,
    command: Vec<String>,
    env: &str,
) -> Result<ProfileDocument, CoreError> {
    ProfileStore::add_command_credential(profile, cred_name, command, env)
        .map_err(map_profile_error)
}

pub fn remove_profile_credential(
    profile: &str,
    cred_name: &str,
) -> Result<ProfileDocument, CoreError> {
    ProfileStore::remove_credential(profile, cred_name).map_err(map_profile_error)
}

pub fn list_profile_credentials(name: &str) -> Result<Vec<CredentialReference>, CoreError> {
    Ok(ProfileStore::load(name)
        .map_err(map_profile_error)?
        .credentials)
}

fn map_profile_error(err: ProfileError) -> CoreError {
    match err {
        ProfileError::NotFound(name) => {
            CoreError::InvalidRequest(format!("profile not found: {name}"))
        }
        ProfileError::AlreadyExists(name) => {
            CoreError::InvalidRequest(format!("profile already exists: {name}"))
        }
        ProfileError::Invalid(msg) | ProfileError::Io(msg) => CoreError::InvalidRequest(msg),
        ProfileError::Lock(e) => CoreError::ProfileLock(e),
        ProfileError::Credential(e) => CoreError::Credential(e),
    }
}
