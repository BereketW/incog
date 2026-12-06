//! Explicit Claude Code workspace copy between host and profiles (never automatic).

use std::fs;
use std::path::{Path, PathBuf};

/// Conversations (`projects`), plans and skills.
///
/// Never copied: `sessions` (markers and keys of Claude processes running on
/// the source), `shell-snapshots` (a dump of the source's shell functions,
/// aliases and PATH, which Incog keeps out of sessions) and `session-env`
/// (per-session hook scripts). Claude Code recreates all three as needed.
const CORE_DIRS: &[&str] = &["projects", "plans", "skills"];
const CORE_FILES: &[&str] = &["history.jsonl"];

/// Plugins, themes (in settings.json), agents, IDE hooks, etc.
const FULL_DIRS: &[&str] = &[
    "plugins",
    "agents",
    "file-history",
    "ide",
    "paste-cache",
    "feedback",
];
const FULL_FILES: &[&str] = &[
    "settings.json",
    "CLAUDE.md",
    "stats-cache.json",
    "mcp-needs-auth-cache.json",
];

#[derive(Debug, Clone, Default)]
pub struct ClaudeImportOptions {
    pub with_auth: bool,
    pub with_settings: bool,
    /// Merge plugins, themes (`settings.json`), agents, and related tooling state.
    pub full: bool,
    pub dry_run: bool,
    /// Only the conversations of these project directories (absolute paths):
    /// their `projects/<encoded path>` folders and their `history.jsonl` lines.
    pub projects: Vec<PathBuf>,
}

/// What one top-level entry of the Claude config contributed to an import.
#[derive(Debug, Clone, Default)]
pub struct ImportItem {
    /// `projects`, `history.jsonl`, ...
    pub name: String,
    /// Files copied (or that would be, in a dry run).
    pub files: usize,
    pub bytes: u64,
    /// Files already in the destination with the same size and not older.
    pub unchanged: usize,
}

/// Claude Code's folder name for a project directory under `projects/`:
/// every character other than an ASCII letter or digit becomes `-`.
pub fn claude_project_dir_name(path: &Path) -> String {
    path.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// What an entry holds, for people reading an import summary.
pub fn describe_import_item(name: &str) -> &'static str {
    match name {
        "projects" => "conversations, per project",
        "history.jsonl" => "prompt history (up-arrow)",
        "plans" => "saved plans",
        "skills" => "your skills",
        "plugins" => "installed plugins",
        "agents" => "custom subagents",
        "file-history" => "file edit checkpoints",
        "ide" => "IDE connection state",
        "paste-cache" => "pasted text",
        "feedback" => "feedback drafts",
        "settings.json" => "settings and theme",
        "CLAUDE.md" => "your global instructions",
        "stats-cache.json" => "usage stats",
        "mcp-needs-auth-cache.json" => "MCP sign-in state",
        ".credentials.json" => "sign-in token",
        ".claude.json" => "account and app state",
        _ => "",
    }
}

#[derive(Debug, Default)]
pub struct ClaudeImportReport {
    pub source: PathBuf,
    pub dest: PathBuf,
    pub files_copied: usize,
    pub bytes_copied: u64,
    pub skipped: Vec<String>,
    /// Per top-level entry, in import order.
    pub items: Vec<ImportItem>,
    /// Files left alone because the destination already had them.
    pub unchanged: usize,
    /// `--project` paths with no conversations in the source.
    pub projects_not_found: Vec<PathBuf>,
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
    if legacy.is_dir() && (legacy.join("sessions").is_dir() || legacy.join("projects").is_dir()) {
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
        if *dir == "projects" && !opts.projects.is_empty() {
            for project in &opts.projects {
                let name = claude_project_dir_name(project);
                let rel = format!("projects/{name}");
                if source.join(&rel).is_dir() {
                    begin(&mut report, "projects");
                    merge_copy_dir(
                        &source.join(&rel),
                        &dest.join(&rel),
                        opts.dry_run,
                        &mut report,
                    )?;
                } else {
                    report.projects_not_found.push(project.clone());
                }
            }
            continue;
        }
        copy_tree_if_present(source, dest, dir, opts.dry_run, &mut report)?;
    }
    for file in CORE_FILES {
        if *file == "history.jsonl" && !opts.projects.is_empty() {
            merge_history_for_projects(source, dest, &opts.projects, opts.dry_run, &mut report)?;
            continue;
        }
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

/// Starts (or continues) the summary row for a top-level entry.
fn begin(report: &mut ClaudeImportReport, name: &str) {
    if report.items.last().map_or(true, |i| i.name != name) {
        report.items.push(ImportItem {
            name: name.to_string(),
            ..ImportItem::default()
        });
    }
}

/// Adds the source's `history.jsonl` lines for `projects` that the
/// destination does not have yet. Other projects' prompts stay out.
fn merge_history_for_projects(
    source: &Path,
    dest: &Path,
    projects: &[PathBuf],
    dry_run: bool,
    report: &mut ClaudeImportReport,
) -> Result<(), String> {
    let from = source.join("history.jsonl");
    let Ok(text) = fs::read_to_string(&from) else {
        report.skipped.push("history.jsonl (not on source)".into());
        return Ok(());
    };
    let wanted: Vec<String> = projects
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let to = dest.join("history.jsonl");
    let existing = fs::read_to_string(&to).unwrap_or_default();
    let have: std::collections::HashSet<&str> = existing.lines().collect();
    let mut add = String::new();
    let mut lines = 0;
    for line in text.lines() {
        let project = serde_json::from_str::<serde_json::Value>(line)
            .ok()
            .and_then(|v| {
                v.get("project")
                    .and_then(|p| p.as_str())
                    .map(str::to_string)
            });
        if project.is_some_and(|p| wanted.contains(&p)) && !have.contains(line) {
            add.push_str(line);
            add.push('\n');
            lines += 1;
        }
    }
    begin(report, "history.jsonl");
    if lines == 0 {
        return Ok(());
    }
    if !dry_run {
        use std::io::Write;
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&to)
            .map_err(|e| e.to_string())?;
        if !existing.is_empty() && !existing.ends_with('\n') {
            f.write_all(b"\n").map_err(|e| e.to_string())?;
        }
        f.write_all(add.as_bytes()).map_err(|e| e.to_string())?;
    }
    let item = report.items.last_mut().expect("begun above");
    item.files += 1;
    item.bytes += add.len() as u64;
    report.files_copied += 1;
    report.bytes_copied += add.len() as u64;
    Ok(())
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
    begin(report, name);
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
    if from.is_file() {
        begin(report, name);
    }
    if from.is_symlink() {
        let target = fs::read_link(&from).map_err(|e| e.to_string())?;
        let resolved = if target.is_absolute() {
            target
        } else {
            from.parent().unwrap_or(src_root).join(target)
        };
        if resolved.is_file() {
            return copy_one_file(&resolved, &dest_root.join(name), dry_run, report);
        }
        report
            .skipped
            .push(format!("{name} (symlink target missing)"));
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
    let meta = fs::metadata(from).map_err(|e| e.to_string())?;
    let len = meta.len();
    // Unchanged since the last import: same size, and the copy is not older.
    if let Ok(existing) = fs::metadata(to) {
        let fresh = match (meta.modified(), existing.modified()) {
            (Ok(src), Ok(dst)) => dst >= src,
            _ => false,
        };
        if existing.len() == len && fresh {
            report.unchanged += 1;
            if let Some(item) = report.items.last_mut() {
                item.unchanged += 1;
            }
            return Ok(());
        }
    }
    if !dry_run {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(from, to).map_err(|e| e.to_string())?;
    }
    report.files_copied += 1;
    report.bytes_copied += len;
    if let Some(item) = report.items.last_mut() {
        item.files += 1;
        item.bytes += len;
    }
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
        fs::create_dir_all(src.join("projects/-p")).unwrap();
        fs::create_dir_all(dest.join("projects/-p")).unwrap();
        let mut f = fs::File::create(src.join("projects/-p/a.jsonl")).unwrap();
        writeln!(f, "{{}}").unwrap();
        fs::write(dest.join("projects/-p/local-only.jsonl"), "{}").unwrap();
        for host_only in ["sessions", "shell-snapshots", "session-env"] {
            fs::create_dir_all(src.join(host_only)).unwrap();
            fs::write(src.join(host_only).join("x"), "host").unwrap();
        }

        let full = ClaudeImportOptions {
            full: true,
            ..ClaudeImportOptions::default()
        };
        import_claude_workspace(&src, &dest, &full).unwrap();
        assert!(dest.join("projects/-p/a.jsonl").is_file());
        assert!(dest.join("projects/-p/local-only.jsonl").is_file());
        for host_only in ["sessions", "shell-snapshots", "session-env"] {
            assert!(
                !dest.join(host_only).exists(),
                "{host_only} must not be imported"
            );
        }
    }

    #[test]
    fn second_import_skips_unchanged_files_and_reports_per_item() {
        let tmp = TempDir::new().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        fs::create_dir_all(src.join("projects/-p")).unwrap();
        fs::write(src.join("projects/-p/a.jsonl"), "{}\n").unwrap();
        fs::write(src.join("history.jsonl"), "{}\n").unwrap();
        let first = import_claude_workspace(&src, &dest, &ClaudeImportOptions::default()).unwrap();
        assert_eq!(first.files_copied, 2);
        let projects = first.items.iter().find(|i| i.name == "projects").unwrap();
        assert_eq!((projects.files, projects.bytes), (1, 3));
        let again = import_claude_workspace(&src, &dest, &ClaudeImportOptions::default()).unwrap();
        assert_eq!((again.files_copied, again.unchanged), (0, 2));
    }

    #[test]
    fn project_filter_copies_only_that_projects_conversations_and_history() {
        let tmp = TempDir::new().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        let want = Path::new("/home/u/code/app");
        let wanted = claude_project_dir_name(want);
        assert_eq!(wanted, "-home-u-code-app");
        fs::create_dir_all(src.join("projects").join(&wanted)).unwrap();
        fs::create_dir_all(src.join("projects/-home-u-secret")).unwrap();
        fs::write(src.join("projects").join(&wanted).join("s.jsonl"), "x").unwrap();
        fs::write(src.join("projects/-home-u-secret/s.jsonl"), "x").unwrap();
        fs::write(
            src.join("history.jsonl"),
            "{\"display\":\"a\",\"project\":\"/home/u/code/app\"}\n{\"display\":\"b\",\"project\":\"/home/u/secret\"}\n",
        )
        .unwrap();
        let opts = ClaudeImportOptions {
            projects: vec![want.to_path_buf(), PathBuf::from("/nowhere")],
            ..ClaudeImportOptions::default()
        };
        let report = import_claude_workspace(&src, &dest, &opts).unwrap();
        assert!(dest
            .join("projects")
            .join(&wanted)
            .join("s.jsonl")
            .is_file());
        assert!(!dest.join("projects/-home-u-secret").exists());
        let history = fs::read_to_string(dest.join("history.jsonl")).unwrap();
        assert!(history.contains("\"a\"") && !history.contains("secret"));
        assert_eq!(report.projects_not_found, vec![PathBuf::from("/nowhere")]);
        // Running it again adds no duplicate history lines.
        import_claude_workspace(&src, &dest, &opts).unwrap();
        assert_eq!(
            fs::read_to_string(dest.join("history.jsonl"))
                .unwrap()
                .lines()
                .count(),
            1
        );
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
