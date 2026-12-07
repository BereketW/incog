//! Session prompt markers (`INCOG_*` + `~/.incog/prompt.{zsh,bash,fish,sh,nu}`).

use std::path::Path;

use crate::EnvError;

const PROMPT_ZSH: &str = include_str!("../../../integrations/zsh/incog-prompt.zsh");
const PROMPT_BASH: &str = include_str!("../../../integrations/bash/incog-prompt.bash");
const PROMPT_FISH: &str = include_str!("../../../integrations/fish/incog-prompt.fish");
/// dash, ksh, mksh: read through `$ENV` (see `POSIX_ENV_FILE`).
const PROMPT_SH: &str = include_str!("../../../integrations/sh/incog-prompt.sh");
const PROMPT_NU: &str = include_str!("../../../integrations/nu/incog-prompt.nu");

/// `$ENV` for sessions: interactive POSIX shells read it at start.
pub const POSIX_ENV_FILE: &str = ".incog/prompt.sh";

/// Shell startup for homes that have none yet (incognito sessions). Keeps zsh
/// out of its new-user wizard and gives every shell the session badge.
const MINIMAL_ZSHRC: &str = "# Incog session shell (temporary home)\n\
[[ -f \"$HOME/.profile.incog\" ]] && source \"$HOME/.profile.incog\"\n\
autoload -Uz compinit && compinit -C 2>/dev/null\n\
PS1='%~ %# '\n";
const MINIMAL_BASHRC: &str = "# Incog session shell (temporary home)\n\
PS1='\\w \\$ '\n\
[ -f \"$HOME/.profile.incog\" ] && . \"$HOME/.profile.incog\"\n";
const MINIMAL_FISH: &str = "# Incog session shell (temporary home)\n\
test -f \"$HOME/.profile.incog\"; and source \"$HOME/.profile.incog\"\n";
const MINIMAL_NU: &str = "# Incog session shell (temporary home)\nsource ~/.incog/prompt.nu\n";
/// Older Nushell asks to create a default config when either file is missing.
const MINIMAL_NU_ENV: &str = "# Incog session shell (temporary home)\n";

pub fn write_prompt_files(home: &Path, session: &str, indicator: &str) -> Result<(), EnvError> {
    let io = |e: std::io::Error| EnvError::Io(e.to_string());
    let incog_dir = home.join(".incog");
    std::fs::create_dir_all(&incog_dir).map_err(io)?;
    for (name, body) in [
        ("prompt.zsh", PROMPT_ZSH),
        ("prompt.bash", PROMPT_BASH),
        ("prompt.fish", PROMPT_FISH),
        ("prompt.sh", PROMPT_SH),
        ("prompt.nu", PROMPT_NU),
    ] {
        std::fs::write(incog_dir.join(name), body).map_err(io)?;
    }
    std::fs::write(
        home.join(".profile.incog"),
        profile_marker(session, indicator),
    )
    .map_err(io)?;
    Ok(())
}

/// Give a fresh home (incognito) minimal rc files so the badge shows.
/// Existing files are never touched.
pub fn write_minimal_shell_rc(home: &Path) -> Result<(), EnvError> {
    let io = |e: std::io::Error| EnvError::Io(e.to_string());
    let fish_dir = home.join(".config/fish");
    let nu_dir = home.join(".config/nushell");
    std::fs::create_dir_all(&fish_dir).map_err(io)?;
    std::fs::create_dir_all(&nu_dir).map_err(io)?;
    for (path, body) in [
        (home.join(".zshrc"), MINIMAL_ZSHRC),
        (home.join(".bashrc"), MINIMAL_BASHRC),
        (fish_dir.join("config.fish"), MINIMAL_FISH),
        (nu_dir.join("config.nu"), MINIMAL_NU),
        (nu_dir.join("env.nu"), MINIMAL_NU_ENV),
    ] {
        if !path.exists() {
            std::fs::write(path, body).map_err(io)?;
        }
    }
    Ok(())
}

/// `.profile.incog` is sourced by bash, zsh and fish, so it only uses syntax all
/// three accept: `export NAME='value'`, `test`, `&&` and `source`.
fn profile_marker(session: &str, indicator: &str) -> String {
    let mut marker = String::from("# Managed by incog — session identity\n");
    marker.push_str("export INCOG_SANDBOX=1\n");
    marker.push_str(&format!("export INCOG_SESSION={}\n", quote(session)));
    marker.push_str(&format!("export INCOG_INDICATOR={}\n", quote(indicator)));
    if session == "profile" {
        marker.push_str(&format!("export INCOG_PROFILE={}\n", quote(indicator)));
        marker.push_str(&format!("export INCOG_IDENTITY={}\n", quote(indicator)));
    }
    // The host's prompt for bash and fish (Starship), then the session badge.
    for (var, file) in [
        ("BASH_VERSION", "host-theme.bash"),
        ("FISH_VERSION", "host-theme.fish"),
        ("ZSH_VERSION", "prompt.zsh"),
        ("BASH_VERSION", "prompt.bash"),
        ("FISH_VERSION", "prompt.fish"),
    ] {
        marker.push_str(&format!(
            "test -n \"${var}\" && test -f \"$HOME/.incog/{file}\" && source \"$HOME/.incog/{file}\"\n"
        ));
    }
    marker.push_str("true\n");
    marker
}

/// Single-quote for sh and fish. Profile names cannot contain quotes, but be safe:
/// drop characters that would need shell-specific escaping.
fn quote(value: &str) -> String {
    let clean: String = value
        .chars()
        .filter(|c| !c.is_control() && *c != '\'' && *c != '\\')
        .collect();
    format!("'{clean}'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_is_shell_neutral_and_sources_the_right_prompt() {
        let m = profile_marker("profile", "work");
        assert!(m.contains("export INCOG_PROFILE='work'"));
        assert!(!m.contains("[["), "fish cannot parse [[");
        assert!(m.contains("\"$FISH_VERSION\" && test -f \"$HOME/.incog/prompt.fish\""));
        assert_eq!(quote("a'b\\c\x1b"), "'abc'");
    }

    #[test]
    fn posix_and_nushell_prompts_are_written() {
        let dir = tempfile::TempDir::new().unwrap();
        write_prompt_files(dir.path(), "ephemeral", "incognito").unwrap();
        write_minimal_shell_rc(dir.path()).unwrap();
        let sh = std::fs::read_to_string(dir.path().join(POSIX_ENV_FILE)).unwrap();
        assert!(!sh.contains("source "), "dash has no `source`");
        assert!(dir.path().join(".incog/prompt.nu").is_file());
        let nu = std::fs::read_to_string(dir.path().join(".config/nushell/config.nu")).unwrap();
        assert!(nu.contains("source ~/.incog/prompt.nu"));
        assert!(dir.path().join(".config/nushell/env.nu").is_file());
    }

    #[test]
    fn minimal_rc_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".zshrc"), "mine").unwrap();
        write_minimal_shell_rc(dir.path()).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join(".zshrc")).unwrap(),
            "mine"
        );
        assert!(dir.path().join(".bashrc").is_file());
        assert!(dir.path().join(".config/fish/config.fish").is_file());
    }
}
