use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    if let Ok(value) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(value).join("incog");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config/incog");
    }
    PathBuf::from(".config/incog")
}

pub fn profile_config_dir() -> PathBuf {
    config_dir().join("profiles")
}

pub fn data_dir() -> PathBuf {
    if let Ok(value) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(value).join("incog");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/incog");
    }
    PathBuf::from(".local/share/incog")
}

pub fn profile_data_root() -> PathBuf {
    data_dir().join("profiles")
}

pub fn profile_home(name: &str) -> PathBuf {
    profile_data_root().join(sanitize_name(name))
}

pub fn profile_config_path(name: &str) -> PathBuf {
    profile_config_dir().join(format!("{}.toml", sanitize_name(name)))
}

pub fn profile_active_lock(name: &str) -> PathBuf {
    data_dir()
        .join("locks")
        .join(format!("{}.lock", sanitize_name(name)))
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn validate_profile_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("profile name must not be empty".into());
    }
    if trimmed.len() > 64 {
        return Err("profile name must be at most 64 characters".into());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("profile name may only contain letters, numbers, `-`, and `_`".into());
    }
    Ok(())
}

pub fn ensure_profile_dirs() -> std::io::Result<()> {
    use incog_storage::ensure_private_dir;
    ensure_private_dir(&profile_config_dir())?;
    ensure_private_dir(&data_dir())?;
    ensure_private_dir(&profile_data_root())?;
    // Tighten profile homes made by older versions.
    if let Ok(entries) = std::fs::read_dir(profile_data_root()) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                ensure_private_dir(&entry.path())?;
            }
        }
    }
    Ok(())
}
