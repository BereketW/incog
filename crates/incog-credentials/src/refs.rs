use std::fs;
use std::path::{Path, PathBuf};

use incog_domain::credentials::CredentialReference;
use incog_domain::sandbox::MountSpec;
use incog_policy::expand_policy_path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("credential references must be explicit; refused auto-import pattern: {0}")]
    RefusedAutoImport(String),

    #[error("unsupported credential provider `{0}` (supported: file, command)")]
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
    if cred.name.trim().is_empty() {
        return Err(CredentialError::Invalid {
            name: cred.name.clone(),
            detail: "name must not be empty".into(),
        });
    }
    match cred.provider.as_str() {
        "file" => {}
        "command" => {
            let invalid = |detail: String| CredentialError::Invalid {
                name: cred.name.clone(),
                detail,
            };
            if cred.command.first().map_or(true, |p| p.trim().is_empty()) {
                return Err(invalid("command provider needs a command".into()));
            }
            let env = cred
                .env
                .as_deref()
                .ok_or_else(|| invalid("command provider needs --env VAR".into()))?;
            incog_domain::redact::validate_env_entry(env, "").map_err(invalid)?;
            return Ok(());
        }
        other => return Err(CredentialError::UnsupportedProvider(other.to_string())),
    }
    let path = expand_policy_path(&cred.path);
    if !cred.imported && !path.exists() {
        return Err(CredentialError::Invalid {
            name: cred.name.clone(),
            detail: format!("host path does not exist: {}", path.display()),
        });
    }
    if cred.target.trim().is_empty()
        || Path::new(&cred.target)
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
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
    let cred = CredentialReference {
        id: Some(incog_domain::ids::CredentialId::new_v4().to_string()),
        created_at: Some(incog_domain::ids::unix_now()),
        name: name.to_string(),
        provider: "file".into(),
        path: host_path.to_string(),
        target: target
            .map(str::to_string)
            .unwrap_or_else(|| format!(".credentials/{}", sanitize_name(name))),
        imported: false,
        command: Vec::new(),
        env: None,
    };
    push_reference(refs, cred)
}

/// FR-044: a secret held by an external manager (`pass`, `secret-tool`,
/// `op`, ...). Only the command is stored, never the secret.
pub fn add_command_reference(
    refs: &mut Vec<CredentialReference>,
    name: &str,
    command: Vec<String>,
    env: &str,
) -> Result<CredentialReference, CredentialError> {
    let cred = CredentialReference {
        id: Some(incog_domain::ids::CredentialId::new_v4().to_string()),
        created_at: Some(incog_domain::ids::unix_now()),
        name: name.to_string(),
        provider: "command".into(),
        path: String::new(),
        target: String::new(),
        imported: false,
        command,
        env: Some(env.to_string()),
    };
    push_reference(refs, cred)
}

fn push_reference(
    refs: &mut Vec<CredentialReference>,
    cred: CredentialReference,
) -> Result<CredentialReference, CredentialError> {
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
        if cred.imported || cred.provider != "file" {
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

/// Runs each `command` reference on the host and returns `(VAR, secret)`
/// pairs for the session environment. The secret is never written to disk,
/// so nothing is left behind when the session ends (FR-046). The terminal
/// stays attached so a manager can prompt (e.g. a GPG passphrase).
pub fn resolve_command_references(
    refs: &[CredentialReference],
) -> Result<Vec<(String, String)>, CredentialError> {
    use std::process::{Command, Stdio};
    let mut out = Vec::new();
    for cred in refs.iter().filter(|c| c.provider == "command") {
        validate_one(cred)?;
        let fail = |detail: String| CredentialError::Invalid {
            name: cred.name.clone(),
            detail,
        };
        let output = Command::new(&cred.command[0])
            .args(&cred.command[1..])
            .stdin(Stdio::inherit())
            .stderr(Stdio::inherit())
            .stdout(Stdio::piped())
            .output()
            .map_err(|e| fail(format!("cannot run `{}`: {e}", cred.command[0])))?;
        if !output.status.success() {
            return Err(fail(format!(
                "`{}` exited with {}; secret not available",
                cred.command[0], output.status
            )));
        }
        let mut secret = String::from_utf8(output.stdout)
            .map_err(|_| fail("secret is not valid UTF-8".into()))?;
        if secret.ends_with('\n') {
            secret.pop();
            if secret.ends_with('\r') {
                secret.pop();
            }
        }
        if secret.is_empty() || secret.contains('\0') {
            return Err(fail("the command printed no usable secret".into()));
        }
        out.push((cred.env.clone().unwrap_or_default(), secret));
    }
    Ok(out)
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
            id: None,
            created_at: None,
            name: "x".into(),
            provider: "vault".into(),
            path: "/tmp/x".into(),
            target: ".credentials/x".into(),
            imported: false,
            command: Vec::new(),
            env: None,
        };
        assert!(validate_one(&cred).is_err());
    }

    #[test]
    fn command_reference_puts_secret_only_in_env() {
        let mut refs = Vec::new();
        add_command_reference(
            &mut refs,
            "api",
            vec!["/bin/echo".into(), "tok".into()],
            "API_TOKEN",
        )
        .unwrap();
        assert!(add_command_reference(&mut refs, "x", vec![], "X_TOKEN").is_err());
        assert!(add_command_reference(&mut refs, "y", vec!["/bin/true".into()], "HOME").is_err());
        assert!(
            mounts_for_references(std::path::Path::new("/nonexistent"), &refs)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            resolve_command_references(&refs).unwrap(),
            vec![("API_TOKEN".to_string(), "tok".to_string())]
        );
        refs[0].command = vec!["/bin/false".into()];
        assert!(resolve_command_references(&refs).is_err());
    }
}
