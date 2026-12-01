//! Explicit Claude Code workspace copy between host and profiles (never automatic).

use std::fs;
use std::path::{Path, PathBuf};

/// Core conversation + project metadata.
const CORE_DIRS: &[&str] = &["sessions", "projects", "plans", "skills"];
const CORE_FILES: &[&str] = &["history.jsonl"];

/// Plugins, themes (in settings.json), agents, IDE hooks, etc.
const FULL_DIRS: &[&str] = &[
    "plugins",
    "agents",
    "file-history",
    "ide",
    "shell-snapshots",
    "session-env",
    "paste-cache",
    "feedback",
];
const FULL_FILES: &[&str] = &["settings.json", "CLAUDE.md", "stats-cache.json", "mcp-needs-auth-cache.json"];

#[derive(Debug, Clone, Copy)]
pub struct ClaudeImportOptions {
    pub with_auth: bool,
    pub with_settings: bool,
    /// Merge plugins, themes (`settings.json`), agents, and related tooling state.
    pub full: bool,
    pub dry_run: bool,
}

impl Default for ClaudeImportOptions {
    fn default() -> Self {
        Self {
            with_auth: false,
            with_settings: false,
            full: false,
            dry_run: false,
        }
    }
}

#[derive(Debug, Default)]
pub struct ClaudeImportReport {
    pub source: PathBuf,
    pub dest: PathBuf,
    pub files_copied: usize,
    pub bytes_copied: u64,
    pub skipped: Vec<String>,
}

/// Host Claude Code config root (`~/.claude` on most installs, or `CLAUDE_CONFIG_DIR`).
pub fn host_claude_config_dir() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("CLAUDE_CONFIG_DIR") {
        let p = PathBuf::from(custom);
        if p.is_dir() {
            return Some(p);
        }
    }
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let legacy = home.join(".claude");
    let xdg = home.join(".config").join("claude");
    if legacy.is_dir()
        && (legacy.join("sessions").is_dir() || legacy.join("projects").is_dir())
    {
        return Some(legacy);
    }
    if xdg.is_dir() {
        return Some(xdg);
    }
    if legacy.is_dir() {
        return Some(legacy);
    }
    None
}

/// Merge-copy selected trees from `source` into profile `dest` (`CLAUDE_CONFIG_DIR`).
pub fn import_claude_workspace(
    source: &Path,
    dest: &Path,
    opts: &ClaudeImportOptions,
) -> Result<ClaudeImportReport, String> {
    let canon_src = fs::canonicalize(source).map_err(|e| e.to_string())?;
    if dest.exists() {
        let canon_dest = fs::canonicalize(dest).map_err(|e| e.to_string())?;
        if canon_src == canon_dest {
            return Err("source and destination are the same directory".into());
        }
    }

    if !source.is_dir() {
        return Err(format!("source is not a directory: {}", source.display()));
    }

    let mut report = ClaudeImportReport {
        source: source.to_path_buf(),
        dest: dest.to_path_buf(),
        ..Default::default()
    };

    if !opts.dry_run {
        fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    }

    for dir in CORE_DIRS {
        copy_tree_if_present(source, dest, dir, opts.dry_run, &mut report)?;
    }
    for file in CORE_FILES {
        copy_entry_if_present(source, dest, file, opts.dry_run, &mut report)?;
    }

    if opts.full {
        for dir in FULL_DIRS {
            copy_tree_if_present(source, dest, dir, opts.dry_run, &mut report)?;
        }
        for file in FULL_FILES {
            copy_entry_if_present(source, dest, file, opts.dry_run, &mut report)?;
        }
    } else if opts.with_settings {
        copy_entry_if_present(source, dest, "settings.json", opts.dry_run, &mut report)?;
    }

    if opts.with_auth {
        for file in [".credentials.json", ".claude.json"] {
            copy_entry_if_present(source, dest, file, opts.dry_run, &mut report)?;
        }
    }

    Ok(report)
}

fn merge_copy_dir(
    src: &Path,
    dest: &Path,
    dry_run: bool,
    report: &mut ClaudeImportReport,
) -> Result<(), String> {
    if !dry_run {
        fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    }
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let from = entry.path();
        let to = dest.join(&name);
        if ft.is_dir() {
            merge_copy_dir(&from, &to, dry_run, report)?;
        } else if ft.is_file() {
            copy_one_file(&from, &to, dry_run, report)?;
        }
    }
    Ok(())
}

fn copy_tree_if_present(
    src_root: &Path,
    dest_root: &Path,
    name: &str,
    dry_run: bool,
    report: &mut ClaudeImportReport,
) -> Result<(), String> {
    let src_dir = src_root.join(name);
    if !src_dir.is_dir() {
        report.skipped.push(format!("{name}/ (not on source)"));
        return Ok(());
    }
    merge_copy_dir(&src_dir, &dest_root.join(name), dry_run, report)
}

fn copy_entry_if_present(
    src_root: &Path,
    dest_root: &Path,
    name: &str,
    dry_run: bool,
    report: &mut ClaudeImportReport,
) -> Result<(), String> {
    let from = src_root.join(name);
    if from.is_symlink() {
        let target = fs::read_link(&from).map_err(|e| e.to_string())?;
        let resolved = if target.is_absolute() {
            target
        } else {
            from.parent()
                .unwrap_or(src_root)
                .join(target)
        };
        if resolved.is_file() {
            return copy_one_file(&resolved, &dest_root.join(name), dry_run, report);
        }
        report.skipped.push(format!("{name} (symlink target missing)"));
        return Ok(());
    }
    if !from.is_file() {
        report.skipped.push(format!("{name} (not on source)"));
        return Ok(());
    }
    copy_one_file(&from, &dest_root.join(name), dry_run, report)
}

fn copy_one_file(
    from: &Path,
    to: &Path,
    dry_run: bool,
    report: &mut ClaudeImportReport,
) -> Result<(), String> {
    let len = fs::metadata(from).map_err(|e| e.to_string())?.len();
    if dry_run {
        report.files_copied += 1;
        report.bytes_copied += len;
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::copy(from, to).map_err(|e| e.to_string())?;
    report.files_copied += 1;
    report.bytes_copied += len;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn merge_imports_sessions_without_wiping_dest_extra() {
        let tmp = TempDir::new().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        fs::create_dir_all(src.join("sessions")).unwrap();
        fs::create_dir_all(dest.join("sessions")).unwrap();
        let mut f = fs::File::create(src.join("sessions/a.json")).unwrap();
        writeln!(f, "{{}}").unwrap();
        fs::write(dest.join("sessions/local-only.json"), "{}").unwrap();

        import_claude_workspace(&src, &dest, &ClaudeImportOptions::default()).unwrap();
        assert!(dest.join("sessions/a.json").is_file());
        assert!(dest.join("sessions/local-only.json").is_file());
    }

    #[test]
    fn rejects_same_source_and_dest() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("claude");
        fs::create_dir_all(&dir).unwrap();
        let err = import_claude_workspace(&dir, &dir, &ClaudeImportOptions::default()).unwrap_err();
        assert!(err.contains("same directory"));
    }
}