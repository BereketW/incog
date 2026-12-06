use std::path::{Path, PathBuf};

use incog_domain::policy::SecurityPolicy;

use crate::toml_policy::{policy_from_toml, PolicyFile};

pub fn policy_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(config_home) = std::env::var("XDG_CONFIG_HOME") {
        dirs.push(PathBuf::from(config_home).join("incog/policies"));
    } else if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".config/incog/policies"));
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin) = exe.parent() {
            let share = bin.join("../share/incog/policies");
            if share.is_dir() {
                dirs.push(share);
            }
        }
    }
    dirs.push(PathBuf::from("/usr/share/incog/policies"));
    dirs
}

/// The bundled presets, compiled in. Policy files on disk (your own in
/// `~/.config/incog/policies`, or the packaged copies) take precedence; these
/// make a lone binary (`cargo install`, a copied executable) work too.
pub const BUILTIN_POLICIES: &[(&str, &str)] = &[
    ("private", include_str!("../../../policies/private.toml")),
    (
        "ephemeral",
        include_str!("../../../policies/ephemeral.toml"),
    ),
    ("project", include_str!("../../../policies/project.toml")),
    (
        "restricted",
        include_str!("../../../policies/restricted.toml"),
    ),
    ("agent", include_str!("../../../policies/agent.toml")),
    (
        "agent-strict",
        include_str!("../../../policies/agent-strict.toml"),
    ),
    ("standard", include_str!("../../../policies/standard.toml")),
];

fn builtin_policy(name: &str) -> Option<&'static str> {
    BUILTIN_POLICIES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, text)| *text)
}

/// The TOML text of a policy: the first file found, else the built-in preset.
pub fn policy_text(name: &str) -> Option<String> {
    match resolve_policy_path(name) {
        Some(path) => std::fs::read_to_string(path).ok(),
        None => builtin_policy(name).map(str::to_string),
    }
}

pub fn list_policy_names() -> Vec<String> {
    let mut names = Vec::new();
    for dir in policy_search_dirs() {
        if !dir.is_dir() {
            continue;
        }
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "toml") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if !names.contains(&stem.to_string()) {
                        names.push(stem.to_string());
                    }
                }
            }
        }
    }
    for (name, _) in BUILTIN_POLICIES {
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names.sort();
    names
}

pub fn resolve_policy_path(name: &str) -> Option<PathBuf> {
    for dir in policy_search_dirs() {
        let path = dir.join(format!("{name}.toml"));
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

pub fn load_policy_by_name(name: &str) -> Result<SecurityPolicy, String> {
    if let Some(path) = resolve_policy_path(name) {
        return load_policy_file(&path);
    }
    let text = builtin_policy(name).ok_or_else(|| format!("policy not found: {name}"))?;
    load_policy_text(text)
}

pub fn load_policy_file(path: &Path) -> Result<SecurityPolicy, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    load_policy_text(&text)
}

pub fn load_policy_text(text: &str) -> Result<SecurityPolicy, String> {
    let document: PolicyFile = toml::from_str(text).map_err(|e| e.to_string())?;
    incog_domain::format::check_format_version(
        &format!("policy {}", document.name),
        document.version,
    )?;
    let restricted = matches!(
        document.network.mode,
        crate::toml_policy::NetworkModeToml::Restricted
    );
    if !document.network.allow_tcp_ports.is_empty() && !restricted {
        return Err(format!(
            "policy {}: allow_tcp_ports needs [network] mode = \"restricted\"",
            document.name
        ));
    }
    if !document.network.allow_domains.is_empty() && !restricted {
        return Err(format!(
            "policy {}: allow_domains needs [network] mode = \"restricted\"",
            document.name
        ));
    }
    for entry in &document.network.allow_domains {
        incog_domain::netrule::normalize_domain_pattern(entry)
            .map_err(|e| format!("policy {}: {e}", document.name))?;
    }
    if document.network.allow_tcp_ports.contains(&0) {
        return Err(format!(
            "policy {}: allow_tcp_ports cannot contain 0",
            document.name
        ));
    }
    let limits = &document.limits;
    if limits.max_processes == Some(0)
        || limits.max_memory_mb == Some(0)
        || limits.max_cpu_percent == Some(0)
        || limits.max_open_files.is_some_and(|n| n < 16)
    {
        return Err(format!(
            "policy {}: [limits] values must be positive (max_open_files at least 16)",
            document.name
        ));
    }
    Ok(policy_from_toml(&document))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(body: &str) -> Result<SecurityPolicy, String> {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("p.toml");
        std::fs::write(&path, format!("name = \"p\"\n{body}")).unwrap();
        load_policy_file(&path)
    }

    #[test]
    fn allow_domains_are_checked_and_need_restricted_mode() {
        let err =
            load("[network]\nmode = \"restricted\"\nallow_domains = [\"https://github.com\"]\n")
                .unwrap_err();
        assert!(err.contains("without scheme"), "{err}");
        let err = load("[network]\nallow_domains = [\"github.com\"]\n").unwrap_err();
        assert!(err.contains("needs [network] mode"), "{err}");
        let err = load("[network]\nmode = \"restricted\"\nallow_tcp_ports = [0]\n").unwrap_err();
        assert!(err.contains("cannot contain 0"), "{err}");
        let ok = load(
            "[network]\nmode = \"restricted\"\nallow_domains = [\"GitHub.com\", \"*.npmjs.org\"]\n",
        )
        .unwrap();
        assert_eq!(
            ok.allowed_domains,
            Some(vec!["github.com".to_string(), "*.npmjs.org".to_string()])
        );
    }
}

#[cfg(test)]
mod builtin_tests {
    use super::*;

    #[test]
    fn every_bundled_preset_is_built_in_and_loads() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../policies");
        let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                (p.extension()? == "toml").then(|| p.file_stem()?.to_str().map(str::to_string))?
            })
            .collect();
        on_disk.sort();
        let mut built_in: Vec<String> = BUILTIN_POLICIES
            .iter()
            .map(|(n, _)| n.to_string())
            .collect();
        built_in.sort();
        assert_eq!(on_disk, built_in, "policies/ and BUILTIN_POLICIES differ");
        for (name, text) in BUILTIN_POLICIES {
            let policy = load_policy_text(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(policy.name, *name);
            crate::compile_policy(&policy).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
