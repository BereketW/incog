use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct IncogConfig {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub privacy: PrivacyConfig,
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

#[derive(Debug, Clone, Deserialize, Default)]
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

pub fn load_config() -> IncogConfig {
    let path = config_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return IncogConfig::default();
    };
    toml::from_str(&text).unwrap_or_default()
}