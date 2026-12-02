//! npm/pnpm and Docker CLI profile-scoped configuration (SRS 14.3).
//!
//! Registry tokens live in `~/.npmrc` and `~/.docker/config.json`. Pointing
//! both tools at the session home explicitly (not only through `HOME`,
//! SRS 12.4) keeps one profile's registry logins away from another's.
//! Neither adapter grants filesystem or network access (SRS 14.4): the
//! Docker daemon socket is never mounted by an adapter.

use std::path::{Path, PathBuf};

use crate::model::{IntegrationAvailability, IntegrationId, IntegrationProbe};
use crate::util::{detect_in_path, ensure_dir};

pub const NPM_USERCONFIG: &str = "npm_config_userconfig";
pub const NPM_CACHE: &str = "npm_config_cache";
pub const DOCKER_CONFIG: &str = "DOCKER_CONFIG";

pub fn npm_cache_dir(home: &Path) -> PathBuf {
    home.join(".cache/npm")
}

pub fn docker_config_dir(home: &Path) -> PathBuf {
    home.join(".docker")
}

pub fn bootstrap_profile(home: &Path) -> Result<(), String> {
    ensure_dir(&npm_cache_dir(home))?;
    let docker = docker_config_dir(home);
    ensure_dir(&docker)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn npm_runtime_env(home: &Path) -> Vec<(String, String)> {
    vec![
        (
            NPM_USERCONFIG.into(),
            home.join(".npmrc").display().to_string(),
        ),
        (NPM_CACHE.into(), npm_cache_dir(home).display().to_string()),
    ]
}

pub fn docker_runtime_env(home: &Path) -> Vec<(String, String)> {
    vec![(
        DOCKER_CONFIG.into(),
        docker_config_dir(home).display().to_string(),
    )]
}

pub fn detect_npm() -> Option<PathBuf> {
    detect_in_path(&["npm", "pnpm"])
}

pub fn detect_docker() -> Option<PathBuf> {
    detect_in_path(&["docker"])
}

pub fn probe_npm() -> IntegrationProbe {
    let binary = detect_npm();
    IntegrationProbe {
        id: IntegrationId::Npm,
        name: "npm / pnpm",
        availability: if binary.is_some() {
            IntegrationAvailability::Installed
        } else {
            IntegrationAvailability::NotFound
        },
        binary,
        isolation_summary:
            "npm_config_userconfig → $HOME/.npmrc, cache under $HOME/.cache; pnpm via XDG dirs",
    }
}

pub fn probe_docker() -> IntegrationProbe {
    let binary = detect_docker();
    IntegrationProbe {
        id: IntegrationId::Docker,
        name: "Docker CLI",
        availability: if binary.is_some() {
            IntegrationAvailability::Installed
        } else {
            IntegrationAvailability::NotFound
        },
        binary,
        isolation_summary: "DOCKER_CONFIG → $HOME/.docker per profile; daemon socket not mounted",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{adapter_spec, IntegrationId};

    #[test]
    fn npm_and_docker_config_live_in_the_session_home() {
        let dir = tempfile::TempDir::new().unwrap();
        bootstrap_profile(dir.path()).unwrap();
        let env = crate::runtime_env_for_profile(
            dir.path(),
            crate::IntegrationBootstrapOptions::default(),
        );
        let get = |k: &str| env.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
        assert_eq!(
            get(NPM_USERCONFIG),
            Some(dir.path().join(".npmrc").display().to_string())
        );
        assert_eq!(
            get(DOCKER_CONFIG),
            Some(dir.path().join(".docker").display().to_string())
        );
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join(".docker"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0);
        for id in IntegrationId::ALL {
            assert!(!adapter_spec(id).limitations.is_empty());
        }
    }
}
