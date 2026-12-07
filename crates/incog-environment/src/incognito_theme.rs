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
//! - **Known zsh plugins and prompts** ([`KNOWN_PLUGINS`]): autosuggestions,
//!   syntax highlighting, history-substring-search, completions, autocomplete,
//!   vi-mode, fzf-tab, autopair, you-should-use, zsh-z, Powerlevel10k,
//!   Spaceship and Pure. They are found by name where plugin managers keep
//!   them (zinit, antidote, zplug, antigen, zgenom, sheldon), in a
//!   distribution package, or by a `source` line, when the host config
//!   mentions them. Each plugin's own directory is bound read-only. Inside an
//!   identity directory (`~/.config`, `~/.local/share`, ...) only a directory
//!   that is itself a known plugin is ever bound, never its parent.
//! - **Powerlevel10k**'s `~/.p10k.zsh`, and the `gitstatusd` it would
//!   otherwise download into every new home.
//! - **Tools with an init line** ([`INIT_TOOLS`]): Starship, zoxide, direnv
//!   and fzf, for zsh, bash and fish, when that shell's rc sets them up.
//!   Starship's `~/.config/starship.toml` comes with it.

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

/// How a known plugin is switched on once its files are there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Activate {
    /// `source` the entry file.
    Source,
    /// The Pure prompt: on `fpath`, then `prompt pure`.
    PromptPure,
}

/// A zsh plugin or prompt Incog knows how to load by itself.
struct KnownPlugin {
    /// The repository's name, which is also its directory's name.
    repo: &'static str,
    /// Text in the host's shell config that means the user uses it.
    mentions: &'static [&'static str],
    /// Entry files, first match wins.
    entries: &'static [&'static str],
    activate: Activate,
    /// Loads after the others (syntax highlighters wrap what came before).
    late: u8,
}

const fn plugin(
    repo: &'static str,
    mentions: &'static [&'static str],
    entries: &'static [&'static str],
) -> KnownPlugin {
    KnownPlugin {
        repo,
        mentions,
        entries,
        activate: Activate::Source,
        late: 0,
    }
}

/// Plugins and prompts shared with sessions when the host config mentions them.
const KNOWN_PLUGINS: &[KnownPlugin] = &[
    plugin(
        "zsh-autosuggestions",
        &["zsh-autosuggestions"],
        &["zsh-autosuggestions.zsh", "zsh-autosuggestions.plugin.zsh"],
    ),
    plugin(
        "zsh-completions",
        &["zsh-completions"],
        &["zsh-completions.plugin.zsh"],
    ),
    plugin(
        "zsh-autocomplete",
        &["zsh-autocomplete"],
        &["zsh-autocomplete.plugin.zsh"],
    ),
    plugin(
        "zsh-vi-mode",
        &["zsh-vi-mode"],
        &["zsh-vi-mode.plugin.zsh", "zsh-vi-mode.zsh"],
    ),
    plugin("fzf-tab", &["fzf-tab"], &["fzf-tab.plugin.zsh"]),
    plugin(
        "zsh-autopair",
        &["zsh-autopair"],
        &["autopair.zsh", "zsh-autopair.plugin.zsh"],
    ),
    plugin(
        "zsh-you-should-use",
        &["zsh-you-should-use", "you-should-use"],
        &["you-should-use.plugin.zsh", "zsh-you-should-use.plugin.zsh"],
    ),
    plugin("zsh-z", &["zsh-z"], &["zsh-z.plugin.zsh"]),
    plugin(
        "powerlevel10k",
        &["powerlevel10k"],
        &["powerlevel10k.zsh-theme"],
    ),
    plugin(
        "spaceship-prompt",
        &["spaceship-prompt", "spaceship.zsh"],
        &["spaceship.zsh", "spaceship.zsh-theme"],
    ),
    KnownPlugin {
        repo: "pure",
        mentions: &["sindresorhus/pure", "prompt pure", "/pure/pure.zsh"],
        entries: &["pure.zsh"],
        activate: Activate::PromptPure,
        late: 0,
    },
    KnownPlugin {
        repo: "zsh-syntax-highlighting",
        mentions: &["zsh-syntax-highlighting"],
        entries: &[
            "zsh-syntax-highlighting.zsh",
            "zsh-syntax-highlighting.plugin.zsh",
        ],
        activate: Activate::Source,
        late: 1,
    },
    KnownPlugin {
        repo: "fast-syntax-highlighting",
        mentions: &["fast-syntax-highlighting"],
        entries: &["fast-syntax-highlighting.plugin.zsh"],
        activate: Activate::Source,
        late: 1,
    },
    KnownPlugin {
        repo: "zsh-history-substring-search",
        mentions: &["zsh-history-substring-search"],
        entries: &[
            "zsh-history-substring-search.zsh",
            "zsh-history-substring-search.plugin.zsh",
        ],
        activate: Activate::Source,
        // After the highlighters, as its README asks.
        late: 2,
    },
];

/// Entry files of the known plugins: what a `source` line may name.
pub const KNOWN_PLUGIN_FILES: &[&str] = &[
    "zsh-autosuggestions.zsh",
    "zsh-autosuggestions.plugin.zsh",
    "zsh-completions.plugin.zsh",
    "zsh-autocomplete.plugin.zsh",
    "zsh-vi-mode.plugin.zsh",
    "zsh-vi-mode.zsh",
    "fzf-tab.plugin.zsh",
    "autopair.zsh",
    "zsh-autopair.plugin.zsh",
    "you-should-use.plugin.zsh",
    "zsh-you-should-use.plugin.zsh",
    "zsh-z.plugin.zsh",
    "powerlevel10k.zsh-theme",
    "spaceship.zsh",
    "spaceship.zsh-theme",
    "zsh-syntax-highlighting.zsh",
    "zsh-syntax-highlighting.plugin.zsh",
    "fast-syntax-highlighting.plugin.zsh",
    "zsh-history-substring-search.zsh",
    "zsh-history-substring-search.plugin.zsh",
];

/// Where plugin managers and people keep a plugin called `repo`, relative to
/// the home (`*` is one directory) or absolute. Each is the plugin's own
/// directory, never a parent that holds other things.
fn plugin_locations(repo: &str) -> Vec<String> {
    vec![
        // by hand
        format!(".zsh/{repo}"),
        format!(".zsh/plugins/{repo}"),
        format!(".zsh-plugins/{repo}"),
        format!(".config/zsh/plugins/{repo}"),
        format!(".local/share/zsh/plugins/{repo}"),
        // zinit
        format!(".local/share/zinit/plugins/*---{repo}"),
        format!(".zinit/plugins/*---{repo}"),
        // antidote
        format!(".cache/antidote/*-SLASH-{repo}"),
        // zplug, antigen, zgenom, sheldon
        format!(".zplug/repos/*/{repo}"),
        format!(".antigen/bundles/*/{repo}"),
        format!(".zgenom/sources/*/{repo}/___"),
        format!(".local/share/sheldon/repos/github.com/*/{repo}"),
        // distribution packages
        format!("/usr/share/{repo}"),
        format!("/usr/share/zsh/plugins/{repo}"),
        format!("/usr/share/zsh-theme-{repo}"),
        format!("/usr/share/zsh-{repo}"),
    ]
}

/// Directories matching one location pattern.
fn expand_location(host_home: &Path, pattern: &str) -> Vec<PathBuf> {
    let base = if pattern.starts_with('/') {
        PathBuf::from("/")
    } else {
        host_home.to_path_buf()
    };
    let mut found = vec![base];
    for part in pattern.trim_start_matches('/').split('/') {
        let mut next = Vec::new();
        for dir in &found {
            match part.split_once('*') {
                None => next.push(dir.join(part)),
                Some((prefix, suffix)) => {
                    let Ok(entries) = std::fs::read_dir(dir) else {
                        continue;
                    };
                    let mut names: Vec<String> = entries
                        .flatten()
                        .filter_map(|e| e.file_name().into_string().ok())
                        .filter(|n| n.starts_with(prefix) && n.ends_with(suffix) && safe(n))
                        .collect();
                    names.sort();
                    next.extend(names.into_iter().map(|n| dir.join(n)));
                }
            }
        }
        found = next;
    }
    found.into_iter().filter(|p| p.is_dir()).collect()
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
/// Sourced from `.profile.incog` by bash and fish (tools with an init line).
pub const HOST_THEME_BASH: &str = ".incog/host-theme.bash";
pub const HOST_THEME_FISH: &str = ".incog/host-theme.fish";
/// Where a tool binary that lives in the host home appears in a session.
const SESSION_BIN: &str = ".incog/bin";

/// One plugin or theme file a session loads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sourced {
    /// The file as the session sees it (`$HOME/...` or absolute).
    session_path: String,
    /// Its directory under the host home, to bind read-only (relative to the
    /// home). `None` for a system path, which sessions already see.
    bind_rel: Option<PathBuf>,
    activate: Activate,
    late: u8,
}

/// A command-line tool that hooks into the shell with one line in the rc
/// (`eval "$(tool init zsh)"`), which Incog can write itself.
struct InitTool {
    name: &'static str,
    /// What the rc contains when the user uses it, with `{sh}` for the shell.
    marker: &'static str,
    /// Arguments that print the hook for a shell.
    args: &'static str,
    /// Config files a session reads (relative to the home), bound read-only.
    config: &'static [&'static str],
}

const INIT_TOOLS: &[InitTool] = &[
    InitTool {
        name: "starship",
        marker: "starship init",
        args: "init {sh}",
        config: &[".config/starship.toml"],
    },
    InitTool {
        name: "zoxide",
        marker: "zoxide init",
        args: "init {sh}",
        config: &[],
    },
    InitTool {
        name: "direnv",
        marker: "direnv hook",
        args: "hook {sh}",
        config: &[],
    },
    InitTool {
        name: "fzf",
        marker: "fzf --{sh}",
        args: "--{sh}",
        config: &[],
    },
];

/// A tool found on the host and the shells whose rc initialises it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ToolUse {
    name: &'static str,
    bin: PathBuf,
    args: &'static str,
    config: &'static [&'static str],
    zsh: bool,
    bash: bool,
    fish: bool,
}

impl ToolUse {
    /// The binary as the session reaches it.
    fn bin_in_session(&self, host_home: &Path) -> String {
        if self.bin.starts_with(host_home) {
            format!("$HOME/{SESSION_BIN}/{}", self.name)
        } else {
            self.bin.display().to_string()
        }
    }
    fn args_for(&self, sh: &str) -> String {
        self.args.replace("{sh}", sh)
    }
}

/// What of the host's shell setup a session can have.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct HostShell {
    /// Oh My Zsh: theme and plugins.
    omz: Option<(Option<String>, Vec<String>)>,
    sourced: Vec<Sourced>,
    tools: Vec<ToolUse>,
}

impl HostShell {
    fn zsh_is_empty(&self) -> bool {
        self.omz.is_none() && self.sourced.is_empty() && !self.tools.iter().any(|t| t.zsh)
    }
    fn is_empty(&self) -> bool {
        self.zsh_is_empty() && !self.tools.iter().any(|t| t.bash || t.fish)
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
    /// Whether something sets the zsh prompt (so no fallback is needed).
    fn sets_zsh_prompt(&self) -> bool {
        self.uses_p10k()
            || self
                .sourced
                .iter()
                .any(|s| s.activate == Activate::PromptPure || s.session_path.contains("spaceship"))
            || self.tools.iter().any(|t| t.zsh && t.name == "starship")
    }
}

/// A plugin file under the host home (or a system path) as a session entry.
/// `identity_ok` allows a directory inside an identity directory, which is
/// only passed for a directory that is itself a known plugin.
fn sourced_entry(
    file: &Path,
    host_home: &Path,
    activate: Activate,
    late: u8,
    identity_ok: bool,
) -> Option<Sourced> {
    match file.strip_prefix(host_home) {
        Ok(rel) => {
            // A file directly in the home: its directory is the home.
            let dir = rel.parent().filter(|d| !d.as_os_str().is_empty())?;
            let in_identity = incog_domain::sandbox::IDENTITY_DIRS
                .iter()
                .any(|id| dir.starts_with(id));
            if in_identity && !identity_ok {
                return None;
            }
            Some(Sourced {
                session_path: format!("$HOME/{}", rel.display()),
                bind_rel: Some(dir.to_path_buf()),
                activate,
                late,
            })
        }
        Err(_) => Some(Sourced {
            session_path: file.display().to_string(),
            bind_rel: None,
            activate,
            late,
        }),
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
        let name = absolute.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !KNOWN_PLUGIN_FILES.contains(&name) || !absolute.is_file() {
            continue;
        }
        let known = KNOWN_PLUGINS.iter().find(|p| p.entries.contains(&name));
        // Inside an identity directory only a directory named after the
        // plugin itself is acceptable.
        let dir_is_plugin = known.is_some_and(|p| {
            absolute
                .parent()
                .and_then(|d| d.file_name())
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == p.repo || n.ends_with(&format!("---{}", p.repo)))
        });
        let late = known.map_or(0, |p| p.late);
        if let Some(entry) =
            sourced_entry(&absolute, host_home, Activate::Source, late, dir_is_plugin)
        {
            if !out.iter().any(|s| s.session_path == entry.session_path) {
                out.push(entry);
            }
        }
    }
    out
}

/// Known plugins the host config mentions, found where plugin managers keep
/// them. This is what makes zinit, antidote, zplug, antigen, zgenom and
/// sheldon setups work without reading their own syntax.
fn managed_plugins(
    config: &str,
    host_home: &Path,
    skip: &dyn Fn(&KnownPlugin) -> bool,
) -> Vec<Sourced> {
    let mut found: Vec<(usize, Sourced)> = Vec::new();
    for plugin in KNOWN_PLUGINS {
        if skip(plugin) {
            continue;
        }
        let Some(at) = plugin.mentions.iter().filter_map(|m| config.find(m)).min() else {
            continue;
        };
        let file = plugin_locations(plugin.repo)
            .iter()
            .flat_map(|loc| expand_location(host_home, loc))
            .find_map(|dir| {
                plugin
                    .entries
                    .iter()
                    .map(|e| dir.join(e))
                    .find(|f| f.is_file())
            });
        if let Some(entry) =
            file.and_then(|f| sourced_entry(&f, host_home, plugin.activate, plugin.late, true))
        {
            found.push((at, entry));
        }
    }
    // In the order the config mentions them.
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, s)| s).collect()
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn detect(host_home: &Path) -> HostShell {
    detect_with(host_home, &find_on_path)
}

fn detect_with(host_home: &Path, which: &dyn Fn(&str) -> Option<PathBuf>) -> HostShell {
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
    // Oh My Zsh already loads these.
    let by_omz =
        |repo: &str| omz_plugins.iter().any(|p| p == repo) || (omz_p10k && repo == "powerlevel10k");
    let mut sourced: Vec<Sourced> = sourced_plugins(&zshrc, host_home)
        .into_iter()
        .filter(|s| {
            let file = s.session_path.rsplit('/').next().unwrap_or("");
            !KNOWN_PLUGINS
                .iter()
                .any(|p| p.entries.contains(&file) && by_omz(p.repo))
        })
        .collect();
    // Plugin managers: the zshrc and the lists antidote and sheldon read.
    let config = [
        zshrc.as_str(),
        &read(".zsh_plugins.txt"),
        &read(".config/sheldon/plugins.toml"),
    ]
    .join("\n");
    let already = |p: &KnownPlugin| {
        by_omz(p.repo)
            || sourced.iter().any(|s| {
                p.entries
                    .iter()
                    .any(|e| s.session_path.ends_with(&format!("/{e}")))
            })
    };
    let managed = managed_plugins(&config, host_home, &already);
    sourced.extend(managed);
    sourced.sort_by_key(|s| s.late); // stable: keeps the order within a group
    shell.sourced = sourced;

    let bashrc = read(".bashrc");
    let fishrc = read(".config/fish/config.fish");
    for tool in INIT_TOOLS {
        let uses = |rc: &str, sh: &str| {
            rc.contains(&tool.marker.replace("{sh}", sh))
                || (!tool.marker.contains("{sh}") && rc.contains(tool.marker))
        };
        let (zsh, bash, fish) = (
            uses(&zshrc, "zsh"),
            uses(&bashrc, "bash"),
            uses(&fishrc, "fish"),
        );
        if !(zsh || bash || fish) {
            continue;
        }
        if let Some(bin) = which(tool.name) {
            shell.tools.push(ToolUse {
                name: tool.name,
                bin,
                args: tool.args,
                config: tool.config,
                zsh,
                bash,
                fish,
            });
        }
    }
    shell
}

/// What a session gets from the host's shell setup, in words, for messages:
/// `Oh My Zsh theme and plugins`, `zsh plugins`, `Starship`, or a combination.
/// `None` when there is nothing to share.
pub fn host_shell_summary(host_home: &Path) -> Option<String> {
    let shell = detect(host_home);
    let mut parts: Vec<String> = Vec::new();
    if shell.omz.is_some() {
        parts.push("Oh My Zsh theme and plugins".into());
    }
    if !shell.sourced.is_empty() {
        parts.push(
            if shell.omz.is_some() {
                "other zsh plugins"
            } else {
                "zsh plugins"
            }
            .into(),
        );
    }
    for tool in &shell.tools {
        parts.push(tool.name.into());
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// Host paths inside identity directories that sessions are given read-only:
/// a known plugin's own directory, and a tool's config file. The launcher's
/// identity check lets exactly these through.
pub fn shared_identity_paths(host_home: &Path) -> Vec<PathBuf> {
    let shell = detect(host_home);
    let in_identity = |rel: &Path| {
        incog_domain::sandbox::IDENTITY_DIRS
            .iter()
            .any(|id| rel.starts_with(id))
    };
    let mut out: Vec<PathBuf> = shell
        .sourced
        .iter()
        .filter_map(|s| s.bind_rel.as_ref())
        .filter(|rel| in_identity(rel))
        .map(|rel| host_home.join(rel))
        .collect();
    for tool in &shell.tools {
        out.extend(
            tool.config
                .iter()
                .filter(|c| in_identity(Path::new(c)))
                .map(|c| host_home.join(c)),
        );
    }
    out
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
            activate: Activate::Source,
            late: 0,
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
        // unless a prompt theme will.
        if target == ThemeTarget::Profile && !shell.sets_zsh_prompt() {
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
        match s.activate {
            Activate::Source => rc.push_str(&format!(
                "[[ -f \"{0}\" ]] && source \"{0}\"\n",
                s.session_path
            )),
            Activate::PromptPure => {
                let dir = s.session_path.rsplit_once('/').map_or("", |(d, _)| d);
                rc.push_str(&format!(
                    "[[ -d \"{dir}\" ]] && fpath+=(\"{dir}\") && autoload -U promptinit && promptinit && prompt pure\n"
                ));
            }
        }
    }
    for tool in shell.tools.iter().filter(|t| t.zsh) {
        let bin = tool.bin_in_session(host_home);
        rc.push_str(&format!(
            "[[ -x \"{bin}\" ]] && eval \"$(\"{bin}\" {})\"\n",
            tool.args_for("zsh")
        ));
    }
    rc.push_str("[[ -f \"$HOME/.p10k.zsh\" ]] && source \"$HOME/.p10k.zsh\"\n");
    if target == ThemeTarget::Incognito {
        rc.push_str("[[ -f \"$HOME/.profile.incog\" ]] && source \"$HOME/.profile.incog\"\n");
    }
    rc
}

/// bash and fish have no plugin framework Incog reads; what they share is the
/// tools with an init line.
fn write_other_shells(home: &Path, host_home: &Path, shell: &HostShell) -> std::io::Result<()> {
    let mut bash = String::new();
    let mut fish = String::new();
    for tool in &shell.tools {
        let bin = tool.bin_in_session(host_home);
        if tool.bash {
            bash.push_str(&format!(
                "[ -x \"{bin}\" ] && eval \"$(\"{bin}\" {})\"\n",
                tool.args_for("bash")
            ));
        }
        if tool.fish {
            fish.push_str(&format!(
                "test -x \"{bin}\"; and \"{bin}\" {} | source\n",
                tool.args_for("fish")
            ));
        }
    }
    for (rel, body) in [(HOST_THEME_BASH, bash), (HOST_THEME_FISH, fish)] {
        let path = home.join(rel);
        if body.is_empty() {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(
            &path,
            format!("# Written by Incog: the shell tools your own rc sets up.\n{body}"),
        )?;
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
    mounts_for(home, host_home, &detect(host_home))
}

fn mounts_for(home: &Path, host_home: &Path, shell: &HostShell) -> std::io::Result<Vec<MountSpec>> {
    let mut mounts: Vec<MountSpec> = Vec::new();
    if shell.is_empty() {
        return Ok(mounts);
    }
    // A session home's own (non-empty) file or directory wins over the host's.
    let own_file = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0);
    let own_dir = |p: &Path| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some());
    // An empty file to bind a host file over.
    let placeholder = |target: &Path| -> std::io::Result<()> {
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if !target.exists() {
            std::fs::write(target, b"")?;
        }
        Ok(())
    };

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
    // Each plugin's own directory.
    for rel in shell.sourced.iter().filter_map(|s| s.bind_rel.as_ref()) {
        let (host_dir, target) = (host_home.join(rel), home.join(rel));
        let target_s = target.display().to_string();
        if host_dir.is_dir() && !own_dir(&target) && !mounts.iter().any(|m| m.target == target_s) {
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
    for tool in &shell.tools {
        if tool.bin.starts_with(host_home) {
            let target = home.join(SESSION_BIN).join(tool.name);
            placeholder(&target)?;
            mounts.push(ro(&tool.bin, &target));
        }
        for rel in tool.config {
            let (config, target) = (host_home.join(rel), home.join(rel));
            if config.is_file() && !own_file(&target) {
                placeholder(&target)?;
                mounts.push(ro(&config, &target));
            }
        }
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
    fn tools_with_an_init_line_are_shared_per_shell() {
        let dir = tempfile::tempdir().unwrap();
        let (host, home) = (dir.path().join("host"), dir.path().join("home"));
        std::fs::create_dir_all(host.join(".config/fish")).unwrap();
        std::fs::create_dir_all(host.join(".local/bin")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(host.join(".local/bin/starship"), "#!/bin/sh\n").unwrap();
        std::fs::write(host.join(".config/starship.toml"), "add_newline = false\n").unwrap();
        std::fs::write(
            host.join(".zshrc"),
            "eval \"$(zoxide init zsh --cmd cd)\"\nsource <(fzf --zsh)\n",
        )
        .unwrap();
        std::fs::write(
            host.join(".bashrc"),
            "eval \"$(starship init bash)\"\neval \"$(direnv hook bash)\"\n",
        )
        .unwrap();
        std::fs::write(
            host.join(".config/fish/config.fish"),
            "starship init fish | source\n",
        )
        .unwrap();
        // starship lives in the home; zoxide and fzf are system-wide; direnv is absent.
        let which = |name: &str| match name {
            "starship" => Some(host.join(".local/bin/starship")),
            "zoxide" => Some(PathBuf::from("/usr/bin/zoxide")),
            "fzf" => Some(PathBuf::from("/usr/bin/fzf")),
            _ => None,
        };
        let shell = detect_with(&host, &which);
        let names: Vec<&str> = shell.tools.iter().map(|t| t.name).collect();
        assert_eq!(
            names,
            ["starship", "zoxide", "fzf"],
            "direnv is not installed"
        );
        let zsh = render(&shell, &host, ThemeTarget::Incognito);
        assert!(
            zsh.contains("eval \"$(\"/usr/bin/zoxide\" init zsh)\""),
            "{zsh}"
        );
        assert!(zsh.contains("eval \"$(\"/usr/bin/fzf\" --zsh)\""), "{zsh}");
        assert!(
            !zsh.contains("starship"),
            "zsh's rc does not use starship:\n{zsh}"
        );
        write_other_shells(&home, &host, &shell).unwrap();
        let bash = std::fs::read_to_string(home.join(HOST_THEME_BASH)).unwrap();
        assert!(
            bash.contains("\"$HOME/.incog/bin/starship\" init bash"),
            "{bash}"
        );
        assert!(
            !bash.contains("direnv") && !bash.contains("zoxide"),
            "{bash}"
        );
        let fish = std::fs::read_to_string(home.join(HOST_THEME_FISH)).unwrap();
        assert!(fish.contains("init fish | source"), "{fish}");
        // Binds: the home-installed binary and the Starship config, nothing else.
        let mounts = mounts_for(&home, &host, &shell).unwrap();
        let hosts: Vec<String> = mounts.iter().map(|m| m.host.clone()).collect();
        assert_eq!(
            hosts,
            vec![
                host.join(".local/bin/starship").display().to_string(),
                host.join(".config/starship.toml").display().to_string(),
            ]
        );
        // Turning it off removes the files.
        write_other_shells(&home, &host, &HostShell::default()).unwrap();
        assert!(!home.join(HOST_THEME_BASH).exists() && !home.join(HOST_THEME_FISH).exists());
    }

    /// The layouts plugin managers use, with the same plugin files in each.
    #[test]
    fn known_plugins_are_found_where_plugin_managers_keep_them() {
        let cases: &[(&str, &str, &str, &str)] = &[
            // (manager, config file, config text, plugin directory)
            ("zinit", ".zshrc", "zinit light zsh-users/zsh-autosuggestions", ".local/share/zinit/plugins/zsh-users---zsh-autosuggestions"),
            ("antidote", ".zsh_plugins.txt", "zsh-users/zsh-autosuggestions", ".cache/antidote/https-COLON--SLASH--SLASH-github.com-SLASH-zsh-users-SLASH-zsh-autosuggestions"),
            ("zplug", ".zshrc", "zplug \"zsh-users/zsh-autosuggestions\"", ".zplug/repos/zsh-users/zsh-autosuggestions"),
            ("antigen", ".zshrc", "antigen bundle zsh-users/zsh-autosuggestions", ".antigen/bundles/zsh-users/zsh-autosuggestions"),
            ("zgenom", ".zshrc", "zgenom load zsh-users/zsh-autosuggestions", ".zgenom/sources/zsh-users/zsh-autosuggestions/___"),
            ("sheldon", ".config/sheldon/plugins.toml", "[plugins.zsh-autosuggestions]\ngithub = \"zsh-users/zsh-autosuggestions\"", ".local/share/sheldon/repos/github.com/zsh-users/zsh-autosuggestions"),
            ("by hand", ".zshrc", "# I use zsh-autosuggestions", ".zsh/zsh-autosuggestions"),
        ];
        for (manager, config, text, plugin_dir) in cases {
            let dir = tempfile::tempdir().unwrap();
            let (host, home) = (dir.path().join("host"), dir.path().join("home"));
            std::fs::create_dir_all(host.join(plugin_dir)).unwrap();
            std::fs::create_dir_all(&home).unwrap();
            std::fs::write(host.join(plugin_dir).join("zsh-autosuggestions.zsh"), "#").unwrap();
            // A secret next to the plugins must never be bound with them.
            let parent = Path::new(plugin_dir).parent().unwrap();
            std::fs::write(host.join(parent).join("secrets.zsh"), "export TOKEN=x").unwrap();
            let config_path = host.join(config);
            std::fs::create_dir_all(config_path.parent().unwrap()).unwrap();
            std::fs::write(&config_path, format!("export TOKEN=secret\n{text}\n")).unwrap();

            let shell = detect_with(&host, &|_| None);
            assert_eq!(shell.sourced.len(), 1, "{manager}: {:?}", shell.sourced);
            let rc = render(&shell, &host, ThemeTarget::Incognito);
            assert!(
                rc.contains(&format!(
                    "source \"$HOME/{plugin_dir}/zsh-autosuggestions.zsh\""
                )),
                "{manager}:\n{rc}"
            );
            assert!(
                !rc.contains("TOKEN") && !rc.contains("secrets"),
                "{manager}:\n{rc}"
            );
            let mounts = mounts_for(&home, &host, &shell).unwrap();
            assert_eq!(mounts.len(), 1, "{manager}");
            assert_eq!(
                mounts[0].host,
                host.join(plugin_dir).display().to_string(),
                "{manager}"
            );
            assert!(mounts[0].read_only);
        }
    }

    #[test]
    fn plugin_order_and_prompts() {
        let dir = tempfile::tempdir().unwrap();
        let host = dir.path().join("host");
        for (d, f) in [
            (
                ".zsh/zsh-syntax-highlighting",
                "zsh-syntax-highlighting.zsh",
            ),
            (
                ".zsh/zsh-history-substring-search",
                "zsh-history-substring-search.zsh",
            ),
            (".zsh/zsh-autosuggestions", "zsh-autosuggestions.zsh"),
            (".zsh/pure", "pure.zsh"),
        ] {
            std::fs::create_dir_all(host.join(d)).unwrap();
            std::fs::write(host.join(d).join(f), "#").unwrap();
        }
        // Mentioned in the "wrong" order: highlighting first.
        std::fs::write(
            host.join(".zshrc"),
            "zinit light zsh-users/zsh-syntax-highlighting\nzinit light zsh-users/zsh-history-substring-search\n\
             zinit light zsh-users/zsh-autosuggestions\nzinit light sindresorhus/pure\n",
        )
        .unwrap();
        let shell = detect_with(&host, &|_| None);
        let rc = render(&shell, &host, ThemeTarget::Profile);
        let at = |needle: &str| {
            rc.find(needle)
                .unwrap_or_else(|| panic!("{needle} missing:\n{rc}"))
        };
        assert!(at("zsh-autosuggestions.zsh") < at("zsh-syntax-highlighting.zsh"));
        assert!(at("zsh-syntax-highlighting.zsh") < at("zsh-history-substring-search.zsh"));
        assert!(
            rc.contains("fpath+=(\"$HOME/.zsh/pure\")") && rc.contains("prompt pure"),
            "{rc}"
        );
        assert!(!rc.contains("prompt adam1"), "Pure sets the prompt:\n{rc}");
        // A word that merely contains "pure" does not pull in the Pure prompt.
        std::fs::write(host.join(".zshrc"), "# pure speculation\n").unwrap();
        assert!(detect_with(&host, &|_| None).sourced.is_empty());
    }

    #[test]
    fn no_oh_my_zsh_means_no_rc() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!write_incognito_theme_rc(dir.path(), dir.path()).unwrap());
    }
}
