//! Credential resolver: never auto-copy host credentials into profiles (FR-039, FR-044).

mod refs;

pub use refs::{
    add_command_reference, add_reference, import_file_to_profile, list_import_block_reason,
    mounts_for_references, resolve_command_references, validate_references, CredentialError,
};
