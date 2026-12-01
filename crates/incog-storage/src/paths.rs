use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    if let Ok(value) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(value).join("incog");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/incog");
    }
    PathBuf::from(".local/share/incog")
}
