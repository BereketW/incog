use std::fs;
use std::path::{Path, PathBuf};

use incog_domain::credentials::CredentialReference;
use incog_domain::sandbox::MountSpec;
use incog_policy::expand_policy_path;
use thiserror::Error;

const BLOCKED_AUTO_PREFIXES: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".config",
    ".local/share",
];

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("credential references must be explicit; refused auto-import pattern: {0}")]
    RefusedAutoImport(String),

    #[error("unsupported credential provider `{0}` (supported: file)")]
    UnsupportedProvider(String),

    #[error("credential `{name}`: {detail}")]
    Invalid { name: String, detail: String },

    #[error("{0}")]
    Io(String),
}

pub fn validate_references(refs: &[CredentialReference]) -> Result<(), CredentialError> {
    for cred in refs {
        validate_one(cred)?;
    }
    Ok(())
}

fn validate_one(cred: &CredentialReference) -> Result<(), CredentialError> {
    if cred.provider != "file" {
        return Err(CredentialError::UnsupportedProvider(cred.provider.clone()));
    }
    if cred.name.trim().is_empty() {
        return Err(CredentialError::Invalid {
            name: cred.name.clone(),
            detail: "name must not be empty".into(),
        });
    }
    let path = expand_policy_path(&cred.path);
    if !cred.imported && !path.exists() {
        return Err(CredentialError::Invalid {
            name: cred.name.clone(),
            detail: format!("host path does not exist: {}", path.display()),
        });
    }
    if cred.target.trim().is_empty() || cred.target.starts_with('/') {
        return Err(CredentialError::Invalid {
            name: cred.name.clone(),
            detail: "target must be a relative path inside profile HOME".into(),
        });
    }
    Ok(())
}

/// Explains why bulk host credential import is not offered (documentation / CLI messaging).
pub fn list_import_block_reason() -> &'static str {
    "Incog never auto-imports host credential stores; use `incog profile credential add --file <path> [--import]`."
}

pub fn add_reference(
    refs: &mut Vec<CredentialReference>,
    name: &str,
    host_path: &str,
    target: Option<&str>,
) -> Result<CredentialReference, CredentialError> {
    let expanded = expand_policy_path(host_path);
    if is_blocked_sensitive_default(expanded.display().to_string().as_str())
        && !expanded.exists()
    {
        return Err(CredentialError::RefusedAutoImport(
            expanded.display().to_string(),
        ));
    }
    let cred = CredentialReference {
        name: name.to_string(),
        provider: "file".into(),
        path: host_path.to_string(),
        target: target
            .map(str::to_string)
            .unwrap_or_else(|| format!(".credentials/{}", sanitize_name(name))),
        imported: false,
    };
    validate_one(&cred)?;
    if refs.iter().any(|r| r.name == cred.name) {
        return Err(CredentialError::Invalid {
            name: cred.name.clone(),
            detail: "credential name already exists on profile".into(),
        });
    }
    refs.push(cred.clone());
    Ok(cred)
}

/// Copies file into profile home (FR-045 explicit import only).
pub fn import_file_to_profile(
    home: &Path,
    cred: &CredentialReference,
) -> Result<PathBuf, CredentialError> {
    validate_one(cred)?;
    let host = expand_policy_path(&cred.path);
    if !host.is_file() {
        return Err(CredentialError::Invalid {
            name: cred.name.clone(),
            detail: "import source must be a file".into(),
        });
    }
    let dest = home.join(&cred.target);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| CredentialError::Io(e.to_string()))?;
    }
    fs::copy(&host, &dest).map_err(|e| CredentialError::Io(e.to_string()))?;
    Ok(dest)
}

pub fn mounts_for_references(
    home: &Path,
    refs: &[CredentialReference],
) -> Result<Vec<MountSpec>, CredentialError> {
    let mut mounts = Vec::new();
    for cred in refs {
        if cred.imported {
            continue;
        }
        validate_one(cred)?;
        let host = expand_policy_path(&cred.path);
        let target = home.join(&cred.target);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| CredentialError::Io(e.to_string()))?;
        }
        mounts.push(MountSpec {
            host: host.display().to_string(),
            target: target.display().to_string(),
            read_only: true,
        });
    }
    Ok(mounts)
}

fn is_blocked_sensitive_default(expanded: &str) -> bool {
    let lower = expanded.to_lowercase();
    BLOCKED_AUTO_PREFIXES
        .iter()
        .any(|p| lower.contains(p))
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_provider() {
        let cred = CredentialReference {
            name: "x".into(),
            provider: "vault".into(),
            path: "/tmp/x".into(),
            target: ".credentials/x".into(),
            imported: false,
        };
        assert!(validate_one(&cred).is_err());
    }
}