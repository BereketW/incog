//! Host and profile integration introspection (FR-091).

use incog_adapters::{
    claude, host_claude_config_dir, import_claude_workspace, inspect_for_profile,
    inspect_integration, parse_tool_name, probe_host_integrations, status_for_profile_home,
    ClaudeImportOptions, ClaudeImportReport, IntegrationBootstrapOptions, IntegrationInspectReport,
    IntegrationProbe, ProfileIntegrationStatus,
};
use incog_profile::ProfileStore;

use crate::error::CoreError;

pub fn list_host_integrations() -> Vec<IntegrationProbe> {
    probe_host_integrations()
}

pub fn list_profile_integrations(
    profile: &str,
) -> Result<Vec<ProfileIntegrationStatus>, CoreError> {
    let doc = ProfileStore::load(profile)?;
    let home = ProfileStore::home_path(&doc.name);
    if !home.is_dir() {
        return Err(CoreError::InvalidRequest(format!(
            "profile home missing: {}",
            home.display()
        )));
    }
    Ok(status_for_profile_home(
        &home,
        doc.integrations.claude_code,
        doc.integrations.codex,
    ))
}

/// Copy Claude Code workspace data from host or another profile into `profile` (explicit opt-in).
pub fn import_claude_workspace_to_profile(
    profile: &str,
    from: &str,
    opts: ClaudeImportOptions,
) -> Result<ClaudeImportReport, CoreError> {
    let doc = ProfileStore::load(profile)?;
    let dest_home = ProfileStore::home_path(&doc.name);
    if !dest_home.is_dir() {
        return Err(CoreError::InvalidRequest(format!(
            "profile home missing: {}",
            dest_home.display()
        )));
    }
    let dest = claude::profile_config_dir(&dest_home);
    let source = if from == "host" {
        host_claude_config_dir().ok_or_else(|| {
            CoreError::InvalidRequest(
                "no host Claude config found (~/.claude or CLAUDE_CONFIG_DIR)".into(),
            )
        })?
    } else {
        let from_doc = ProfileStore::load(from)?;
        let from_home = ProfileStore::home_path(&from_doc.name);
        if !from_home.is_dir() {
            return Err(CoreError::InvalidRequest(format!(
                "source profile home missing: {}",
                from_home.display()
            )));
        }
        claude::profile_config_dir(&from_home)
    };
    import_claude_workspace(&source, &dest, &opts).map_err(CoreError::InvalidRequest)
}

pub fn inspect_tool(
    tool: &str,
    profile_name: Option<&str>,
) -> Result<IntegrationInspectReport, CoreError> {
    let id = parse_tool_name(tool).ok_or_else(|| {
        CoreError::InvalidRequest(format!(
            "unknown integration `{tool}` (try: claude, codex, git, ssh)"
        ))
    })?;
    if let Some(name) = profile_name {
        let doc = ProfileStore::load(name)?;
        let home = ProfileStore::home_path(&doc.name);
        Ok(inspect_for_profile(
            id,
            &home,
            &doc.name,
            doc.integration_options(),
        ))
    } else {
        let opts = IntegrationBootstrapOptions::all_enabled();
        Ok(inspect_integration(
            id,
            None,
            None,
            opts.claude_code,
            opts.codex,
        ))
    }
}
