//! In-process hardening applied inside the sandbox via `incog-exec` (Landlock + seccomp).

use std::path::{Path, PathBuf};

use landlock::{
    path_beneath_rules, ABI, Access, AccessFs, Compatible, Ruleset, RulesetAttr,
    RulesetCreatedAttr,
};

const ENV_LANDLOCK: &str = "INCOG_LANDLOCK";
const ENV_LANDLOCK_RW: &str = "INCOG_LANDLOCK_RW";
const ENV_LANDLOCK_RO: &str = "INCOG_LANDLOCK_RO";
const ENV_SECCOMP: &str = "INCOG_SECCOMP";

/// Called from `incog-exec` immediately before `execvp`.
pub fn apply_from_environment() -> Result<(), String> {
    if std::env::var(ENV_LANDLOCK).as_deref() == Ok("1") {
        let rw = parse_path_list(std::env::var(ENV_LANDLOCK_RW).ok().as_deref());
        let ro = parse_path_list(std::env::var(ENV_LANDLOCK_RO).ok().as_deref());
        if let Err(e) = apply_landlock(&rw, &ro) {
            eprintln!("warning: Landlock not applied ({e}); continuing with bubblewrap isolation");
        }
    }
    if std::env::var(ENV_SECCOMP).as_deref() == Ok("1") {
        apply_seccomp_restricted()?;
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
    let abi = ABI::V5;
    let mut ruleset = Ruleset::default()
        .set_compatibility(landlock::CompatLevel::BestEffort)
        .handle_access(AccessFs::from_all(abi))
        .map_err(|e| format!("landlock ruleset: {e}"))?
        .create()
        .map_err(|e| format!("landlock create: {e}"))?;

    for path in ro_paths {
        if path.exists() {
            ruleset = ruleset
                .add_rules(path_beneath_rules(path, AccessFs::ReadFile | AccessFs::ReadDir))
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

    ruleset
        .restrict_self()
        .map_err(|e| format!("landlock restrict_self: {e}"))?;
    Ok(())
}

fn apply_seccomp_restricted() -> Result<(), String> {
    use libseccomp::{ScmpAction, ScmpFilterContext, ScmpSyscall};

    let mut ctx =
        ScmpFilterContext::new_filter(ScmpAction::Allow).map_err(|e| format!("seccomp: {e}"))?;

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
    ];

    for name in BLOCKED {
        let syscall = ScmpSyscall::from_name(name).map_err(|e| format!("seccomp {name}: {e}"))?;
        ctx.add_rule(ScmpAction::Errno(libc::EPERM), syscall)
            .map_err(|e| format!("seccomp rule {name}: {e}"))?;
    }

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
        let mut rw = vec![home.display().to_string()];
        let mut ro = Vec::new();
        for m in mounts {
            if m.read_only {
                ro.push(m.target.clone());
            } else if !rw.contains(&m.target) {
                rw.push(m.target.clone());
            }
        }
        cmd.arg("--setenv")
            .arg(ENV_LANDLOCK_RW)
            .arg(rw.join(":"));
        if !ro.is_empty() {
            cmd.arg("--setenv")
                .arg(ENV_LANDLOCK_RO)
                .arg(ro.join(":"));
        }
    }
    if enforce_seccomp {
        cmd.arg("--setenv").arg(ENV_SECCOMP).arg("1");
    }
}