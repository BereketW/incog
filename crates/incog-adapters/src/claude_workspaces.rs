//! Read-only binds for host project trees referenced in Claude Code `projects/`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use incog_domain::sandbox::MountSpec;

use crate::claude::profile_config_dir;

/// Decode Claude project folder name (e.g. `-home-user-repo` → `/home/user/repo`).
pub fn decode_claude_project_slug(slug: &str) -> Option<PathBuf> {
    let slug = slug.strip_prefix('-')?;
    if slug.is_empty() {
        return None;
    }
    let with_slash = slug.replacen('-', "/", 1).replace('-', "/");
    let path = PathBuf::from(format!("/{with_slash}"));
    if path.components().count() < 2 {
        return None;
    }
    Some(path)
}

/// Collect host workspace directories from `projects/` slugs and optional `cwd` fields in jsonl.
pub fn discover_workspace_paths(claude_root: &Path) -> Vec<PathBuf> {
    let mut paths = HashSet::new();
    let projects = claude_root.join("projects");
    if let Ok(entries) = fs::read_dir(&projects) {
        for entry in entries.flatten() {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if let Some(decoded) = decode_claude_project_slug(&name) {
                paths.insert(decoded);
            }
        }
    }
    scrape_cwd_from_jsonl_tree(claude_root, &mut paths);
    let mut out: Vec<PathBuf> = paths
        .into_iter()
        .filter(|p| p.is_dir())
        .collect();
    out.sort();
    out
}

fn scrape_cwd_from_jsonl_tree(root: &Path, out: &mut HashSet<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ft = entry.file_type().ok();
        if ft.as_ref().map(|t| t.is_dir()).unwrap_or(false) {
            scrape_cwd_from_jsonl_tree(&path, out);
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Ok(data) = fs::read_to_string(&path) else {
            continue;
        };
        for line in data.lines() {
            if let Some(cwd) = extract_json_string_field(line, "cwd") {
                let p = PathBuf::from(cwd);
                if p.is_absolute() && p.is_dir() {
                    out.insert(p);
                }
            }
        }
    }
}

fn extract_json_string_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Bind each discovered workspace at the same absolute path (read-only) so Claude can open host trees.
pub fn workspace_mounts_for_profile(profile_home: &Path) -> Vec<MountSpec> {
    let claude_root = profile_config_dir(profile_home);
    workspace_mounts(&claude_root, profile_home)
}

pub fn workspace_mounts(claude_root: &Path, profile_home: &Path) -> Vec<MountSpec> {
    let host_home = std::env::var_os("HOME").map(PathBuf::from);
    discover_workspace_paths(claude_root)
        .into_iter()
        .filter(|path| workspace_mount_allowed(path, profile_home, host_home.as_deref()))
        .map(|path| MountSpec {
            host: path.display().to_string(),
            target: path.display().to_string(),
            read_only: true,
        })
        .collect()
}

/// Skip whole `$HOME` and any path that would wrap the managed profile home (breaks omz binds).
fn workspace_mount_allowed(
    path: &Path,
    profile_home: &Path,
    host_home: Option<&Path>,
) -> bool {
    if let Some(home) = host_home {
        if path == home {
            return false;
        }
    }
    if profile_home.starts_with(path) {
        return false;
    }
    if path.starts_with(profile_home) {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_project_slug() {
        assert_eq!(
            decode_claude_project_slug("-home-birat-personal-incog").as_deref(),
            Some(Path::new("/home/birat/personal/incog"))
        );
        assert_eq!(
            decode_claude_project_slug("-home-birat").as_deref(),
            Some(Path::new("/home/birat"))
        );
    }

    #[test]
    fn skips_mounts_that_cover_profile_home() {
        let profile = PathBuf::from("/home/birat/.local/share/incog/profiles/personal");
        assert!(!workspace_mount_allowed(
            Path::new("/home/birat"),
            &profile,
            Some(Path::new("/home/birat"))
        ));
        assert!(workspace_mount_allowed(
            Path::new("/home/birat/personal/incog"),
            &profile,
            Some(Path::new("/home/birat"))
        ));
    }
}