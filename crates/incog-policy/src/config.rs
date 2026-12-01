use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct IncogConfig {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub privacy: PrivacyConfig,
    #[serde(default)]
    pub shell: ShellConfig,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ShellConfig {
    /// Incognito zsh sessions load the host Oh My Zsh theme and plugins (read-only),
    /// but never the host `.zshrc` itself. Off by default: incognito starts clean.
    #[serde(default)]
    pub incognito_theme: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeneralConfig {
    #[serde(default = "default_policy_name")]
    pub default_policy: String,
    pub default_shell: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            default_policy: default_policy_name(),
            default_shell: None,
        }
    }
}

fn default_policy_name() -> String {
    "private".into()
}

#[derive(Debug, Clone, Deserialize)]
pub struct PrivacyConfig {
    #[serde(default = "default_true")]
    pub show_ephemeral_disclaimer: bool,
}

fn default_true() -> bool {
    true
}

pub fn config_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(dir).join("incog/config.toml");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config/incog/config.toml");
    }
    PathBuf::from(".config/incog/config.toml")
}

pub fn load_config() -> Result<IncogConfig, String> {
    let path = config_path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(IncogConfig::default()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    toml::from_str(&text).map_err(|e| format!("invalid config {}: {e}", path.display()))
}
impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            show_ephemeral_disclaimer: true,
        }
    }
}
