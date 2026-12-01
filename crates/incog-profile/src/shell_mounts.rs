//! Read-only host binds so copied zsh/bash rc can load omz, p10k, and custom plugins.

use std::fs;
use std::path::{Path, PathBuf};

use incog_domain::sandbox::MountSpec;

/// Paths under host `HOME` that a copied shell rc often references but does not vendor.
const HOST_HOME_BINDS: &[&str] = &[".oh-my-zsh", "powerlevel10k", ".zsh", ".zshrc.d"];

/// Single files a copied rc sources from host `HOME` (theme configuration).
/// Without `.p10k.zsh`, Powerlevel10k starts its configuration wizard.
const HOST_HOME_FILE_BINDS: &[&str] = &[".p10k.zsh"];

/// Additional binds for zsh when the profile rc mentions autosuggestions / highlighting.
const ZSH_PLUGIN_DIR_NAMES: &[&str] = &[
    "zsh-autosuggestions",
    "zsh-syntax-highlighting",
    "fast-syntax-highlighting",
];

pub fn shell_runtime_mounts(profile_home: &Path, host_home: &Path) -> Vec<MountSpec> {
    let mut mounts = Vec::new();
    let zshrc = read_profile_zshrc(profile_home);
    let bashrc = read_file(profile_home.join(".bashrc"));

    for rel in HOST_HOME_BINDS {
        if !shell_rc_references(rel, &zshrc, &bashrc) {
            continue;
        }
        push_host_home_bind(&mut mounts, host_home, profile_home, rel);
    }

    for rel in HOST_HOME_FILE_BINDS {
        let host = host_home.join(rel);
        let target = profile_home.join(rel);
        if shell_rc_references(rel, &zshrc, &bashrc) && host.is_file() && file_target_free(&target)
        {
            mounts.push(mount_ro(&host, &target));
        }
    }

    if zshrc.contains("oh-my-zsh") || zshrc.contains("$ZSH") {
        for name in ZSH_PLUGIN_DIR_NAMES {
            let host_custom = host_home
                .join(".oh-my-zsh")
                .join("custom")
                .join("plugins")
                .join(name);
            let target = profile_home
                .join(".oh-my-zsh")
                .join("custom")
                .join("plugins")
                .join(name);
            if host_custom.is_dir() && mount_target_free(&target) {
                mounts.push(mount_ro(&host_custom, &target));
            }
        }
    }

    for abs in absolute_paths_in_rc(&zshrc) {
        if abs.starts_with(host_home) {
            let rel = abs.strip_prefix(host_home).ok();
            if let Some(rel) = rel {
                if rel.components().count() == 1 {
                    continue;
                }
                let target = profile_home.join(rel);
                if abs.is_dir() && mount_target_free(&target) {
                    mounts.push(mount_ro(&abs, &target));
                }
            }
        }
    }

    mounts
}

fn read_profile_zshrc(profile_home: &Path) -> String {
    read_file(profile_home.join(".zshrc"))
}

fn read_file(path: PathBuf) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn shell_rc_references(needle: &str, zshrc: &str, bashrc: &str) -> bool {
    zshrc.contains(needle) || bashrc.contains(needle)
}

fn push_host_home_bind(
    mounts: &mut Vec<MountSpec>,
    host_home: &Path,
    profile_home: &Path,
    rel: &str,
) {
    let host = host_home.join(rel);
    let target = profile_home.join(rel);
    if host.is_dir() && mount_target_free(&target) {
        mounts.push(mount_ro(&host, &target));
    }
}

/// bwrap leaves an empty directory behind for every bind target in a persistent
/// profile home. Only a non-empty directory (or a file) means the profile has its
/// own copy; an empty one is a leftover mount point and must be bound again.
fn mount_target_free(target: &Path) -> bool {
    if !target.exists() {
        return true;
    }
    only_empty_dirs(target, 6)
}

/// A file bind leaves an empty file behind; anything with content is the profile's own.
fn file_target_free(target: &Path) -> bool {
    match fs::symlink_metadata(target) {
        Ok(meta) => meta.is_file() && meta.len() == 0,
        Err(_) => true,
    }
}

/// True when `dir` holds nothing but (nested) empty directories: the mount
/// points bwrap created for this bind and for binds nested inside it.
fn only_empty_dirs(dir: &Path, depth: u8) -> bool {
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return false;
    };
    if !meta.is_dir() || depth == 0 {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries
        .flatten()
        .all(|e| only_empty_dirs(&e.path(), depth - 1))
}

fn mount_ro(host: &Path, target: &Path) -> MountSpec {
    MountSpec {
        host: host.display().to_string(),
        target: target.display().to_string(),
        read_only: true,
    }
}

fn absolute_paths_in_rc(rc: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in rc.lines() {
        for token in line.split_whitespace() {
            let token = token.trim_matches('"').trim_matches('\'');
            if token.starts_with('/') && !token.starts_with("//") {
                paths.push(PathBuf::from(token));
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn empty_leftover_mount_point_is_bound_again() {
        let host = TempDir::new().unwrap();
        let prof = TempDir::new().unwrap();
        fs::create_dir_all(host.path().join(".oh-my-zsh")).unwrap();
        fs::write(host.path().join(".oh-my-zsh/oh-my-zsh.sh"), "").unwrap();
        fs::write(
            prof.path().join(".zshrc"),
            "export ZSH=\"$HOME/.oh-my-zsh\"\nsource $ZSH/oh-my-zsh.sh",
        )
        .unwrap();
        // What bwrap leaves after the first session, including nested plugin binds.
        fs::create_dir_all(
            prof.path()
                .join(".oh-my-zsh/custom/plugins/zsh-autosuggestions"),
        )
        .unwrap();
        let mounts = shell_runtime_mounts(prof.path(), host.path());
        assert!(mounts.iter().any(|m| m.target.ends_with(".oh-my-zsh")));
        // A real per-profile install is respected.
        fs::write(prof.path().join(".oh-my-zsh/oh-my-zsh.sh"), "").unwrap();
        let mounts = shell_runtime_mounts(prof.path(), host.path());
        assert!(!mounts.iter().any(|m| m.target.ends_with(".oh-my-zsh")));
    }

    #[test]
    fn p10k_config_file_is_shared_unless_profile_has_its_own() {
        let host = TempDir::new().unwrap();
        let prof = TempDir::new().unwrap();
        fs::write(host.path().join(".p10k.zsh"), "# host config").unwrap();
        fs::write(
            prof.path().join(".zshrc"),
            "[[ ! -f ~/.p10k.zsh ]] || source ~/.p10k.zsh",
        )
        .unwrap();
        let has = |m: &[MountSpec]| m.iter().any(|m| m.target.ends_with(".p10k.zsh"));
        assert!(has(&shell_runtime_mounts(prof.path(), host.path())));
        fs::write(prof.path().join(".p10k.zsh"), "").unwrap(); // leftover mount point
        assert!(has(&shell_runtime_mounts(prof.path(), host.path())));
        fs::write(prof.path().join(".p10k.zsh"), "# profile's own").unwrap();
        assert!(!has(&shell_runtime_mounts(prof.path(), host.path())));
    }

    #[test]
    fn omz_mount_when_zshrc_references_it() {
        let host = TempDir::new().unwrap();
        let prof = TempDir::new().unwrap();
        fs::create_dir_all(host.path().join(".oh-my-zsh")).unwrap();
        fs::write(
            prof.path().join(".zshrc"),
            "export ZSH=\"$HOME/.oh-my-zsh\"\nsource $ZSH/oh-my-zsh.sh",
        )
        .unwrap();
        let mounts = shell_runtime_mounts(prof.path(), host.path());
        assert_eq!(mounts.len(), 1);
        assert!(mounts[0].host.contains(".oh-my-zsh"));
    }
}
