use std::path::Path;
use std::process::Command;

use serde::Serialize;

use crate::bubblewrap::{bubblewrap_path, bubblewrap_smoke, incog_exec_path};
use crate::landlock;
use crate::seccomp;

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct DoctorReport {
    pub checks: Vec<Check>,
}

impl DoctorReport {
    pub fn run() -> Self {
        let checks = vec![
            check_bubblewrap(),
            check_bwrap_smoke(),
            check_incog_exec(),
            check_unprivileged_userns(),
            check_unshare_mount(),
            check_landlock(),
            check_host_socket_scope(),
            check_network_rules(),
            check_seccomp(),
            check_shells(),
            check_systemd_scope(),
        ];
        Self { checks }
    }

    pub fn has_failures(&self) -> bool {
        self.checks.iter().any(|c| c.status == CheckStatus::Fail)
    }
}

fn on_path(bin: &str) -> Option<std::path::PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|d| d.join(bin))
        .find(|p| p.is_file())
}

/// FR-074: which supported shells are installed.
fn check_shells() -> Check {
    let found: Vec<String> = ["zsh", "bash", "fish", "nu", "dash", "ksh", "mksh"]
        .into_iter()
        .filter_map(|s| on_path(s).map(|p| format!("{s} ({})", p.display())))
        .collect();
    if found.is_empty() {
        Check {
            name: "shells",
            status: CheckStatus::Warn,
            detail: "none of zsh, bash or fish found; pass --shell".into(),
        }
    } else {
        Check {
            name: "shells",
            status: CheckStatus::Ok,
            detail: found.join(", "),
        }
    }
}

/// `[network] mode = "restricted"` needs Landlock network rules (ABI 4).
fn check_network_rules() -> Check {
    let abi = landlock::abi_version().unwrap_or(0);
    Check {
        name: "restricted_network",
        status: if abi >= 4 {
            CheckStatus::Ok
        } else {
            CheckStatus::Warn
        },
        detail: if abi >= 4 {
            "Landlock network rules available (policy mode = \"restricted\")".into()
        } else {
            format!(
                "Landlock ABI {abi} < 4 (Linux 6.7+): restricted-network policies will not start"
            )
        },
    }
}

/// `[limits]` on processes, memory and CPU need a systemd user session.
fn check_systemd_scope() -> Check {
    let bus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
        || std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| Path::new(&d).join("bus").exists());
    let ok = on_path("systemd-run").is_some() && bus;
    Check {
        name: "resource_limits",
        status: if ok {
            CheckStatus::Ok
        } else {
            CheckStatus::Warn
        },
        detail: if ok {
            "systemd user scope available for [limits]".into()
        } else {
            "no systemd user session: [limits] on processes/memory/CPU unavailable (max_open_files still works)".into()
        },
    }
}

fn check_landlock() -> Check {
    match landlock::abi_version() {
        Some(v) => Check {
            name: "landlock",
            status: CheckStatus::Ok,
            detail: format!("Landlock ABI v{v} available (enforced via incog-exec when enabled)"),
        },
        None => Check {
            name: "landlock",
            status: CheckStatus::Warn,
            detail: "Landlock not available; filesystem isolation relies on mount namespaces"
                .into(),
        },
    }
}

/// Landlock ABI 6 scopes abstract unix sockets and signals. Without it, sessions
/// that share the host network (private, standard, ephemeral) can reach host
/// abstract sockets such as a terminal's remote-control socket.
fn check_host_socket_scope() -> Check {
    scope_check(landlock::abi_version())
}

fn scope_check(abi: Option<u32>) -> Check {
    match abi {
        Some(v) if v >= 6 => Check {
            name: "host_socket_isolation",
            status: CheckStatus::Ok,
            detail: "sessions cannot reach host abstract sockets or signal host processes (Landlock scopes)".into(),
        },
        _ => Check {
            name: "host_socket_isolation",
            status: CheckStatus::Warn,
            detail: "kernel lacks Landlock scopes (Linux 6.12+): sessions without their own network \
                     can reach host abstract sockets (e.g. kitty remote control, X11). \
                     Use `--policy restricted` for untrusted code."
                .into(),
        },
    }
}

fn check_seccomp() -> Check {
    if seccomp::kernel_supports_basic_filter() {
        Check {
            name: "seccomp",
            status: CheckStatus::Ok,
            detail: format!(
                "seccomp supported (sandbox mode: {})",
                seccomp::current_mode()
            ),
        }
    } else {
        Check {
            name: "seccomp",
            status: CheckStatus::Warn,
            detail: "seccomp probe inconclusive on this kernel".into(),
        }
    }
}

fn check_bubblewrap() -> Check {
    let Some(path) = bubblewrap_path() else {
        return Check {
            name: "bubblewrap",
            status: CheckStatus::Fail,
            detail: "bwrap not found in PATH (install bubblewrap)".into(),
        };
    };

    let version = Command::new(&path)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown version".into());

    Check {
        name: "bubblewrap",
        status: CheckStatus::Ok,
        detail: format!("{} at {}", version, path.display()),
    }
}

fn check_bwrap_smoke() -> Check {
    if bubblewrap_path().is_none() {
        return Check {
            name: "bwrap_runtime",
            status: CheckStatus::Fail,
            detail: "skipped (bwrap missing)".into(),
        };
    }
    match bubblewrap_smoke() {
        Ok(()) => Check {
            name: "bwrap_runtime",
            status: CheckStatus::Ok,
            detail: "bubblewrap can create a sandbox".into(),
        },
        Err(detail) => Check {
            name: "bwrap_runtime",
            status: CheckStatus::Fail,
            detail,
        },
    }
}

fn check_incog_exec() -> Check {
    match incog_exec_path() {
        Some(path) => Check {
            name: "incog_exec",
            status: CheckStatus::Ok,
            detail: format!("no_new_privs helper at {}", path.display()),
        },
        None => Check {
            name: "incog_exec",
            status: CheckStatus::Fail,
            detail:
                "incog-exec not found (build with `cargo build -p incog-sandbox --bin incog-exec`)"
                    .into(),
        },
    }
}

fn check_unprivileged_userns() -> Check {
    let sysctl = Path::new("/proc/sys/kernel/unprivileged_userns_clone");
    if sysctl.exists() {
        let value = std::fs::read_to_string(sysctl).unwrap_or_default();
        let enabled = value.trim() == "1";
        return Check {
            name: "user_namespaces",
            status: if enabled {
                CheckStatus::Ok
            } else {
                CheckStatus::Warn
            },
            detail: if enabled {
                "unprivileged user namespaces enabled".into()
            } else {
                format!("unprivileged_userns_clone={value}; sandbox may use weaker isolation")
            },
        };
    }

    if bwrap_probe(&["--unshare-user"]) {
        Check {
            name: "user_namespaces",
            status: CheckStatus::Ok,
            detail: "user namespaces work (checked with bubblewrap)".into(),
        }
    } else if unshare_probe(&["-Ur", "id"]) {
        Check {
            name: "user_namespaces",
            status: CheckStatus::Ok,
            detail: "user namespaces work (probe via unshare)".into(),
        }
    } else {
        Check {
            name: "user_namespaces",
            status: CheckStatus::Warn,
            detail: "could not verify user namespace support".into(),
        }
    }
}

fn check_unshare_mount() -> Check {
    // Bubblewrap always uses a mount namespace, and it is what sessions run
    // under. Plain `unshare` is refused by AppArmor on Ubuntu 24.04+ even
    // where bubblewrap is allowed, so it is only the fallback.
    if bwrap_probe(&["--unshare-user-try"]) {
        Check {
            name: "mount_namespaces",
            status: CheckStatus::Ok,
            detail: "mount namespaces work (checked with bubblewrap)".into(),
        }
    } else if unshare_probe(&["-Ur", "-m", "true"]) {
        Check {
            name: "mount_namespaces",
            status: CheckStatus::Ok,
            detail: "mount namespaces available".into(),
        }
    } else {
        Check {
            name: "mount_namespaces",
            status: CheckStatus::Warn,
            detail: "unshare mount probe inconclusive; bubblewrap may still work".into(),
        }
    }
}

/// Runs `true` under bubblewrap with `args` and a read-only root.
fn bwrap_probe(args: &[&str]) -> bool {
    let Some(bwrap) = bubblewrap_path() else {
        return false;
    };
    let Some(truth) = ["/usr/bin/true", "/bin/true"]
        .into_iter()
        .find(|p| Path::new(p).exists())
    else {
        return false;
    };
    Command::new(bwrap)
        .args(args)
        .args(["--ro-bind", "/", "/", truth])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn unshare_probe(args: &[&str]) -> bool {
    Command::new("unshare")
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod scope_tests {
    use super::*;

    #[test]
    fn scope_check_warns_below_abi_6() {
        assert!(scope_check(Some(8)).status == CheckStatus::Ok);
        assert!(scope_check(Some(5)).status == CheckStatus::Warn);
        assert!(scope_check(None).status == CheckStatus::Warn);
    }
}
