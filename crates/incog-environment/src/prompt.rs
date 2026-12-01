//! Session prompt markers (`INCOG_*` + `~/.incog/prompt.zsh`) for zsh / p10k.

use std::path::Path;

use crate::EnvError;

const PROMPT_ZSH: &str = include_str!("../../../integrations/zsh/incog-prompt.zsh");

pub fn write_prompt_files(home: &Path, session: &str, indicator: &str) -> Result<(), EnvError> {
    let incog_dir = home.join(".incog");
    std::fs::create_dir_all(&incog_dir).map_err(|e| EnvError::Io(e.to_string()))?;
    std::fs::write(incog_dir.join("prompt.zsh"), PROMPT_ZSH)
        .map_err(|e| EnvError::Io(e.to_string()))?;

    let mut marker = String::from("# Managed by incog — session identity\n");
    marker.push_str("export INCOG_SANDBOX=1\n");
    marker.push_str(&format!(
        "export INCOG_SESSION='{}'\n",
        escape_single(session)
    ));
    marker.push_str(&format!(
        "export INCOG_INDICATOR='{}'\n",
        escape_single(indicator)
    ));
    if session == "profile" {
        marker.push_str("export INCOG_PROFILE='");
        marker.push_str(&escape_single(indicator));
        marker.push_str("'\n");
        marker.push_str("export INCOG_IDENTITY='");
        marker.push_str(&escape_single(indicator));
        marker.push_str("'\n");
    }
    marker.push_str("[[ -f \"$HOME/.incog/prompt.zsh\" ]] && source \"$HOME/.incog/prompt.zsh\"\n");
    std::fs::write(home.join(".profile.incog"), marker).map_err(|e| EnvError::Io(e.to_string()))?;
    Ok(())
}

fn escape_single(value: &str) -> String {
    value.replace('\'', "'\\''")
}
