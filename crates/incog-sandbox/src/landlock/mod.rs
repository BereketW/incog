//! Landlock supplementary filesystem restrictions (Milestone 5).

use std::path::Path;

const ABI_PATH: &str = "/proc/sys/kernel/landlock/abi_version";

/// Returns the kernel Landlock ABI version when the feature is enabled.
pub fn abi_version() -> Option<u32> {
    std::fs::read_to_string(ABI_PATH)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .filter(|v| *v > 0)
}

pub fn is_available() -> bool {
    abi_version().is_some()
}

/// Returns path to status pseudo-file for diagnostics.
pub fn status_path() -> &'static Path {
    Path::new(ABI_PATH)
}