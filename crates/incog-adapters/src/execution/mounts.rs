//! Read-only host binds so sandboxed sessions can execute detected CLIs (FR-086).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use incog_domain::sandbox::MountSpec;

use crate::{claude, codex};

/// Paths on the host that must be visible (read-only) to run integration binaries inside the sandbox.
pub fn tool_execution_mounts(claude_on: bool, codex_on: bool) -> Vec<MountSpec> {
    let mut hosts: HashSet<PathBuf> = HashSet::new();
    if claude_on {
        hosts.extend(claude_host_paths());
    }
    if codex_on {
        hosts.extend(codex_host_paths());
    }
    hosts
        .into_iter()
        .filter(|p| p.exists())
        .map(|path| MountSpec {
            host: path.display().to_string(),
            target: path.display().to_string(),
            read_only: true,
        })
        .collect()
}

fn claude_host_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Some(home) = host_home() else {
        return paths;
    };
    for rel in [".local/bin", ".local/share/claude"] {
        push_if_exists(&mut paths, home.join(rel));
    }
    if let Some(bin) = claude::detect_binary() {
        push_binary_ancestors(&mut paths, &bin);
    }
    paths
}

fn codex_host_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Some(home) = host_home() else {
        return paths;
    };
    push_if_exists(&mut paths, home.join(".codex"));
    push_if_exists(&mut paths, home.join(".local/bin"));
    if let Some(bin) = codex::detect_binary() {
        push_binary_ancestors(&mut paths, &bin);
    }
    paths
}

fn host_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn push_if_exists(out: &mut Vec<PathBuf>, path: PathBuf) {
    if path.exists() {
        out.push(path);
    }
}

fn push_binary_ancestors(out: &mut Vec<PathBuf>, bin: &Path) {
    if let Ok(real) = std::fs::canonicalize(bin) {
        if let Some(parent) = real.parent() {
            push_if_exists(out, parent.to_path_buf());
        }
        if let Some(parent) = real.parent().and_then(|p| p.parent()) {
            push_if_exists(out, parent.to_path_buf());
        }
    }
    if let Some(parent) = bin.parent() {
        push_if_exists(out, parent.to_path_buf());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_mounts_include_local_install_when_present() {
        let home = std::env::var("HOME").expect("HOME");
        let share = PathBuf::from(&home).join(".local/share/claude");
        if !share.exists() {
            return;
        }
        let mounts = tool_execution_mounts(true, false);
        assert!(
            mounts.iter().any(|m| m.host.contains(".local/share/claude")),
            "expected claude share mount, got {:?}",
            mounts
        );
    }
}