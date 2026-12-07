//! On by default (`[shell] host_theme = false` turns it off): give zsh, bash
//! and fish sessions the look and plugins of the user's own shell, without
//! running their rc files.
//!
//! The host rc is only *read*, for a few declared things, and only values made
//! of `[A-Za-z0-9_./-]` are used. Exports, aliases, tokens and everything else
//! in it stay out of the session. What is recognised:
//!
//! - **Oh My Zsh**: `ZSH_THEME` and `plugins=(...)`. Oh My Zsh, its custom
//!   plugins and themes are bound read-only, but not the `custom/*.zsh` files
//!   it would source, where people keep exports and tokens: an empty directory
//!   covers `custom`, and `ZSH_CUSTOM` points at a session directory holding
//!   only `plugins` and `themes`.
//! - **Plugins sourced directly** (`source ~/.zsh/zsh-autosuggestions/...`,
//!   or a distribution package under `/usr/share`): the known plugin and theme
//!   files in [`KNOWN_PLUGIN_FILES`]. A plugin under the home has its own
//!   directory bound read-only, unless that is inside an identity directory
//!   (`~/.config`, `~/.local/share`, ...), which is never shared.
//! - **Powerlevel10k** and its `~/.p10k.zsh`, and the `gitstatusd` it would
//!   otherwise download into every new home.
//! - **Starship**, when the rc of that shell runs `starship init`: the binary
//!   and `~/.config/starship.toml`, for zsh, bash and fish.

use std::path::{Path, PathBuf};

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

/// Plugin and theme entry files that are safe to source by themselves.
pub const KNOWN_PLUGIN_FILES: &[&str] = &[
    "zsh-autosuggestions.zsh",
    "zsh-autosuggestions.plugin.zsh",
    "zsh-syntax-highlighting.zsh",
    "zsh-syntax-highlighting.plugin.zsh",
    "fast-syntax-highlighting.plugin.zsh",
    "zsh-history-substring-search.zsh",
    "zsh-history-substring-search.plugin.zsh",
    "zsh-completions.plugin.zsh",
    "powerlevel10k.zsh-theme",
];

/// Where the generated rc goes: an incognito session's `.zshrc`, or a file a
/// profile's `.zshrc` sources (`~/.incog/host-theme.zsh`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeTarget {
    Incognito,
    Profile,
}

/// A profile sources this file from its `.zshrc`; Incog rewrites it each session.
pub const PROFILE_HOST_THEME: &str = ".incog/host-theme.zsh";
/// Sourced from `.profile.incog` by bash and fish (Starship).
pub const HOST_THEME_BASH: &str = ".incog/host-theme.bash";
pub const HOST_THEME_FISH: &str = ".incog/host-theme.fish";
/// Where a Starship binary that lives in the host home appears in a session.
const SESSION_STARSHIP: &str = ".incog/bin/starship";

/// One plugin or theme file the host zshrc sources directly.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sourced {
    /// The path as the session sees it (`$HOME/...` or absolute).
    session_path: String,
    /// Its directory under the host home, to bind read-only (relative to the
    /// home). `None` for a system path, which sessions already see.
    bind_rel: Option<PathBuf>,
}

/// What of the host's shell setup a session can have.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct HostShell {
    /// Oh My Zsh: theme and plugins.
    omz: Option<(Option<String>, Vec<String>)>,
    sourced: Vec<Sourced>,
    /// The Starship binary on the host, when some rc initialises it.
    starship: Option<PathBuf>,
    starship_zsh: bool,
    starship_bash: bool,
    starship_fish: bool,
}

impl HostShell {
    fn zsh_is_empty(&self) -> bool {
        self.omz.is_none()
            && self.sourced.is_empty()
            && !(self.starship.is_some() && self.starship_zsh)
    }
    fn is_empty(&self) -> bool {
        self.zsh_is_empty()
            && !(self.starship.is_some() && (self.starship_bash || self.starship_fish))
    }
    fn uses_p10k(&self) -> bool {
        self.omz
            .as_ref()
            .is_some_and(|(t, _)| t.as_deref().is_some_and(|t| t.contains("powerlevel10k")))
            || self
                .sourced
                .iter()
                .any(|s| s.session_path.ends_with("powerlevel10k.zsh-theme"))
    }
    /// The Starship binary as the session reaches it.
    fn starship_in_session(&self, host_home: &Path) -> Option<String> {
        let bin = self.starship.as_ref()?;
        Some(if bin.starts_with(host_home) {
            format!("$HOME/{SESSION_STARSHIP}")
        } else {
            bin.display().to_string()
        })
    }
}

/// `source PATH` / `. PATH` lines naming a known plugin file that exists.
fn sourced_plugins(zshrc: &str, host_home: &Path) -> Vec<Sourced> {
    let mut out: Vec<Sourced> = Vec::new();
    for raw in zshrc.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some(arg) = line
            .strip_prefix("source ")
            .or_else(|| line.strip_prefix(". "))
        else {
            continue;
        };
        let arg = unquote(arg.split_whitespace().next().unwrap_or(""));
        let (rel, absolute) = if let Some(r) = arg
            .strip_prefix("~/")
            .or_else(|| arg.strip_prefix("$HOME/"))
            .or_else(|| arg.strip_prefix("${HOME}/"))
        {
            (Some(r), host_home.join(r))
        } else if arg.starts_with('/') {
            (None, PathBuf::from(arg))
        } else {
            continue;
        };
        if !safe(rel.unwrap_or(arg)) || arg.contains("..") {
            continue;
        }
        let known = absolute
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| KNOWN_PLUGIN_FILES.contains(&n));
        if !known || !absolute.is_file() {
            continue;
        }
        let entry = match absolute.strip_prefix(host_home) {
            Ok(rel) => {
                let Some(dir) = rel.parent().filter(|d| !d.as_os_str().is_empty()) else {
                    continue; // a file directly in the home: its directory is the home
                };
                // Never bind anything inside an identity directory.
                if incog_domain::sandbox::IDENTITY_DIRS
                    .iter()
                    .any(|id| dir.starts_with(id))
                {
                    continue;
                }
                Sourced {
                    session_path: format!("$HOME/{}", rel.display()),
                    bind_rel: Some(dir.to_path_buf()),
                }
            }
            Err(_) => Sourced {
                session_path: absolute.display().to_string(),
                bind_rel: None,
            },
        };
        if !out.contains(&entry) {
            out.push(entry);
        }
    }
    out
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn detect(host_home: &Path) -> HostShell {
    let read = |rel: &str| std::fs::read_to_string(host_home.join(rel)).unwrap_or_default();
    let zshrc = read(".zshrc");
    let mut shell = HostShell::default();
    if host_home.join(".oh-my-zsh/oh-my-zsh.sh").is_file() {
        shell.omz = Some(parse_omz_settings(&zshrc));
    }
    let omz_plugins: Vec<String> = shell
        .omz
        .as_ref()
        .map(|(_, p)| p.clone())
        .unwrap_or_default();
    let omz_p10k = shell.uses_p10k();
    shell.sourced = sourced_plugins(&zshrc, host_home)
        .into_iter()
        .filter(|s| {
            // Oh My Zsh already loads these.
            let file = s.session_path.rsplit('/').next().unwrap_or("");
            let name = file.split('.').next().unwrap_or("");
            !(omz_plugins.iter().any(|p| p == name)
                || (omz_p10k && file == "powerlevel10k.zsh-theme"))
        })
        .collect();
    let uses = |rc: &str| rc.contains("starship init");
    shell.starship_zsh = uses(&zshrc);
    shell.starship_bash = uses(&read(".bashrc"));
    shell.starship_fish = uses(&read(".config/fish/config.fish"));
    if shell.starship_zsh || shell.starship_bash || shell.starship_fish {
        shell.starship = find_on_path("starship");
    }
    shell
}

/// What a session gets from the host's shell setup, in words, for messages:
/// `Oh My Zsh theme and plugins`, `zsh plugins`, `Starship prompt`, or a
/// combination. `None` when there is nothing to share.
pub fn host_shell_summary(host_home: &Path) -> Option<String> {
    let shell = detect(host_home);
    let mut parts = Vec::new();
    if shell.omz.is_some() {
        parts.push("Oh My Zsh theme and plugins");
    }
    if !shell.sourced.is_empty() {
        parts.push(if shell.omz.is_some() {
            "other zsh plugins"
        } else {
            "zsh plugins"
        });
    }
    if shell.starship.is_some() {
        parts.push("Starship prompt");
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

pub fn render_zshrc(theme: Option<&str>, plugins: &[String], standalone_p10k: bool) -> String {
    let mut shell = HostShell {
        omz: Some((theme.map(String::from), plugins.to_vec())),
        ..HostShell::default()
    };
    if standalone_p10k {
        shell.sourced.push(Sourced {
            session_path: "$HOME/powerlevel10k/powerlevel10k.zsh-theme".into(),
            bind_rel: Some(PathBuf::from("powerlevel10k")),
        });
    }
    render(&shell, Path::new("/nonexistent"), ThemeTarget::Incognito)
}

fn render(shell: &HostShell, host_home: &Path, target: ThemeTarget) -> String {
    let head = match target {
        ThemeTarget::Incognito => "# Incog incognito shell: your shell's theme and plugins, without your .zshrc.\n",
        ThemeTarget::Profile => "# Written by Incog at each session start: your host shell's theme and plugins,\n\
                                 # read-only, without your host .zshrc. Sourced by this profile's .zshrc.\n",
    };
    let mut rc = String::from(head);
    rc.push_str("# Turn off with [shell] host_theme = false in ~/.config/incog/config.toml.\n");
    if let Some((theme, plugins)) = &shell.omz {
        rc.push_str(
            "export ZSH=\"$HOME/.oh-my-zsh\"\n\
             ZSH_CUSTOM=\"$HOME/.incog/omz-custom\"\n\
             ZSH_DISABLE_COMPFIX=true\n\
             DISABLE_AUTO_UPDATE=true\n\
             zstyle ':omz:update' mode disabled\n\
             ZSH_CACHE_DIR=\"$HOME/.cache/oh-my-zsh\"\n\
             mkdir -p \"$ZSH_CACHE_DIR/completions\"\n",
        );
        rc.push_str(&format!(
            "ZSH_THEME=\"{}\"\n",
            theme.as_deref().unwrap_or("")
        ));
        rc.push_str(&format!("plugins=({})\n", plugins.join(" ")));
        rc.push_str("source \"$ZSH/oh-my-zsh.sh\"\n");
    } else {
        rc.push_str("autoload -Uz compinit && compinit -C 2>/dev/null\n");
        // No framework sets a prompt: keep the profile starter's default
        // unless Powerlevel10k or Starship will.
        if target == ThemeTarget::Profile && !shell.uses_p10k() && !shell.starship_zsh {
            rc.push_str(
                "autoload -Uz promptinit && promptinit 2>/dev/null\nprompt adam1 2>/dev/null\n",
            );
        }
    }
    if target == ThemeTarget::Incognito {
        // Shared history (Oh My Zsh turns it on) tries to lock HISTFILE, which
        // is /dev/null in incognito. Incognito keeps history in memory only.
        rc.push_str("unsetopt share_history inc_append_history 2>/dev/null\nSAVEHIST=0\n");
    }
    for s in &shell.sourced {
        rc.push_str(&format!(
            "[[ -f \"{0}\" ]] && source \"{0}\"\n",
            s.session_path
        ));
    }
    if shell.starship_zsh {
        if let Some(bin) = shell.starship_in_session(host_home) {
            rc.push_str(&format!(
                "[[ -x \"{bin}\" ]] && eval \"$(\"{bin}\" init zsh)\"\n"
            ));
        }
    }
    rc.push_str("[[ -f \"$HOME/.p10k.zsh\" ]] && source \"$HOME/.p10k.zsh\"\n");
    if target == ThemeTarget::Incognito {
        rc.push_str("[[ -f \"$HOME/.profile.incog\" ]] && source \"$HOME/.profile.incog\"\n");
    }
    rc
}

/// bash and fish have no theme framework to read; Starship is what they share.
fn write_other_shells(home: &Path, host_home: &Path, shell: &HostShell) -> std::io::Result<()> {
    let bin = shell.starship_in_session(host_home);
    for (rel, wanted, body) in [
        (
            HOST_THEME_BASH,
            shell.starship_bash,
            bin.as_ref()
                .map(|b| format!("[ -x \"{b}\" ] && eval \"$(\"{b}\" init bash)\"\n")),
        ),
        (
            HOST_THEME_FISH,
            shell.starship_fish,
            bin.as_ref()
                .map(|b| format!("test -x \"{b}\"; and \"{b}\" init fish | source\n")),
        ),
    ] {
        let path = home.join(rel);
        match body.filter(|_| wanted) {
            Some(body) => {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(
                    &path,
                    format!("# Written by Incog: your Starship prompt.\n{body}"),
                )?;
            }
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    Ok(())
}

/// Whether a profile has its own Oh My Zsh install (it then manages its shell
/// itself and the host's is not mounted over it).
pub fn profile_has_own_omz(home: &Path) -> bool {
    home.join(".oh-my-zsh/oh-my-zsh.sh").is_file()
}

/// Writes `home/.incog/host-theme.zsh` (and the bash and fish files) for a
/// profile session, or removes them when the host has nothing to share or the
/// profile has its own Oh My Zsh. Returns whether anything was written.
pub fn write_profile_host_theme(home: &Path, host_home: &Path) -> std::io::Result<bool> {
    let path = home.join(PROFILE_HOST_THEME);
    let shell = if profile_has_own_omz(home) {
        HostShell::default()
    } else {
        detect(host_home)
    };
    write_other_shells(home, host_home, &shell)?;
    if shell.zsh_is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(!shell.is_empty());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, render(&shell, host_home, ThemeTarget::Profile))?;
    Ok(true)
}

/// Removes stale host-theme files (the setting was turned off).
pub fn remove_profile_host_theme(home: &Path) {
    for rel in [PROFILE_HOST_THEME, HOST_THEME_BASH, HOST_THEME_FISH] {
        let _ = std::fs::remove_file(home.join(rel));
    }
}

/// Writes `home/.zshrc` (and the bash and fish files) for an incognito session
/// when the host has something to share. Returns whether it did.
pub fn write_incognito_theme_rc(home: &Path, host_home: &Path) -> std::io::Result<bool> {
    let shell = detect(host_home);
    if shell.is_empty() {
        return Ok(false);
    }
    write_other_shells(home, host_home, &shell)?;
    if !shell.zsh_is_empty() {
        std::fs::write(
            home.join(".zshrc"),
            render(&shell, host_home, ThemeTarget::Incognito),
        )?;
    }
    Ok(true)
}

fn ro(host: &Path, target: &Path) -> MountSpec {
    MountSpec {
        host: host.display().to_string(),
        target: target.display().to_string(),
        read_only: true,
    }
}

/// Read-only binds for the files written by [`write_incognito_theme_rc`] and
/// [`write_profile_host_theme`], in the order they must be applied. Creates
/// the session-side mount points.
pub fn incognito_theme_mounts(home: &Path, host_home: &Path) -> std::io::Result<Vec<MountSpec>> {
    let mut mounts = Vec::new();
    let shell = detect(host_home);
    if shell.is_empty() {
        return Ok(mounts);
    }
    // A session home's own (non-empty) file or directory wins over the host's.
    let own_file = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0);
    let own_dir = |p: &Path| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some());

    if shell.omz.is_some() {
        let omz = host_home.join(".oh-my-zsh");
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
    }
    // Plugins the host rc sources directly: each one's own directory.
    for rel in shell.sourced.iter().filter_map(|s| s.bind_rel.as_ref()) {
        let (host_dir, target) = (host_home.join(rel), home.join(rel));
        if host_dir.is_dir()
            && !own_dir(&target)
            && !mounts
                .iter()
                .any(|m| m.target == target.display().to_string())
        {
            std::fs::create_dir_all(&target)?;
            mounts.push(ro(&host_dir, &target));
        }
    }
    if shell.uses_p10k() {
        // Powerlevel10k's git helper: without the host's copy, every new session
        // home downloads it again before the first prompt (and hangs offline).
        let gitstatus = host_home.join(".cache/gitstatus");
        let has_helper = std::fs::read_dir(&gitstatus).is_ok_and(|d| {
            d.flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("gitstatusd"))
        });
        let target = home.join(".cache/gitstatus");
        if has_helper && !own_dir(&target) {
            std::fs::create_dir_all(&target)?;
            mounts.push(ro(&gitstatus, &target));
        }
        if host_home.join(".p10k.zsh").is_file() && !own_file(&home.join(".p10k.zsh")) {
            mounts.push(ro(&host_home.join(".p10k.zsh"), &home.join(".p10k.zsh")));
        }
    }
    if let Some(bin) = &shell.starship {
        if bin.starts_with(host_home) {
            let target = home.join(SESSION_STARSHIP);
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            if !target.exists() {
                std::fs::write(&target, b"")?; // a file to bind over
            }
            mounts.push(ro(bin, &target));
        }
        let config = host_home.join(STARSHIP_CONFIG);
        let target = home.join(STARSHIP_CONFIG);
        if config.is_file() && !own_file(&target) {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            if !target.exists() {
                std::fs::write(&target, b"")?;
            }
            mounts.push(ro(&config, &target));
        }
    }
    Ok(mounts)
}

/// Starship's config, relative to a home. The one file under `~/.config`
/// that sessions are given (read-only): it holds prompt settings.
pub const STARSHIP_CONFIG: &str = ".config/starship.toml";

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

    /// A host home with plugins installed by hand, no Oh My Zsh.
    fn plain_host(dir: &Path) -> PathBuf {
        let host = dir.join("host");
        for d in [
            ".zsh/zsh-autosuggestions",
            ".zsh/zsh-syntax-highlighting",
            ".config/zsh/plugins/fsh",
            ".ssh",
        ] {
            std::fs::create_dir_all(host.join(d)).unwrap();
        }
        for f in [
            ".zsh/zsh-autosuggestions/zsh-autosuggestions.zsh",
            ".zsh/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh",
            ".config/zsh/plugins/fsh/fast-syntax-highlighting.plugin.zsh",
            ".ssh/zsh-autosuggestions.zsh",
            "zsh-autosuggestions.zsh",
            ".zsh/secrets.zsh",
        ] {
            std::fs::write(host.join(f), "# plugin").unwrap();
        }
        let rc = [
            "export TOKEN=secret",
            "source ~/.zsh/zsh-autosuggestions/zsh-autosuggestions.zsh",
            "source $HOME/.zsh/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh # last",
            "source ~/.zsh/secrets.zsh",
            "source ~/.config/zsh/plugins/fsh/fast-syntax-highlighting.plugin.zsh",
            "source ~/.ssh/zsh-autosuggestions.zsh",
            "source ~/zsh-autosuggestions.zsh",
            "source ~/.zsh/../.ssh/zsh-autosuggestions.zsh",
            "source \"$(evil)/zsh-autosuggestions.zsh\"",
        ]
        .join("\n");
        std::fs::write(host.join(".zshrc"), rc).unwrap();
        host
    }

    #[test]
    fn plugins_sourced_directly_are_shared_without_oh_my_zsh() {
        let dir = tempfile::tempdir().unwrap();
        let host = plain_host(dir.path());
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        assert!(write_incognito_theme_rc(&home, &host).unwrap());
        let rc = std::fs::read_to_string(home.join(".zshrc")).unwrap();
        assert!(rc.contains("source \"$HOME/.zsh/zsh-autosuggestions/zsh-autosuggestions.zsh\""));
        assert!(rc
            .contains("source \"$HOME/.zsh/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh\""));
        // Not a known plugin file, an identity directory, the home itself, `..`,
        // a substitution, and no Oh My Zsh lines.
        for leak in [
            "secrets",
            "TOKEN",
            ".config/zsh",
            ".ssh",
            "$HOME/zsh-autosuggestions.zsh",
            "evil",
            "oh-my-zsh",
        ] {
            assert!(
                !rc.contains(leak),
                "{leak} must not reach the session rc:\n{rc}"
            );
        }
        let mounts = incognito_theme_mounts(&home, &host).unwrap();
        let hosts: Vec<String> = mounts.iter().map(|m| m.host.clone()).collect();
        assert_eq!(
            hosts,
            vec![
                host.join(".zsh/zsh-autosuggestions").display().to_string(),
                host.join(".zsh/zsh-syntax-highlighting")
                    .display()
                    .to_string(),
            ],
            "only each plugin's own directory is bound"
        );
        assert!(mounts.iter().all(|m| m.read_only));
    }

    #[test]
    fn starship_is_shared_per_shell_with_its_config() {
        let dir = tempfile::tempdir().unwrap();
        let (host, home) = (dir.path().join("host"), dir.path().join("home"));
        std::fs::create_dir_all(host.join(".config/fish")).unwrap();
        std::fs::create_dir_all(host.join(".local/bin")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(host.join(".local/bin/starship"), "#!/bin/sh\n").unwrap();
        std::fs::write(host.join(".config/starship.toml"), "add_newline = false\n").unwrap();
        std::fs::write(host.join(".bashrc"), "eval \"$(starship init bash)\"\n").unwrap();
        std::fs::write(
            host.join(".config/fish/config.fish"),
            "starship init fish | source\n",
        )
        .unwrap();
        let shell = HostShell {
            starship: Some(host.join(".local/bin/starship")),
            ..detect(&host)
        };
        assert!(shell.starship_bash && shell.starship_fish && !shell.starship_zsh);
        assert!(shell.zsh_is_empty() && !shell.is_empty());
        write_other_shells(&home, &host, &shell).unwrap();
        let bash = std::fs::read_to_string(home.join(HOST_THEME_BASH)).unwrap();
        assert!(
            bash.contains("\"$HOME/.incog/bin/starship\" init bash"),
            "{bash}"
        );
        let fish = std::fs::read_to_string(home.join(HOST_THEME_FISH)).unwrap();
        assert!(fish.contains("init fish | source"), "{fish}");
        // A system-wide binary is used where it is; nothing to bind for it.
        let system = HostShell {
            starship: Some(PathBuf::from("/usr/bin/starship")),
            ..shell.clone()
        };
        assert_eq!(
            system.starship_in_session(&host).as_deref(),
            Some("/usr/bin/starship")
        );
        // Turning it off removes the files.
        write_other_shells(&home, &host, &HostShell::default()).unwrap();
        assert!(!home.join(HOST_THEME_BASH).exists() && !home.join(HOST_THEME_FISH).exists());
    }

    #[test]
    fn no_oh_my_zsh_means_no_rc() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!write_incognito_theme_rc(dir.path(), dir.path()).unwrap());
    }
}
