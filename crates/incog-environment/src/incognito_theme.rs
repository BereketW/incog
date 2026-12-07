//! On by default (`[shell] incognito_theme = false` turns it off): give
//! incognito zsh sessions the user's Oh My Zsh theme and plugins without their
//! `.zshrc`.
//!
//! Only the theme name and plugin list are read from the host `.zshrc`, and only
//! values made of `[A-Za-z0-9_./-]` are used. Exports, aliases, tokens and anything
//! else in the host rc stay out of the session. [`incognito_theme_mounts`] binds
//! Oh My Zsh, its custom plugins and themes, and `~/.p10k.zsh` read-only, but not
//! the `custom/*.zsh` files Oh My Zsh would source, where people keep exports and
//! tokens: an empty directory covers `custom`, and `ZSH_CUSTOM` points at a
//! session directory holding only `plugins` and `themes`.

use std::path::Path;

use incog_domain::sandbox::MountSpec;

/// Session-side `ZSH_CUSTOM`, relative to the session home.
const SESSION_ZSH_CUSTOM: &str = ".incog/omz-custom";
const EMPTY_DIR: &str = ".incog/empty";

fn safe(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'))
}

fn unquote(v: &str) -> &str {
    v.trim().trim_matches('"').trim_matches('\'')
}

/// `ZSH_THEME` and `plugins=(...)` (possibly multi-line) from a zshrc.
pub fn parse_omz_settings(zshrc: &str) -> (Option<String>, Vec<String>) {
    let mut theme = None;
    let mut plugins = Vec::new();
    let mut in_plugins = false;
    for raw in zshrc.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if in_plugins {
            let (body, done) = match line.split_once(')') {
                Some((b, _)) => (b, true),
                None => (line, false),
            };
            plugins.extend(
                body.split_whitespace()
                    .filter(|w| safe(w))
                    .map(String::from),
            );
            in_plugins = !done;
            continue;
        }
        if let Some(v) = line.strip_prefix("ZSH_THEME=") {
            let v = unquote(v);
            theme = safe(v).then(|| v.to_string());
        } else if let Some(rest) = line.strip_prefix("plugins=(") {
            plugins.clear();
            let (body, done) = match rest.split_once(')') {
                Some((b, _)) => (b, true),
                None => (rest, false),
            };
            plugins.extend(
                body.split_whitespace()
                    .filter(|w| safe(w))
                    .map(String::from),
            );
            in_plugins = !done;
        }
    }
    (theme, plugins)
}

/// Where the generated rc goes: an incognito session's `.zshrc`, or a file a
/// profile's `.zshrc` sources (`~/.incog/host-theme.zsh`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeTarget {
    Incognito,
    Profile,
}

/// A profile sources this file from its `.zshrc`; Incog rewrites it each session.
pub const PROFILE_HOST_THEME: &str = ".incog/host-theme.zsh";

pub fn render_zshrc(theme: Option<&str>, plugins: &[String], standalone_p10k: bool) -> String {
    render(theme, plugins, standalone_p10k, ThemeTarget::Incognito)
}

fn render(
    theme: Option<&str>,
    plugins: &[String],
    standalone_p10k: bool,
    target: ThemeTarget,
) -> String {
    let head = match target {
        ThemeTarget::Incognito => "# Incog incognito shell: your Oh My Zsh theme and plugins, without your .zshrc.\n",
        ThemeTarget::Profile => "# Written by Incog at each session start: your host's Oh My Zsh theme and plugins,\n\
                                 # read-only, without your host .zshrc. Sourced by this profile's .zshrc.\n",
    };
    let mut rc = String::from(head);
    rc.push_str(
        "# Turn off with [shell] host_theme = false in ~/.config/incog/config.toml.\n\
         export ZSH=\"$HOME/.oh-my-zsh\"\n\
         ZSH_CUSTOM=\"$HOME/.incog/omz-custom\"\n\
         ZSH_DISABLE_COMPFIX=true\n\
         DISABLE_AUTO_UPDATE=true\n\
         zstyle ':omz:update' mode disabled\n\
         ZSH_CACHE_DIR=\"$HOME/.cache/oh-my-zsh\"\n\
         mkdir -p \"$ZSH_CACHE_DIR/completions\"\n",
    );
    rc.push_str(&format!("ZSH_THEME=\"{}\"\n", theme.unwrap_or("")));
    rc.push_str(&format!("plugins=({})\n", plugins.join(" ")));
    rc.push_str("source \"$ZSH/oh-my-zsh.sh\"\n");
    if target == ThemeTarget::Incognito {
        // Oh My Zsh enables shared history, which tries to lock HISTFILE (/dev/null
        // in incognito). Incognito keeps history in memory only.
        rc.push_str("unsetopt share_history inc_append_history 2>/dev/null\nSAVEHIST=0\n");
    }
    if standalone_p10k {
        rc.push_str(
            "[[ -f \"$HOME/powerlevel10k/powerlevel10k.zsh-theme\" ]] && source \"$HOME/powerlevel10k/powerlevel10k.zsh-theme\"\n",
        );
    }
    rc.push_str("[[ -f \"$HOME/.p10k.zsh\" ]] && source \"$HOME/.p10k.zsh\"\n");
    if target == ThemeTarget::Incognito {
        rc.push_str("[[ -f \"$HOME/.profile.incog\" ]] && source \"$HOME/.profile.incog\"\n");
    }
    rc
}

/// Theme, plugins and whether Powerlevel10k is a standalone checkout, from the
/// host. `None` when the host has no Oh My Zsh.
fn host_settings(host_home: &Path) -> Option<(Option<String>, Vec<String>, bool)> {
    if !host_home.join(".oh-my-zsh/oh-my-zsh.sh").is_file() {
        return None;
    }
    let host_rc = std::fs::read_to_string(host_home.join(".zshrc")).unwrap_or_default();
    let (theme, plugins) = parse_omz_settings(&host_rc);
    let theme_is_p10k = theme
        .as_deref()
        .is_some_and(|t| t.contains("powerlevel10k"));
    let standalone_p10k = !theme_is_p10k
        && host_rc.contains("powerlevel10k/powerlevel10k.zsh-theme")
        && host_home.join("powerlevel10k").is_dir();
    Some((theme, plugins, standalone_p10k))
}

/// Whether a profile has its own Oh My Zsh install (it then manages its shell
/// itself and the host's is not mounted over it).
pub fn profile_has_own_omz(home: &Path) -> bool {
    home.join(".oh-my-zsh/oh-my-zsh.sh").is_file()
}

/// Writes `home/.incog/host-theme.zsh` for a profile session, or removes it
/// when the host has no Oh My Zsh or the profile has its own. Returns whether
/// it was written.
pub fn write_profile_host_theme(home: &Path, host_home: &Path) -> std::io::Result<bool> {
    let path = home.join(PROFILE_HOST_THEME);
    let settings = (!profile_has_own_omz(home))
        .then(|| host_settings(host_home))
        .flatten();
    let Some((theme, plugins, standalone_p10k)) = settings else {
        let _ = std::fs::remove_file(&path);
        return Ok(false);
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(
        &path,
        render(
            theme.as_deref(),
            &plugins,
            standalone_p10k,
            ThemeTarget::Profile,
        ),
    )?;
    Ok(true)
}

/// Removes a stale `~/.incog/host-theme.zsh` (the setting was turned off).
pub fn remove_profile_host_theme(home: &Path) {
    let _ = std::fs::remove_file(home.join(PROFILE_HOST_THEME));
}

/// Writes `home/.zshrc` when the host has Oh My Zsh. Returns whether it did.
pub fn write_incognito_theme_rc(home: &Path, host_home: &Path) -> std::io::Result<bool> {
    let Some((theme, plugins, standalone_p10k)) = host_settings(host_home) else {
        return Ok(false);
    };
    std::fs::write(
        home.join(".zshrc"),
        render_zshrc(theme.as_deref(), &plugins, standalone_p10k),
    )?;
    Ok(true)
}

fn ro(host: &Path, target: &Path) -> MountSpec {
    MountSpec {
        host: host.display().to_string(),
        target: target.display().to_string(),
        read_only: true,
    }
}

/// Read-only binds for the rc written by [`write_incognito_theme_rc`], in the
/// order they must be applied. Creates the session-side mount points.
pub fn incognito_theme_mounts(home: &Path, host_home: &Path) -> std::io::Result<Vec<MountSpec>> {
    let mut mounts = Vec::new();
    let omz = host_home.join(".oh-my-zsh");
    if !omz.join("oh-my-zsh.sh").is_file() {
        return Ok(mounts);
    }
    mounts.push(ro(&omz, &home.join(".oh-my-zsh")));
    let custom = omz.join("custom");
    if custom.is_dir() {
        let empty = home.join(EMPTY_DIR);
        std::fs::create_dir_all(&empty)?;
        mounts.push(ro(&empty, &home.join(".oh-my-zsh/custom")));
    }
    for sub in ["plugins", "themes"] {
        let target = home.join(SESSION_ZSH_CUSTOM).join(sub);
        std::fs::create_dir_all(&target)?;
        if custom.join(sub).is_dir() {
            mounts.push(ro(&custom.join(sub), &target));
        }
    }
    // Powerlevel10k's git helper: without the host's copy, every new session
    // home downloads it again before the first prompt (and hangs offline).
    let gitstatus = host_home.join(".cache/gitstatus");
    let has_helper = std::fs::read_dir(&gitstatus).is_ok_and(|d| {
        d.flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("gitstatusd"))
    });
    if has_helper {
        let target = home.join(".cache/gitstatus");
        let own = std::fs::read_dir(&target).is_ok_and(|mut d| d.next().is_some());
        if !own {
            std::fs::create_dir_all(&target)?;
            mounts.push(ro(&gitstatus, &target));
        }
    }
    // A profile's own (non-empty) Powerlevel10k config or checkout wins.
    let own_file = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0);
    let own_dir = |p: &Path| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some());
    if host_home.join(".p10k.zsh").is_file() && !own_file(&home.join(".p10k.zsh")) {
        mounts.push(ro(&host_home.join(".p10k.zsh"), &home.join(".p10k.zsh")));
    }
    if host_home.join("powerlevel10k").is_dir() && !own_dir(&home.join("powerlevel10k")) {
        let target = home.join("powerlevel10k");
        std::fs::create_dir_all(&target)?;
        mounts.push(ro(&host_home.join("powerlevel10k"), &target));
    }
    Ok(mounts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_theme_and_multiline_plugins_and_drops_unsafe_values() {
        let rc = "export API_TOKEN=secret\nZSH_THEME=\"powerlevel10k/powerlevel10k\"\n\
                  plugins=(\n  git # vcs\n  zsh-autosuggestions\n  $(evil)\n)\n";
        let (theme, plugins) = parse_omz_settings(rc);
        assert_eq!(theme.as_deref(), Some("powerlevel10k/powerlevel10k"));
        assert_eq!(plugins, ["git", "zsh-autosuggestions"]);
        let (theme, _) = parse_omz_settings("ZSH_THEME=\"$(rm -rf ~)\"\n");
        assert_eq!(theme, None);
    }

    #[test]
    fn generated_rc_never_contains_host_rc_content() {
        let dir = tempfile::tempdir().unwrap();
        let host = dir.path().join("host");
        let home = dir.path().join("home");
        std::fs::create_dir_all(host.join(".oh-my-zsh")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(host.join(".oh-my-zsh/oh-my-zsh.sh"), "").unwrap();
        std::fs::write(
            host.join(".zshrc"),
            "export API_TOKEN=secret\nZSH_THEME=\"robbyrussell\"\nplugins=(git)\nalias x=y\n",
        )
        .unwrap();
        assert!(write_incognito_theme_rc(&home, &host).unwrap());
        let rc = std::fs::read_to_string(home.join(".zshrc")).unwrap();
        assert!(rc.contains("ZSH_THEME=\"robbyrussell\"") && rc.contains("plugins=(git)"));
        assert!(!rc.contains("secret") && !rc.contains("alias"));
    }

    #[test]
    fn custom_zsh_files_are_covered_and_only_plugins_and_themes_bound() {
        let dir = tempfile::tempdir().unwrap();
        let host = dir.path().join("host");
        let home = dir.path().join("home");
        for d in [
            ".oh-my-zsh/custom/plugins/zsh-autosuggestions",
            ".oh-my-zsh/custom/themes",
        ] {
            std::fs::create_dir_all(host.join(d)).unwrap();
        }
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(host.join(".oh-my-zsh/oh-my-zsh.sh"), "").unwrap();
        std::fs::write(host.join(".oh-my-zsh/custom/secrets.zsh"), "export TOKEN=x").unwrap();
        let mounts = incognito_theme_mounts(&home, &host).unwrap();
        let targets: Vec<_> = mounts.iter().map(|m| m.target.clone()).collect();
        let at = |rel: &str| home.join(rel).display().to_string();
        assert_eq!(targets[0], at(".oh-my-zsh"));
        assert_eq!(targets[1], at(".oh-my-zsh/custom"));
        assert!(mounts[1].host.ends_with(".incog/empty"));
        assert!(targets.contains(&at(".incog/omz-custom/plugins")));
        assert!(mounts
            .iter()
            .all(|m| m.read_only && !m.host.ends_with("custom")));
        let rc = render_zshrc(None, &[], false);
        assert!(rc.contains("ZSH_CUSTOM=\"$HOME/.incog/omz-custom\""));
    }

    #[test]
    fn no_oh_my_zsh_means_no_rc() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!write_incognito_theme_rc(dir.path(), dir.path()).unwrap());
    }
}
