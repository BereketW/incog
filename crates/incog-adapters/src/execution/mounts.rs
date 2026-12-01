//! Narrow execution mounts; never mount host configuration or shared binary directories.
use crate::{claude, codex};
use incog_domain::sandbox::MountSpec;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn tool_execution_mounts(claude_on: bool, codex_on: bool) -> Vec<MountSpec> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut paths = BTreeSet::new();
    for binary in [
        claude_on.then(claude::detect_binary).flatten(),
        codex_on.then(codex::detect_binary).flatten(),
    ]
    .into_iter()
    .flatten()
    {
        paths.extend(binary_mount_paths(&binary, home.as_deref()));
    }
    paths
        .into_iter()
        .map(|p| MountSpec {
            host: p.display().to_string(),
            target: p.display().to_string(),
            read_only: true,
        })
        .collect()
}

fn binary_mount_paths(binary: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let Ok(real) = std::fs::canonicalize(binary) else {
        return Vec::new();
    };
    let mut paths = vec![real.clone(), binary.to_path_buf()];
    let mut launchers = vec![real.clone()];
    // pnpm uses a small shell shim instead of a symlink. Read only bounded shim text
    // and resolve quoted $basedir paths into recognized package roots.
    use std::io::Read;
    if let Ok(file) = std::fs::File::open(&real) {
        let mut text = String::new();
        if file.take(16 * 1024).read_to_string(&mut text).is_ok() && text.starts_with("#!/bin/sh") {
            for token in text.split('"') {
                if let Some(relative) = token.strip_prefix("$basedir/") {
                    let candidate = real.parent().unwrap_or(Path::new("/")).join(relative);
                    if candidate.is_file() {
                        launchers.push(candidate);
                    }
                }
            }
        }
    }
    for launcher in launchers {
        // npm launchers need their own package, not all of node_modules or ~/.local.
        for ancestor in launcher.ancestors().skip(1) {
            if ancestor.ends_with("node_modules/@openai/codex")
                || ancestor.ends_with("node_modules/@anthropic-ai/claude-code")
            {
                paths.push(ancestor.to_path_buf());
                // Optional native Codex packages live alongside the JS launcher.
                if let Some(scope) = ancestor.parent() {
                    if let Ok(entries) = std::fs::read_dir(scope) {
                        for entry in entries.flatten() {
                            if entry.file_name().to_string_lossy().starts_with("codex-")
                                && entry.path().join("package.json").is_file()
                            {
                                paths.push(entry.path());
                            }
                        }
                    }
                }
                break;
            }
        }
    }
    paths
        .into_iter()
        .filter(|p| safe_execution_path(p, home))
        .collect()
}

fn safe_execution_path(path: &Path, home: Option<&Path>) -> bool {
    let Some(home) = home else { return true };
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if home.starts_with(&resolved)
        || resolved == home.join(".local")
        || resolved == home.join(".local/share")
        || resolved == home.join(".local/bin")
        || resolved == home.join("bin")
    {
        return false;
    }
    for sensitive in [".config", ".ssh", ".gnupg", ".aws", ".codex", ".claude"] {
        let denied = home.join(sensitive);
        if resolved.starts_with(&denied) || denied.starts_with(&resolved) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_binary_does_not_expose_ancestors() {
        let tmp = tempfile::TempDir::new().unwrap();
        let binary = tmp.path().join(".local/bin/codex");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        std::fs::write(&binary, "binary").unwrap();
        let mounts = binary_mount_paths(&binary, Some(tmp.path()));
        assert!(mounts.iter().all(|p| p == &binary));
        assert!(!safe_execution_path(
            &tmp.path().join(".codex/auth.json"),
            Some(tmp.path())
        ));
    }
    #[test]
    fn symlink_into_secrets_is_rejected() {
        let tmp = tempfile::TempDir::new().unwrap();
        let secret = tmp.path().join(".codex/auth.json");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        std::fs::write(&secret, "secret").unwrap();
        let binary = tmp.path().join("codex");
        std::os::unix::fs::symlink(&secret, &binary).unwrap();
        assert!(binary_mount_paths(&binary, Some(tmp.path())).is_empty());
    }
}
