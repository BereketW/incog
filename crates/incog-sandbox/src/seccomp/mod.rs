//! Probe filter installation in a subprocess, never restrict the caller.
pub fn kernel_supports_basic_filter() -> bool {
    crate::bubblewrap::incog_exec_path().is_some_and(|helper| {
        std::process::Command::new(helper)
            .arg("--probe-seccomp")
            .env_clear()
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}
pub fn trial_filter() -> bool {
    libseccomp::ScmpFilterContext::new_filter(libseccomp::ScmpAction::Allow)
        .and_then(|ctx| ctx.load())
        .is_ok()
}
pub fn current_mode() -> &'static str {
    match unsafe { libc::prctl(libc::PR_GET_SECCOMP, 0, 0, 0, 0) } {
        0 => "disabled",
        1 => "strict",
        2 => "filter",
        _ => "unknown",
    }
}
