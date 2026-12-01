//! Read-only binds for host project trees referenced in Claude Code `projects/`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use incog_domain::sandbox::MountSpec;

use crate::claude::profile_config_dir;

/// Recover a slug only when each guessed component exists. Prefer JSON cwd metadata.
pub fn decode_claude_project_slug(slug: &str) -> Option<PathBuf> {
    let raw = slug.strip_prefix('-')?;
    fn resolve(base: &Path, raw: &str, budget: &mut usize) -> Option<PathBuf> {
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let whole = base.join(raw);
        if whole.is_dir() {
            return Some(whole);
        }
        // Longest existing component first preserves names such as my-repo.
        for (i, _) in raw.match_indices('-').rev() {
            if i == 0 {
                continue;
            }
            let next = base.join(&raw[..i]);
            if next.is_dir() {
                if let Some(found) = resolve(&next, &raw[i + 1..], budget) {
                    return Some(found);
                }
            }
        }
        None
    }
    if raw.is_empty() {
        return None;
    }
    resolve(Path::new("/"), raw, &mut 128)
}

pub fn discover_workspace_paths(claude_root: &Path) -> Vec<PathBuf> {
    let mut paths = HashSet::new();
    if let Ok(entries) = fs::read_dir(claude_root.join("projects")) {
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let mut project_paths = HashSet::new();
            scrape_cwd_from_jsonl_tree(&entry.path(), &mut project_paths, 0);
            if project_paths.is_empty() {
                if let Some(decoded) =
                    decode_claude_project_slug(&entry.file_name().to_string_lossy())
                {
                    project_paths.insert(decoded);
                }
            }
            paths.extend(project_paths);
        }
    }
    scrape_cwd_from_jsonl_tree(&claude_root.join("sessions"), &mut paths, 0);
    let mut out: Vec<_> = paths
        .into_iter()
        .filter(|p| p.is_absolute() && p.is_dir())
        .collect();
    out.sort();
    out
}

fn scrape_cwd_from_jsonl_tree(root: &Path, out: &mut HashSet<PathBuf>, depth: usize) {
    use std::io::{BufRead, BufReader, Read};
    if depth > 6 {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if ft.is_dir() {
            scrape_cwd_from_jsonl_tree(&path, out, depth + 1);
        } else if ft.is_file() && path.extension().is_some_and(|e| e == "jsonl") {
            let Ok(file) = fs::File::open(&path) else {
                continue;
            };
            // Limit work per session and use a JSON parser for whitespace and escaping.
            for line in BufReader::new(file.take(64 * 1024))
                .lines()
                .take(32)
                .map_while(Result::ok)
            {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) {
                    if let Some(cwd) = value.get("cwd").and_then(|v| v.as_str()) {
                        let p = PathBuf::from(cwd);
                        if p.is_absolute() && p.is_dir() {
                            out.insert(p);
                            break;
                        }
                    }
                }
            }
        }
    }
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
fn workspace_mount_allowed(path: &Path, profile_home: &Path, host_home: Option<&Path>) -> bool {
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
    fn metadata_and_slug_preserve_dashes_and_json_escaping() {
        let tmp = tempfile::TempDir::new().unwrap();
        let repo = tmp.path().join("my-repo");
        fs::create_dir_all(&repo).unwrap();
        let slug = repo.to_string_lossy().replace('/', "-");
        assert_eq!(decode_claude_project_slug(&slug), Some(repo.clone()));
        let claude = tmp.path().join("claude");
        let project = claude.join("projects").join(slug);
        fs::create_dir_all(&project).unwrap();
        let quoted = tmp.path().join("repo-with-\"quote");
        fs::create_dir_all(&quoted).unwrap();
        fs::write(
            project.join("session.jsonl"),
            serde_json::to_string_pretty(&serde_json::json!({"cwd": quoted}))
                .unwrap()
                .replace("\n", " "),
        )
        .unwrap();
        assert_eq!(discover_workspace_paths(&claude), vec![quoted]);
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
