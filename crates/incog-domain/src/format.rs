//! Versions of the public file formats (NFR-033): `config.toml`, profile and
//! policy files carry `version = N`. A file without it is version 1.

/// The newest format this build reads.
pub const FORMAT_VERSION: u32 = 1;

/// Rejects files written for a newer Incog instead of half-reading them.
pub fn check_format_version(kind: &str, version: Option<u32>) -> Result<(), String> {
    match version.unwrap_or(1) {
        0 => Err(format!("{kind}: `version` must be 1 or higher")),
        v if v > FORMAT_VERSION => Err(format!(
            "{kind} uses format version {v}, but this Incog reads up to {FORMAT_VERSION}; upgrade Incog"
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(check_format_version("config", None).is_ok());
        assert!(check_format_version("config", Some(1)).is_ok());
        assert!(check_format_version("config", Some(0)).is_err());
        let err = check_format_version("policy x", Some(2)).unwrap_err();
        assert!(err.contains("upgrade Incog"), "{err}");
    }
}
