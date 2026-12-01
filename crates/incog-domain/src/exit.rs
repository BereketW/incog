//! Stable CLI exit codes (NFR-034).

/// Documented process exit codes for the `incog` binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ExitCode {
    /// Success.
    Success = 0,
    /// Unspecified operational failure.
    General = 1,
    /// Invalid arguments or request (e.g. conflicting flags).
    Usage = 2,
    /// Sandbox backend unavailable or execution failed.
    Sandbox = 3,
    /// Policy compilation / validation failure.
    Policy = 4,
    /// Session or profile lifecycle conflict (e.g. profile lock).
    Session = 5,
    /// Configuration, storage, or profile data error.
    Config = 6,
}

impl ExitCode {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}
