//! In-process hardening applied inside the sandbox via `incog-exec` (Landlock + seccomp).

use std::path::{Path, PathBuf};

use landlock::{
    path_beneath_rules, Access, AccessFs, Compatible, Ruleset, RulesetAttr, RulesetCreatedAttr, ABI,
};

const ENV_LANDLOCK: &str = "INCOG_LANDLOCK";
const ENV_LANDLOCK_RW: &str = "INCOG_LANDLOCK_RW";
const ENV_LANDLOCK_RO: &str = "INCOG_LANDLOCK_RO";
const ENV_SECCOMP: &str = "INCOG_SECCOMP";
/// Set when the sandbox shares the host terminal session (no `--new-session`).
pub const ENV_TTY_GUARD: &str = "INCOG_TTY_GUARD";
/// Set for every sandbox: Landlock scopes for abstract unix sockets and signals.
pub const ENV_SCOPE: &str = "INCOG_SCOPE";
/// Restricted network: comma-separated TCP ports the session may connect to.
pub const ENV_NET_TCP_PORTS: &str = "INCOG_NET_TCP_PORTS";
/// Host allow-list: the proxy socket inside the sandbox; `incog-exec` starts
/// the loopback forwarder to it.
pub const ENV_NET_PROXY: &str = "INCOG_NET_PROXY";

/// Called from `incog-exec` immediately before `execvp`.
pub fn apply_from_environment() -> Result<(), String> {
    // Never best-effort: without it a shared tty allows keystroke injection.
    if std::env::var(ENV_TTY_GUARD).as_deref() == Ok("1") {
        apply_tty_guard().map_err(|e| format!("terminal injection guard: {e}"))?;
    }
    if std::env::var(ENV_SCOPE).as_deref() == Ok("1") {
        apply_scope()?;
    }
    // Always required: a policy that asks for a restricted network must not
    // silently get the full one.
    if let Ok(list) = std::env::var(ENV_NET_TCP_PORTS) {
        let ports = parse_ports(&list)?;
        apply_network_restriction(&ports).map_err(|e| format!("restricted network: {e}"))?;
    }
    if std::env::var(ENV_LANDLOCK).as_deref() == Ok("1") {
        let rw = parse_path_list(std::env::var(ENV_LANDLOCK_RW).ok().as_deref());
        let ro = parse_path_list(std::env::var(ENV_LANDLOCK_RO).ok().as_deref());
        if let Err(e) = apply_landlock(&rw, &ro) {
            if std::env::var("INCOG_LANDLOCK_REQUIRED").as_deref() == Ok("1") {
                return Err(e);
            }
            eprintln!("warning: Landlock not applied ({e}); continuing with bubblewrap isolation");
        }
    }
    if std::env::var(ENV_SECCOMP).as_deref() == Ok("1") {
        if let Err(e) = apply_seccomp_restricted() {
            if std::env::var("INCOG_SECCOMP_REQUIRED").as_deref() == Ok("1") {
                return Err(e);
            }
            eprintln!("warning: seccomp not applied: {e}");
        }
    }
    Ok(())
}

/// Without network isolation the sandbox shares the host's abstract unix socket
/// namespace: it could connect to e.g. a terminal's remote-control socket
/// (kitty `@kitty-PID`) or Xwayland and type into host windows. Landlock ABI 6+
/// (Linux 6.12) scopes both abstract sockets and signals to the sandbox.
/// Older kernels: best effort, the rest of the sandbox still applies.
fn apply_scope() -> Result<(), String> {
    use landlock::{CompatLevel, Compatible, RulesetStatus, Scope};
    let status = Ruleset::default()
        .set_compatibility(CompatLevel::BestEffort)
        .scope(Scope::AbstractUnixSocket | Scope::Signal)
        .and_then(|r| r.create())
        .and_then(|r| r.restrict_self())
        .map_err(|e| format!("landlock scope: {e}"))?;
    if status.ruleset == RulesetStatus::NotEnforced
        && std::env::var("INCOG_SCOPE_REQUIRED").as_deref() == Ok("1")
    {
        return Err("kernel lacks Landlock scopes (Linux 6.12+ needed)".into());
    }
    Ok(())
}

fn parse_ports(list: &str) -> Result<Vec<u16>, String> {
    list.split(',')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            p.trim()
                .parse::<u16>()
                .map_err(|_| format!("bad port {p:?}"))
        })
        .collect()
}

/// Landlock ABI 4 (Linux 6.7): TCP `connect` only to `ports`, no TCP `bind`.
/// UDP (so DNS) and unix sockets are not covered by Landlock.
fn apply_network_restriction(ports: &[u16]) -> Result<(), String> {
    use landlock::{AccessNet, CompatLevel, Compatible, NetPort, RulesetStatus};
    let abi = crate::landlock::abi_version().unwrap_or(0);
    if abi < 4 {
        return Err(format!(
            "needs Landlock ABI 4 (Linux 6.7+); this kernel has {abi}"
        ));
    }
    let mut ruleset = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessNet::BindTcp | AccessNet::ConnectTcp)
        .map_err(|e| e.to_string())?
        .create()
        .map_err(|e| e.to_string())?;
    for port in ports {
        ruleset = ruleset
            .add_rule(NetPort::new(*port, AccessNet::ConnectTcp))
            .map_err(|e| e.to_string())?;
    }
    let status = ruleset.restrict_self().map_err(|e| e.to_string())?;
    if status.ruleset != RulesetStatus::FullyEnforced {
        return Err(format!("not enforced ({:?})", status.ruleset));
    }
    Ok(())
}

fn parse_path_list(raw: Option<&str>) -> Vec<PathBuf> {
    raw.map(|s| {
        s.split(':')
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .collect()
    })
    .unwrap_or_default()
}

fn apply_landlock(rw_paths: &[PathBuf], ro_paths: &[PathBuf]) -> Result<(), String> {
    if !crate::landlock::is_available() {
        return Err("landlock enforcement requested but kernel ABI unavailable".into());
    }
    let abi = ABI::from(crate::landlock::abi_version().ok_or("Landlock unavailable")? as i32);
    let mut ruleset = Ruleset::default()
        .set_compatibility(landlock::CompatLevel::BestEffort)
        .handle_access(AccessFs::from_all(abi))
        .map_err(|e| format!("landlock ruleset: {e}"))?
        .create()
        .map_err(|e| format!("landlock create: {e}"))?;

    for path in ro_paths {
        if path.exists() {
            ruleset = ruleset
                .add_rules(path_beneath_rules(
                    path,
                    AccessFs::ReadFile | AccessFs::ReadDir | AccessFs::Execute,
                ))
                .map_err(|e| format!("landlock ro {}: {e}", path.display()))?;
        }
    }
    for path in rw_paths {
        if path.exists() {
            ruleset = ruleset
                .add_rules(path_beneath_rules(path, AccessFs::from_all(abi)))
                .map_err(|e| format!("landlock rw {}: {e}", path.display()))?;
        }
    }

    let status = ruleset
        .restrict_self()
        .map_err(|e| format!("landlock restrict_self: {e}"))?;
    if status.ruleset != landlock::RulesetStatus::FullyEnforced {
        return Err(format!(
            "Landlock restrictions incomplete: {:?}",
            status.ruleset
        ));
    }
    Ok(())
}

fn apply_seccomp_restricted() -> Result<(), String> {
    use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

    let mut ctx =
        ScmpFilterContext::new_filter(ScmpAction::Allow).map_err(|e| format!("seccomp: {e}"))?;

    ctx.set_act_badarch(ScmpAction::KillProcess)
        .map_err(|e| format!("seccomp arch: {e}"))?;
    ctx.add_arch(libseccomp::ScmpArch::Native)
        .map_err(|e| format!("seccomp native arch: {e}"))?;
    const BLOCKED: &[&str] = &[
        "mount",
        "umount2",
        "pivot_root",
        "unshare",
        "setns",
        "ptrace",
        "kexec_load",
        "init_module",
        "finit_module",
        "delete_module",
        "process_vm_writev",
        "lookup_dcookie",
        "open_by_handle_at",
        "name_to_handle_at",
        "keyctl",
        "add_key",
        "request_key",
        "bpf",
        "userfaultfd",
        "perf_event_open",
        "process_vm_readv",
        // io_uring: a large kernel attack surface most sandboxes close
        // (Docker's default profile, ChromeOS, Android).
        "io_uring_setup",
        "io_uring_enter",
        "io_uring_register",
    ];
    // The newer mount API. Useless without mount privileges, blocked like
    // `mount`; skipped where the installed libseccomp does not know them.
    const BLOCKED_IF_KNOWN: &[&str] = &[
        "fsopen",
        "fsconfig",
        "fsmount",
        "fspick",
        "move_mount",
        "open_tree",
        "mount_setattr",
    ];

    for name in BLOCKED {
        let syscall = ScmpSyscall::from_name(name).map_err(|e| format!("seccomp {name}: {e}"))?;
        ctx.add_rule(ScmpAction::Errno(libc::EPERM), syscall)
            .map_err(|e| format!("seccomp rule {name}: {e}"))?;
    }
    for name in BLOCKED_IF_KNOWN {
        if let Ok(syscall) = ScmpSyscall::from_name(name) {
            ctx.add_rule(ScmpAction::Errno(libc::EPERM), syscall)
                .map_err(|e| format!("seccomp rule {name}: {e}"))?;
        }
    }
    add_namespace_rules(&mut ctx)?;

    add_tty_injection_rules(&mut ctx)?;
    ctx.load().map_err(|e| format!("seccomp load: {e}"))?;
    Ok(())
}

/// No new namespaces. Blocking `unshare` alone is not enough: `clone` with
/// `CLONE_NEW*` flags creates them too, and a nested user namespace hands the
/// process capabilities over its own network and mount namespaces, which
/// reaches kernel code (nftables, for one) behind many privilege escalations.
/// `clone3` passes its flags in memory that seccomp cannot read, so it fails
/// with `ENOSYS` and C libraries fall back to `clone` (as under Docker).
fn add_namespace_rules(ctx: &mut libseccomp::ScmpFilterContext) -> Result<(), String> {
    use libseccomp::{ScmpAction, ScmpArgCompare, ScmpCompareOp, ScmpSyscall};

    let clone = ScmpSyscall::from_name("clone").map_err(|e| format!("seccomp clone: {e}"))?;
    for flag in NAMESPACE_FLAGS {
        ctx.add_rule_conditional(
            ScmpAction::Errno(libc::EPERM),
            clone,
            &[ScmpArgCompare::new(
                0,
                ScmpCompareOp::MaskedEqual(flag),
                flag,
            )],
        )
        .map_err(|e| format!("seccomp clone rule: {e}"))?;
    }
    if let Ok(clone3) = ScmpSyscall::from_name("clone3") {
        ctx.add_rule(ScmpAction::Errno(libc::ENOSYS), clone3)
            .map_err(|e| format!("seccomp clone3: {e}"))?;
    }
    Ok(())
}

const NAMESPACE_FLAGS: [u64; 7] = [
    libc::CLONE_NEWUSER as u64,
    libc::CLONE_NEWNS as u64,
    libc::CLONE_NEWNET as u64,
    libc::CLONE_NEWPID as u64,
    libc::CLONE_NEWIPC as u64,
    libc::CLONE_NEWUTS as u64,
    libc::CLONE_NEWCGROUP as u64,
];

/// Deny terminal input injection (`TIOCSTI`) and console control (`TIOCLINUX`).
///
/// The kernel truncates the ioctl request to 32 bits, so compare only the low
/// 32 bits; otherwise setting high bits in the register would bypass the rule.
// `as u64` is a no-op on glibc (`c_ulong`) but needed where ioctl constants are `c_int` (musl).
#[allow(clippy::unnecessary_cast)]
fn add_tty_injection_rules(ctx: &mut libseccomp::ScmpFilterContext) -> Result<(), String> {
    use libseccomp::{ScmpAction, ScmpArgCompare, ScmpCompareOp, ScmpSyscall};

    let ioctl = ScmpSyscall::from_name("ioctl").map_err(|e| format!("seccomp ioctl: {e}"))?;
    for (name, request) in [("TIOCSTI", libc::TIOCSTI), ("TIOCLINUX", libc::TIOCLINUX)] {
        ctx.add_rule_conditional(
            ScmpAction::Errno(libc::EPERM),
            ioctl,
            &[ScmpArgCompare::new(
                1,
                ScmpCompareOp::MaskedEqual(0xffff_ffff),
                request as u64,
            )],
        )
        .map_err(|e| format!("seccomp {name}: {e}"))?;
    }
    Ok(())
}

/// Mandatory filter for interactive sessions that share the host terminal.
///
/// Sessions launched without `bwrap --new-session` keep job control, so the
/// sandbox must not be able to push keystrokes into the host shell's tty.
fn apply_tty_guard() -> Result<(), String> {
    use libseccomp::{ScmpAction, ScmpFilterContext};

    let mut ctx =
        ScmpFilterContext::new_filter(ScmpAction::Allow).map_err(|e| format!("seccomp: {e}"))?;
    add_tty_injection_rules(&mut ctx)?;
    ctx.load().map_err(|e| format!("seccomp load: {e}"))?;
    Ok(())
}

/// Build env vars for bubblewrap when hardening is enabled.
pub fn push_harden_env(
    cmd: &mut std::process::Command,
    home: &Path,
    mounts: &[incog_domain::sandbox::MountSpec],
    enforce_landlock: bool,
    enforce_seccomp: bool,
) {
    if enforce_landlock {
        cmd.arg("--setenv").arg(ENV_LANDLOCK).arg("1");
        let mut rw = vec![home.display().to_string(), "/tmp".into(), "/dev".into()];
        let mut ro: Vec<String> = vec!["/proc".into()];
        for m in mounts {
            if m.read_only {
                ro.push(m.target.clone());
            } else if !rw.contains(&m.target) {
                rw.push(m.target.clone());
            }
        }
        cmd.arg("--setenv").arg(ENV_LANDLOCK_RW).arg(rw.join(":"));
        if !ro.is_empty() {
            cmd.arg("--setenv").arg(ENV_LANDLOCK_RO).arg(ro.join(":"));
        }
    }
    if enforce_seccomp {
        cmd.arg("--setenv").arg(ENV_SECCOMP).arg("1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_landlock_is_fatal_only_when_required() {
        const CHILD: &str = "INCOG_TEST_LANDLOCK_FAILURE_CHILD";
        if std::env::var_os(CHILD).is_some() {
            use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};
            let mut filter = ScmpFilterContext::new_filter(ScmpAction::Allow).unwrap();
            filter
                .add_rule(
                    ScmpAction::Errno(libc::ENOSYS),
                    ScmpSyscall::from_name("landlock_create_ruleset").unwrap(),
                )
                .unwrap();
            filter.load().unwrap();
            std::env::set_var("INCOG_LANDLOCK", "1");
            std::env::set_var("INCOG_LANDLOCK_REQUIRED", "1");
            assert!(apply_from_environment().is_err());
            std::env::set_var("INCOG_LANDLOCK_REQUIRED", "0");
            assert!(apply_from_environment().is_ok());
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "harden::tests::unavailable_landlock_is_fatal_only_when_required",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    #[allow(clippy::unnecessary_cast)] // see add_tty_injection_rules
    fn tty_guard_blocks_injection_including_high_bit_requests() {
        const CHILD: &str = "INCOG_TEST_TTY_GUARD_CHILD";
        if std::env::var_os(CHILD).is_some() {
            std::env::set_var(ENV_TTY_GUARD, "1");
            apply_from_environment().unwrap();
            let high_bits = (libc::TIOCSTI as u64) | 0xdead_0000_0000_0000;
            for request in [libc::TIOCSTI as u64, libc::TIOCLINUX as u64, high_bits] {
                // Invalid fd: EBADF unless the filter matched first.
                let ret = unsafe { libc::syscall(libc::SYS_ioctl, -1, request, 0) };
                assert_eq!(ret, -1);
                assert_eq!(
                    std::io::Error::last_os_error().raw_os_error(),
                    Some(libc::EPERM),
                    "request {request:#x} was not filtered"
                );
            }
            // Ordinary terminal ioctls stay allowed (job control needs them).
            assert_eq!(unsafe { libc::ioctl(-1, libc::TIOCGPGRP, 0) }, -1);
            assert_eq!(
                std::io::Error::last_os_error().raw_os_error(),
                Some(libc::EBADF)
            );
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "harden::tests::tty_guard_blocks_injection_including_high_bit_requests",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn seccomp_denies_privileged_calls_and_terminal_injection() {
        const CHILD: &str = "INCOG_TEST_SECCOMP_CHILD";
        if std::env::var_os(CHILD).is_some() {
            apply_seccomp_restricted().unwrap();
            for syscall in [libc::SYS_bpf, libc::SYS_keyctl, libc::SYS_process_vm_readv] {
                assert_eq!(unsafe { libc::syscall(syscall, 0, 0, 0, 0, 0, 0) }, -1);
                assert_eq!(
                    std::io::Error::last_os_error().raw_os_error(),
                    Some(libc::EPERM)
                );
            }
            // With an invalid fd this would be EBADF unless the ioctl filter matched.
            assert_eq!(unsafe { libc::ioctl(-1, libc::TIOCSTI, 0) }, -1);
            assert_eq!(
                std::io::Error::last_os_error().raw_os_error(),
                Some(libc::EPERM)
            );
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "harden::tests::seccomp_denies_privileged_calls_and_terminal_injection",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
