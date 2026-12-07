//! Converts user-defined security policies into validated `SandboxPlan` values.

mod config;
mod loader;
mod paths;
mod toml_policy;

pub use config::{config_path, load_config, DefaultNetwork, IncogConfig};

use std::collections::HashMap;
use std::path::PathBuf;

use incog_domain::error::DomainError;
use incog_domain::policy::{FilesystemAccess, FilesystemDefault, SecurityPolicy};
use incog_domain::sandbox::{MountSpec, SandboxPlan};

pub use loader::{
    list_policy_names, load_policy_by_name, load_policy_file, load_policy_text, policy_search_dirs,
    policy_text, resolve_policy_path, BUILTIN_POLICIES,
};
pub use paths::{canonicalize_for_policy, expand_policy_path};

pub fn compile_policy(policy: &SecurityPolicy) -> Result<SandboxPlan, DomainError> {
    if policy.filesystem_rules.iter().any(|r| r.path.is_empty()) {
        return Err(DomainError::PolicyValidation(
            "filesystem rule path must not be empty".into(),
        ));
    }

    let expanded = expand_rules(policy)?;
    validate_no_conflicts(&expanded)?;

    let filesystem_default_deny = policy.filesystem_default == FilesystemDefault::Deny;
    let masked_paths = masked_paths(&expanded);
    let mut mounts = build_mounts(&expanded, filesystem_default_deny)?;
    append_working_directory_mount(&mut mounts)?;
    validate_mounts_exist(&mounts, filesystem_default_deny)?;

    Ok(SandboxPlan {
        effective_policy: policy.clone(),
        ephemeral: false,
        isolated_home: None,
        allowed_env_keys: vec!["PATH".into(), "HOME".into(), "TERM".into()],
        filesystem_default_deny,
        mounts,
        network_disabled: policy.network_disabled,
        session_marker_id: None,
        extra_env: HashMap::new(),
        profile_name: None,
        launch_cwd: None,
        ephemeral_shell_theme: false,
        masked_paths,
        keep_ephemeral_home: false,
        max_age_secs: None,
        idle_timeout_secs: None,
    })
}

/// Deny rules become masks. Symlinks are resolved so the real target is hidden;
/// paths that do not exist yet are kept as written (nothing to hide).
fn masked_paths(rules: &[(PathBuf, FilesystemAccess)]) -> Vec<String> {
    let mut out: Vec<String> = rules
        .iter()
        .filter(|(_, access)| *access == FilesystemAccess::Deny)
        .map(|(path, _)| {
            std::fs::canonicalize(path)
                .unwrap_or_else(|_| path.clone())
                .display()
                .to_string()
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn expand_rules(policy: &SecurityPolicy) -> Result<Vec<(PathBuf, FilesystemAccess)>, DomainError> {
    let mut out = Vec::new();
    for rule in &policy.filesystem_rules {
        let expanded = expand_policy_path(&rule.path);
        let canonical = if rule.access != FilesystemAccess::Deny {
            if is_well_known_system_root(&expanded) && expanded.exists() {
                expanded.clone()
            } else if (is_well_known_system_root(&expanded) || optional_system_path(&expanded))
                && !expanded.exists()
            {
                // Not every system has every standard directory (NixOS has no
                // /lib; a build sandbox may lack /usr). Skipping one grants less.
                continue;
            } else {
                match canonicalize_for_policy(&expanded) {
                    Ok(path) => path,
                    Err(_) if optional_system_path(&expanded) => continue,
                    Err(err) => return Err(DomainError::PolicyValidation(err)),
                }
            }
        } else {
            expanded
        };
        out.push((canonical, rule.access));
    }
    Ok(out)
}

fn validate_no_conflicts(
    rules: &[(std::path::PathBuf, FilesystemAccess)],
) -> Result<(), DomainError> {
    let mut seen: HashMap<&std::path::Path, FilesystemAccess> = HashMap::new();
    for (path, access) in rules {
        if let Some(prev) = seen.insert(path.as_path(), *access) {
            if prev != *access {
                return Err(DomainError::AmbiguousPolicy(format!(
                    "conflicting access for {}: {:?} vs {:?}",
                    path.display(),
                    prev,
                    access
                )));
            }
        }
    }
    Ok(())
}

fn is_well_known_system_root(path: &std::path::Path) -> bool {
    matches!(
        path.to_str(),
        Some("/bin")
            | Some("/usr")
            | Some("/lib")
            | Some("/lib64")
            | Some("/etc")
            | Some("/sbin")
            | Some("/etc/passwd")
            | Some("/etc/group")
            | Some("/etc/nsswitch.conf")
            | Some("/etc/ld.so.cache")
            | Some("/etc/localtime")
            | Some("/etc/ssl")
            // NixOS: programs live in the store; these links must keep their path.
            | Some("/nix/store")
            | Some("/nix/var/nix/profiles")
            | Some("/run/current-system")
            | Some("/etc/profiles")
    )
}

fn optional_system_path(path: &std::path::Path) -> bool {
    matches!(
        path.to_str(),
        Some("/lib64")
            | Some("/sbin")
            | Some("/usr/sbin")
            | Some("/etc/ld.so.cache")
            | Some("/etc/localtime")
            | Some("/etc/ssl")
            | Some("/etc/nsswitch.conf")
            | Some("/nix/store")
            | Some("/nix/var/nix/profiles")
            | Some("/run/current-system")
            | Some("/etc/profiles")
    )
}

fn build_mounts(
    rules: &[(std::path::PathBuf, FilesystemAccess)],
    default_deny: bool,
) -> Result<Vec<MountSpec>, DomainError> {
    let mut mounts = Vec::new();
    for (path, access) in rules {
        match access {
            FilesystemAccess::Deny => {}
            FilesystemAccess::Read => {
                mounts.push(MountSpec {
                    host: path.display().to_string(),
                    target: path.display().to_string(),
                    read_only: true,
                });
            }
            FilesystemAccess::ReadWrite => {
                mounts.push(MountSpec {
                    host: path.display().to_string(),
                    target: path.display().to_string(),
                    read_only: false,
                });
            }
        }
    }

    if !default_deny && mounts.is_empty() {
        // Private/open policy: system paths added at launch when no explicit rules.
        return Ok(mounts);
    }

    if default_deny && mounts.is_empty() {
        return Err(DomainError::PolicyValidation(
            "restrictive policy must grant at least one readable path (e.g. /usr)".into(),
        ));
    }

    Ok(mounts)
}

fn append_working_directory_mount(mounts: &mut Vec<MountSpec>) -> Result<(), DomainError> {
    // Your home (or a directory holding it, or an identity directory) is never
    // shared as the working directory; the session starts in its own home.
    let Some(cwd) = incog_domain::sandbox::shareable_launch_dir() else {
        return Ok(());
    };
    let canonical = canonicalize_for_policy(&cwd).map_err(DomainError::PolicyValidation)?;
    let cwd_display = canonical.display().to_string();
    if mounts.iter().any(|m| m.host == cwd_display) {
        return Ok(());
    }
    mounts.push(MountSpec {
        host: cwd_display.clone(),
        target: cwd_display,
        read_only: false,
    });
    Ok(())
}

fn validate_mounts_exist(mounts: &[MountSpec], strict: bool) -> Result<(), DomainError> {
    for mount in mounts {
        let path = PathBuf::from(&mount.host);
        if !path.exists() {
            return Err(DomainError::PolicyValidation(format!(
                "mandatory mount path missing: {}",
                path.display()
            )));
        }
    }
    if strict && mounts.is_empty() {
        return Err(DomainError::PolicyValidation(
            "restrictive policy produced no mounts".into(),
        ));
    }
    Ok(())
}

/// A deny rule may sit inside an allowed mount (it is masked at launch), but an
/// explicit mount inside a denied path is ambiguous, so fail closed.
pub fn validate_deny_vs_mounts(
    policy: &SecurityPolicy,
    plan: &SandboxPlan,
) -> Result<(), DomainError> {
    for rule in &policy.filesystem_rules {
        if rule.access != FilesystemAccess::Deny {
            continue;
        }
        let written = expand_policy_path(&rule.path);
        let resolved = std::fs::canonicalize(&written).unwrap_or_else(|_| written.clone());
        for mount in &plan.mounts {
            let mount_path = PathBuf::from(&mount.host);
            if mount_path.starts_with(&written) || mount_path.starts_with(&resolved) {
                return Err(DomainError::AmbiguousPolicy(format!(
                    "{} is denied but {} inside it is mounted (from an allow rule or the working directory)",
                    written.display(),
                    mount.host
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use incog_domain::ids::PolicyId;
    use incog_domain::policy::FilesystemRule;

    #[test]
    fn rejects_conflicting_rules() {
        let policy = SecurityPolicy {
            id: PolicyId::new_v4(),
            name: "test".into(),
            filesystem_default: FilesystemDefault::Deny,
            filesystem_rules: vec![
                FilesystemRule {
                    path: "/usr".into(),
                    access: FilesystemAccess::Read,
                },
                FilesystemRule {
                    path: "/usr".into(),
                    access: FilesystemAccess::ReadWrite,
                },
            ],
            network_disabled: false,
            no_new_privileges: true,
            allow_ssh_agent: false,
            allow_gpg_agent: false,
            sanitize_host_env: true,
            enforce_landlock: incog_domain::policy::HardeningMode::Off,
            enforce_seccomp: incog_domain::policy::HardeningMode::Off,
            allowed_tcp_ports: None,
            allowed_domains: None,
            limits: Default::default(),
        };
        assert!(compile_policy(&policy).is_err());
    }
}
