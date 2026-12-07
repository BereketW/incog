//! Profile-local shell startup (templates + optional host rc import).

use std::path::{Path, PathBuf};

use incog_environment::detect_user_shell;

use crate::document::{ProfileDocument, ShellBootstrapMode};

const TEMPLATE_ZSH: &str = include_str!("../../../integrations/zsh/incog-profile.zsh");
/// The starter `.zshrc` profiles got from 0.1.0 to 0.1.11, which loaded no theme.
const TEMPLATE_ZSH_V1: &str = include_str!("zshrc_starter_v1.zsh");
const TEMPLATE_BASH: &str = include_str!("../../../integrations/bash/incog-profile.bash");
const TEMPLATE_FISH: &str = include_str!("../../../integrations/fish/incog-profile.fish");
const TEMPLATE_NU: &str = include_str!("../../../integrations/nu/incog-profile.nu");

const INCOG_SHELL_MARKER: &str = "# incog profile shell";

pub fn apply_shell_bootstrap(home: &Path, doc: &ProfileDocument) -> Result<(), String> {
    if doc.shell_bootstrap.mode == ShellBootstrapMode::CopyHost {
        import_host_shell_config(home, doc)?;
    } else {
        install_minimal_templates(home)?;
    }
    Ok(())
}

/// Re-import host rc into an existing profile home (explicit user action).
pub fn import_host_shell_config(home: &Path, doc: &ProfileDocument) -> Result<(), String> {
    let host = host_home();
    let shell = resolve_profile_shell(doc);
    match shell_kind(&shell) {
        ShellKind::Zsh => copy_wrapped_rc(home, &host, ".zshrc", "zsh"),
        ShellKind::Bash => {
            copy_wrapped_rc(home, &host, ".bashrc", "bash")?;
            if host.join(".bash_profile").is_file() {
                copy_wrapped_rc(home, &host, ".bash_profile", "bash")?;
            } else {
                ensure_bash_login_chain(home)?;
            }
            Ok(())
        }
        ShellKind::Fish => copy_wrapped_fish(home, &host),
        ShellKind::Other => install_minimal_templates(home),
    }
}

/// The untouched file zsh's first-run setup writes on Debian and Ubuntu
/// (`/etc/zsh/newuser.zshrc.recommended`). Profiles made before Incog shipped
/// a starter got it on their first zsh start; nobody wrote it by hand.
const DISTRO_STOCK_ZSHRC: &[&str] = &["/etc/zsh/newuser.zshrc.recommended"];

fn is_distro_stock_zshrc(current: &str) -> bool {
    DISTRO_STOCK_ZSHRC
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .any(|stock| !stock.is_empty() && stock == current)
}

/// Replaces a profile's `.zshrc` that is still exactly an older Incog starter,
/// or the distribution's stock new-user file, with the current starter (which
/// loads the host theme). Edited files are left alone. Returns whether it replaced the file.
pub fn upgrade_starter_zshrc(home: &Path) -> bool {
    let path = home.join(".zshrc");
    let Ok(current) = std::fs::read_to_string(&path) else {
        return false;
    };
    let old = format!("{INCOG_SHELL_MARKER}\n{TEMPLATE_ZSH_V1}");
    if current != old && !is_distro_stock_zshrc(&current) {
        return false;
    }
    std::fs::write(&path, format!("{INCOG_SHELL_MARKER}\n{TEMPLATE_ZSH}")).is_ok()
}

fn install_minimal_templates(home: &Path) -> Result<(), String> {
    write_if_absent_or_incog_only(home.join(".zshrc"), TEMPLATE_ZSH)?;
    write_if_absent_or_incog_only(home.join(".bashrc"), TEMPLATE_BASH)?;
    let fish_dir = home.join(".config/fish");
    std::fs::create_dir_all(&fish_dir).map_err(|e| e.to_string())?;
    write_if_absent_or_incog_only(fish_dir.join("config.fish"), TEMPLATE_FISH)?;
    let nu_dir = home.join(".config/nushell");
    std::fs::create_dir_all(&nu_dir).map_err(|e| e.to_string())?;
    write_if_absent_or_incog_only(nu_dir.join("config.nu"), TEMPLATE_NU)?;
    write_if_absent_or_incog_only(nu_dir.join("env.nu"), "")?;
    ensure_bash_login_chain(home)?;
    Ok(())
}

fn write_if_absent_or_incog_only(path: PathBuf, content: &str) -> Result<(), String> {
    if path.exists() {
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        if !existing.contains(INCOG_SHELL_MARKER) && !existing.contains(".profile.incog") {
            return Ok(());
        }
    }
    let body = format!("{INCOG_SHELL_MARKER}\n{content}");
    std::fs::write(&path, body).map_err(|e| e.to_string())
}

fn ensure_bash_login_chain(home: &Path) -> Result<(), String> {
    let bash_profile = home.join(".bash_profile");
    let login_snippet = concat!(
        "# Login shells: load interactive config\n",
        "[ -f \"$HOME/.bashrc\" ] && . \"$HOME/.bashrc\"\n"
    );
    if !bash_profile.exists() {
        std::fs::write(
            &bash_profile,
            format!("{INCOG_SHELL_MARKER}\n{login_snippet}"),
        )
        .map_err(|e| e.to_string())?;
    } else {
        let existing = std::fs::read_to_string(&bash_profile).map_err(|e| e.to_string())?;
        if !existing.contains(".bashrc") {
            std::fs::write(
                &bash_profile,
                format!("{existing}\n{INCOG_SHELL_MARKER}\n{login_snippet}"),
            )
            .map_err(|e| e.to_string())?;
        }
    }

    let bashrc = home.join(".bashrc");
    let incog_snippet =
        "\n# incog profile\n[ -f \"$HOME/.profile.incog\" ] && . \"$HOME/.profile.incog\"\n";
    let mut content = if bashrc.exists() {
        std::fs::read_to_string(&bashrc).map_err(|e| e.to_string())?
    } else {
        TEMPLATE_BASH.to_string()
    };
    if !content.contains(".profile.incog") {
        content.push_str(incog_snippet);
        std::fs::write(&bashrc, content).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn copy_wrapped_rc(
    profile_home: &Path,
    host_home: &Path,
    file: &str,
    label: &str,
) -> Result<(), String> {
    let src = host_home.join(file);
    let dest = profile_home.join(file);
    if !src.is_file() {
        return install_minimal_templates(profile_home);
    }
    let host_body = std::fs::read_to_string(&src).map_err(|e| e.to_string())?;
    let footer = if file == ".zshrc" {
        "[[ -f \"$HOME/.profile.incog\" ]] && source \"$HOME/.profile.incog\""
    } else {
        "[ -f \"$HOME/.profile.incog\" ] && . \"$HOME/.profile.incog\""
    };
    let wrapped = format!(
        "{INCOG_SHELL_MARKER}\n\
         # Copied from host {label} rc ({src}). Host-only paths (e.g. omz on host HOME) may need reinstall under $HOME.\n\
         {host_body}\n\n\
         # Incog identity (kept last so profile prompt wins)\n\
         {footer}\n",
        src = src.display()
    );
    std::fs::write(&dest, wrapped).map_err(|e| e.to_string())?;
    Ok(())
}

fn copy_wrapped_fish(profile_home: &Path, host_home: &Path) -> Result<(), String> {
    let src = host_home.join(".config/fish/config.fish");
    let dest = profile_home.join(".config/fish/config.fish");
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    if !src.is_file() {
        return install_minimal_templates(profile_home);
    }
    let host_body = std::fs::read_to_string(&src).map_err(|e| e.to_string())?;
    let wrapped = format!(
        "{INCOG_SHELL_MARKER}\n\
         # Copied from host fish config\n\
         {host_body}\n\n\
         if test -f \"$HOME/.profile.incog\"\n    source \"$HOME/.profile.incog\"\nend\n"
    );
    std::fs::write(&dest, wrapped).map_err(|e| e.to_string())?;
    Ok(())
}

fn host_home() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/"))
}

fn resolve_profile_shell(doc: &ProfileDocument) -> PathBuf {
    if let Some(ref s) = doc.shell {
        return PathBuf::from(s);
    }
    detect_user_shell().unwrap_or_else(|_| PathBuf::from("/bin/bash"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellKind {
    Zsh,
    Bash,
    Fish,
    Other,
}

fn shell_kind(shell: &Path) -> ShellKind {
    let base = shell
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    match base.as_str() {
        "zsh" => ShellKind::Zsh,
        "bash" | "sh" => ShellKind::Bash,
        "fish" => ShellKind::Fish,
        _ => ShellKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::document::ProfileDocument;

    #[test]
    fn minimal_templates_install_zsh_and_fish() {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path();
        let doc = ProfileDocument::new("t", None).unwrap();
        apply_shell_bootstrap(home, &doc).unwrap();
        let zsh = std::fs::read_to_string(home.join(".zshrc")).unwrap();
        assert!(zsh.contains(".profile.incog"));
        assert!(std::path::Path::new(&home.join(".config/fish/config.fish")).is_file());
        let bpp = std::fs::read_to_string(home.join(".bash_profile")).unwrap();
        assert!(bpp.contains(".bashrc"));
    }

    #[test]
    fn only_an_unedited_starter_zshrc_is_upgraded() {
        let dir = tempfile::tempdir().unwrap();
        let rc = dir.path().join(".zshrc");
        std::fs::write(&rc, format!("{INCOG_SHELL_MARKER}\n{TEMPLATE_ZSH_V1}")).unwrap();
        assert!(upgrade_starter_zshrc(dir.path()));
        assert!(std::fs::read_to_string(&rc)
            .unwrap()
            .contains(".incog/host-theme.zsh"));
        assert!(!upgrade_starter_zshrc(dir.path()), "already current");
        // The distribution's stock file counts as unedited too.
        if let Ok(stock) = std::fs::read_to_string(DISTRO_STOCK_ZSHRC[0]) {
            std::fs::write(&rc, &stock).unwrap();
            assert!(upgrade_starter_zshrc(dir.path()));
            std::fs::write(&rc, format!("{stock}export MINE=1\n")).unwrap();
            assert!(!upgrade_starter_zshrc(dir.path()));
        }
        let edited = format!("{INCOG_SHELL_MARKER}\n{TEMPLATE_ZSH_V1}alias ll='ls -l'\n");
        std::fs::write(&rc, &edited).unwrap();
        assert!(!upgrade_starter_zshrc(dir.path()));
        assert_eq!(std::fs::read_to_string(&rc).unwrap(), edited);
    }
}
