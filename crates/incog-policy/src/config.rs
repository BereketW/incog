use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct IncogConfig {
    /// File format version (NFR-033); absent means 1.
    #[serde(default)]
    pub version: Option<u32>,
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub privacy: PrivacyConfig,
    #[serde(default)]
    pub shell: ShellConfig,
    #[serde(default)]
    pub defaults: DefaultsConfig,
}

/// `[defaults]`: settings applied to every session. Only values Incog
/// implements are accepted, so a typo or an unsupported mode is an error
/// rather than a silent no-op.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct DefaultsConfig {
    /// `"host"` (policy decides) or `"disabled"` (no network in any session).
    #[serde(default)]
    pub network: DefaultNetwork,
    /// Shell history is always per session or per profile.
    #[serde(default)]
    pub history: HistoryMode,
    /// Host environment is always filtered through an allowlist.
    #[serde(default)]
    pub environment: EnvironmentMode,
}

#[derive(Debug, Clone, Copy, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DefaultNetwork {
    #[default]
    Host,
    Disabled,
}

#[derive(Debug, Clone, Copy, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HistoryMode {
    #[default]
    Isolated,
}

#[derive(Debug, Clone, Copy, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentMode {
    #[default]
    Allowlist,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShellConfig {
    /// zsh sessions (incognito and profiles) load the host Oh My Zsh theme and
    /// plugins, read-only, but never the host `.zshrc` or `custom/*.zsh`. On by
    /// default; `false` gives a plain prompt. Called `incognito_theme` before
    /// 0.1.12, which is still read.
    #[serde(default = "default_true", alias = "incognito_theme")]
    pub host_theme: bool,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self { host_theme: true }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeneralConfig {
    #[serde(default = "default_policy_name")]
    pub default_policy: String,
    pub default_shell: Option<String>,
    /// Remove an incognito session's temporary home when it ends. `false` keeps
    /// it for debugging; Incog prints where it is.
    #[serde(default = "default_true")]
    pub cleanup_on_exit: bool,
    /// Incognito sessions close this long after they start (`"8h"`).
    #[serde(default)]
    pub max_session_age: Option<String>,
    /// Incognito sessions close after this long without terminal input (`"30m"`).
    #[serde(default)]
    pub idle_timeout: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            default_policy: default_policy_name(),
            default_shell: None,
            cleanup_on_exit: true,
            max_session_age: None,
            idle_timeout: None,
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
    /// Keep incognito sessions in `incog sessions --all` after they end (FR-033 opt-in).
    #[serde(default)]
    pub persist_ephemeral_metadata: bool,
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
    let config: IncogConfig =
        toml::from_str(&text).map_err(|e| format!("invalid config {}: {e}", path.display()))?;
    incog_domain::format::check_format_version(
        &format!("config {}", path.display()),
        config.version,
    )?;
    let invalid = |e: String| format!("invalid config {}: {e}", path.display());
    if let Some(v) = &config.general.max_session_age {
        incog_domain::sandbox::parse_duration_secs(v).map_err(invalid)?;
    }
    if let Some(v) = &config.general.idle_timeout {
        incog_domain::sandbox::parse_idle_timeout_secs(v).map_err(invalid)?;
    }
    Ok(config)
}
impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            show_ephemeral_disclaimer: true,
            persist_ephemeral_metadata: false,
        }
    }
}
