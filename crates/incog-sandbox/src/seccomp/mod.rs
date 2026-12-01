//! Seccomp-BPF profiles for restricted sessions (Milestone 5).

/// Whether the kernel exposes seccomp (not a full Incog syscall profile).
pub fn kernel_supports_basic_filter() -> bool {
    probe_seccomp_actions()
}

#[cfg(target_arch = "x86_64")]
fn probe_seccomp_actions() -> bool {
    unsafe { libc::prctl(libc::PR_GET_SECCOMP, 0, 0, 0, 0) >= 0 }
}

#[cfg(not(target_arch = "x86_64"))]
fn probe_seccomp_actions() -> bool {
    false
}

pub fn current_mode() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        let mode = unsafe { libc::prctl(libc::PR_GET_SECCOMP, 0, 0, 0, 0) };
        return match mode {
            0 => "disabled",
            1 => "strict",
            2 => "filter",
            _ => "unknown",
        };
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        "unsupported_arch"
    }
}