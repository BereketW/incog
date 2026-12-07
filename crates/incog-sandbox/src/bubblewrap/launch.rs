use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tracing::debug;

use crate::env_filter::{apply_sandbox_env, SandboxEnvOptions};
use crate::error::SandboxError;
use crate::traits::{CommandSpec, PreparedSandbox};

pub fn incog_exec_path() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("INCOG_EXEC") {
        let path = PathBuf::from(path);
        if path.is_executable() {
            return Some(path);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            let sibling = exe.parent()?.join("incog-exec");
            if sibling.is_executable() {
                Some(sibling)
            } else {
                which_incog_exec_via_path()
            }
        })
        .or_else(which_incog_exec_via_path)
}

fn which_incog_exec_via_path() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("incog-exec");
        if candidate.is_executable() {
            return Some(candidate);
        }
    }
    None
}

const BWRAP_SMOKE_HINT: &str = "Unprivileged user namespaces may be disabled. On many systems: \
    `sudo sysctl -w kernel.unprivileged_userns_clone=1` (persist in sysctl.d) or use a \
    setuid-capable bubblewrap package. See https://github.com/containers/bubblewrap/blob/main/INSTALL.md";

/// Same read-only host roots as a `private` sandbox launch (`push_base_args`).
fn append_open_policy_ro_binds(cmd: &mut Command) {
    ro_bind_if_exists(cmd, "/usr");
    ro_bind_if_exists(cmd, "/bin");
    ro_bind_if_exists(cmd, "/sbin");
    ro_bind_if_exists(cmd, "/lib");
    ro_bind_if_exists(cmd, "/lib64");
    ro_bind_if_exists(cmd, "/etc");
    // NixOS keeps programs in the store, reached through these links.
    ro_bind_if_exists(cmd, "/nix/store");
    ro_bind_if_exists(cmd, "/nix/var/nix/profiles");
    ro_bind_if_exists(cmd, "/run/current-system");
    bind_dynamic_linker_deps(cmd);
}

/// Host DNS often lives under `/run` (e.g. systemd-resolved stub at `127.0.0.53`) while
/// `/etc` alone is bind-mounted; without this, name resolution fails inside the sandbox.
const DNS_RUNTIME_DIRS: [&str; 4] = [
    "/run/systemd/resolve",
    "/var/run/systemd/resolve",
    "/run/NetworkManager",
    "/run/resolvconf",
];

/// Name-resolution files a default-deny policy needs once it has network
/// (FR-084). Binding the path follows the `/etc/resolv.conf` symlink, so the
/// sandbox sees the resolver config at the usual place.
const DNS_ETC_FILES: [&str; 4] = [
    "/etc/resolv.conf",
    "/etc/hosts",
    "/etc/host.conf",
    "/etc/gai.conf",
];

fn append_host_dns_binds(cmd: &mut Command) {
    for path in DNS_RUNTIME_DIRS {
        ro_bind_if_exists(cmd, path);
    }
}

/// Paths the DNS binds expose, for the Landlock read-only list.
fn dns_paths(default_deny: bool) -> impl Iterator<Item = &'static str> {
    let etc: &'static [&'static str] = if default_deny { &DNS_ETC_FILES } else { &[] };
    DNS_RUNTIME_DIRS
        .into_iter()
        .chain(etc.iter().copied())
        .filter(|p| Path::new(p).exists())
}

/// Runs a minimal sandboxed `true`. Mirrors namespace flags and binds for `private` policy.
pub fn bubblewrap_smoke() -> Result<(), String> {
    let bwrap = bubblewrap_path().ok_or_else(|| "bwrap not found".to_string())?;
    let true_bin = if Path::new("/usr/bin/true").is_executable() {
        "/usr/bin/true"
    } else if Path::new("/bin/true").is_executable() {
        "/bin/true"
    } else {
        return Err("no `true` binary found for smoke test".into());
    };

    let mut cmd = Command::new(&bwrap);
    cmd.arg("--unshare-user-try")
        .arg("--unshare-pid")
        .arg("--unshare-ipc")
        .arg("--die-with-parent")
        .arg("--new-session")
        .arg("--proc")
        .arg("/proc")
        .arg("--dev")
        .arg("/dev")
        .arg("--tmpfs")
        .arg("/tmp");
    append_open_policy_ro_binds(&mut cmd);
    if let Some(cwd) = incog_domain::sandbox::shareable_launch_dir() {
        cmd.arg("--bind").arg(&cwd).arg(&cwd);
    }
    cmd.arg("--").arg(true_bin);

    let output = cmd
        .output()
        .map_err(|e| format!("failed to run bwrap: {e}"))?;

    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        Err(format!(
            "bubblewrap exited with {}; {BWRAP_SMOKE_HINT}",
            output.status
        ))
    } else {
        Err(format!("{stderr}. {BWRAP_SMOKE_HINT}"))
    }
}

pub fn bubblewrap_path() -> Option<PathBuf> {
    if let Ok(path) = which_bwrap_via_env_path() {
        return Some(path);
    }
    for candidate in ["/usr/bin/bwrap", "/bin/bwrap"] {
        if Path::new(candidate).is_executable() {
            return Some(PathBuf::from(candidate));
        }
    }
    None
}

fn which_bwrap_via_env_path() -> Result<PathBuf, ()> {
    let path = std::env::var_os("PATH").ok_or(())?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("bwrap");
        if candidate.is_executable() {
            return Ok(candidate);
        }
    }
    Err(())
}

trait IsExecutable {
    fn is_executable(&self) -> bool;
}

impl IsExecutable for Path {
    fn is_executable(&self) -> bool {
        self.is_file() && nix_access_ok(self)
    }
}

#[cfg(unix)]
fn nix_access_ok(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|m| m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn nix_access_ok(path: &Path) -> bool {
    path.is_file()
}

pub fn run_interactive(
    prepared: &PreparedSandbox,
    command: &CommandSpec,
) -> Result<(u32, i32), SandboxError> {
    let bwrap = bubblewrap_path().ok_or_else(|| {
        SandboxError::BackendUnavailable("bubblewrap (`bwrap`) not installed".into())
    })?;

    let needs_exec_helper = prepared.no_new_privileges
        || prepared.enforce_landlock
        || prepared.enforce_seccomp
        || prepared.allowed_tcp_ports.is_some()
        || prepared.net_proxy.is_some();
    // `incog run -- vim` from a terminal needs job control too, not only shells.
    let interactive_tty = std::io::stdin().is_terminal();
    let share_tty = shares_host_tty(interactive_tty, needs_exec_helper);

    // Host allow-list: the proxy runs here, outside the sandbox, for as long
    // as the session does.
    let net_proxy = match &prepared.net_proxy {
        Some(rules) => Some(
            crate::netproxy::NetProxy::start(rules.clone(), None)
                .map_err(|e| SandboxError::InitializationFailed(format!("network proxy: {e}")))?,
        ),
        None => None,
    };

    let mut cmd = bwrap_command(&bwrap, &prepared.limits)?;
    apply_open_file_limit(&mut cmd, prepared.limits.max_open_files);
    push_base_args(&mut cmd, prepared, !share_tty);

    let home = prepared.home.display().to_string();
    let home_path = prepared.home.as_path();
    let (under_home, other): (Vec<_>, Vec<_>) = prepared
        .mounts
        .iter()
        .partition(|m| Path::new(&m.target).starts_with(home_path));
    apply_mounts(&mut cmd, &other);

    cmd.arg("--bind").arg(&home).arg(&home);
    apply_mounts(&mut cmd, &under_home);
    link_nix_profile(&mut cmd, home_path);

    let start_dir = prepared
        .launch_cwd
        .as_ref()
        .filter(|p| p.is_dir())
        .unwrap_or(&prepared.home);
    ensure_cwd_visible(&mut cmd, start_dir, prepared);
    cmd.arg("--chdir").arg(start_dir);

    apply_sandbox_env(
        &mut cmd,
        SandboxEnvOptions {
            sanitize_host_env: prepared.sanitize_host_env,
        },
    );

    cmd.arg("--setenv").arg("HOME").arg(&home);

    if prepared.allow_ssh_agent {
        forward_ssh_agent(&mut cmd);
    }
    if prepared.allow_gpg_agent {
        forward_gpg_agent(&mut cmd, &prepared.home);
    } else {
        drop_gpg_redirect(&prepared.home);
    }

    if prepared.ephemeral {
        cmd.arg("--setenv").arg("INCOG_SESSION").arg("ephemeral");
        cmd.arg("--setenv").arg("INCOG_INDICATOR").arg("incognito");
        cmd.arg("--setenv").arg("INCOG_SANDBOX").arg("1");
    } else if prepared.persistent_profile {
        if let Some((_, profile)) = prepared
            .extra_env
            .iter()
            .find(|(k, _)| k == "INCOG_PROFILE")
        {
            cmd.arg("--setenv").arg("INCOG_SESSION").arg("profile");
            cmd.arg("--setenv").arg("INCOG_INDICATOR").arg(profile);
            cmd.arg("--setenv").arg("INCOG_SANDBOX").arg("1");
        }
    }

    if prepared.ephemeral {
        apply_ephemeral_privacy_env(&mut cmd, &home);
    } else if prepared.persistent_profile {
        apply_profile_persistent_env(&mut cmd, &home, &command.program);
    }

    if !prepared.ephemeral {
        cmd.arg("--setenv")
            .arg("GIT_CONFIG_GLOBAL")
            .arg(format!("{home}/.gitconfig"));
    }

    if let Some(rules) = &prepared.net_proxy {
        apply_proxy_env(&mut cmd, rules);
    }

    for (key, value) in &prepared.extra_env {
        cmd.arg("--setenv").arg(key).arg(value);
    }

    let sandbox_exec_helper = if needs_exec_helper {
        bind_dynamic_linker_deps(&mut cmd);
        let helper = prepared
            .exec_helper
            .clone()
            .or_else(incog_exec_path)
            .ok_or_else(|| SandboxError::ExecutionFailed("incog-exec helper not found".into()))?;
        let in_sandbox = "/run/incog-exec";
        cmd.arg("--dir").arg("/run");
        cmd.arg("--ro-bind").arg(&helper).arg(in_sandbox);
        if let Some(proxy) = &net_proxy {
            cmd.arg("--bind")
                .arg(proxy.socket_path())
                .arg(crate::netproxy::SANDBOX_SOCKET);
            cmd.arg("--setenv")
                .arg(crate::harden::ENV_NET_PROXY)
                .arg(crate::netproxy::SANDBOX_SOCKET);
        }
        if share_tty {
            cmd.arg("--setenv")
                .arg(crate::harden::ENV_TTY_GUARD)
                .arg("1");
        }
        cmd.arg("--setenv").arg(crate::harden::ENV_SCOPE).arg("1");
        if let Some(ports) = &prepared.allowed_tcp_ports {
            let list: Vec<String> = ports.iter().map(u16::to_string).collect();
            cmd.arg("--setenv")
                .arg(crate::harden::ENV_NET_TCP_PORTS)
                .arg(list.join(","));
        }
        cmd.arg("--setenv")
            .arg("INCOG_LANDLOCK_REQUIRED")
            .arg(if prepared.landlock_required { "1" } else { "0" });
        cmd.arg("--setenv")
            .arg("INCOG_SECCOMP_REQUIRED")
            .arg(if prepared.seccomp_required { "1" } else { "0" });
        let mut harden_mounts = prepared.mounts.clone();
        if net_proxy.is_some() {
            // ssh runs `incog-exec --connect` as its ProxyCommand.
            harden_mounts.push(incog_domain::sandbox::MountSpec {
                host: in_sandbox.into(),
                target: in_sandbox.into(),
                read_only: true,
            });
        }
        if !prepared.network_disabled {
            for path in dns_paths(prepared.filesystem_default_deny) {
                harden_mounts.push(incog_domain::sandbox::MountSpec {
                    host: path.into(),
                    target: path.into(),
                    read_only: true,
                });
            }
        }
        if !prepared.filesystem_default_deny {
            for path in [
                "/usr",
                "/bin",
                "/sbin",
                "/lib",
                "/lib64",
                "/etc",
                "/run/systemd/resolve",
                "/run/NetworkManager",
                "/run/resolvconf",
            ] {
                harden_mounts.push(incog_domain::sandbox::MountSpec {
                    host: path.into(),
                    target: path.into(),
                    read_only: true,
                });
            }
        }
        crate::harden::push_harden_env(
            &mut cmd,
            Path::new(&home),
            &harden_mounts,
            prepared.enforce_landlock,
            prepared.enforce_seccomp,
        );
        Some(in_sandbox.to_string())
    } else {
        None
    };

    let _ssh_config_d = ssh_config_d_copy(prepared).inspect(|copy| {
        cmd.arg("--ro-bind").arg(copy.path()).arg(SSH_CONFIG_D);
    });

    // Last, so deny rules win over every broader bind above.
    apply_masks(&mut cmd, &prepared.masked_paths);

    cmd.arg("--");
    if let Some(helper) = sandbox_exec_helper {
        cmd.arg(&helper);
    }
    cmd.arg(&command.program);
    for arg in &command.args {
        cmd.arg(arg);
    }
    if !command.non_interactive && command.args.is_empty() && std::io::stdout().is_terminal() {
        // Shell was invoked without `-i`; add if it looks like a typical shell path.
        let base = Path::new(&command.program)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if is_known_shell(base) {
            cmd.arg("-i");
        }
    }

    cmd.stdin(Stdio::inherit());
    cmd.stdout(Stdio::inherit());
    cmd.stderr(Stdio::inherit());

    debug!(?bwrap, "spawning bubblewrap sandbox");

    let mut child = cmd
        .spawn()
        .map_err(|e| SandboxError::ExecutionFailed(e.to_string()))?;
    let pid = child.id();
    if let Some(hook) = &prepared.on_spawn {
        if let Err(err) = hook(pid) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SandboxError::ExecutionFailed(format!(
                "cannot track sandbox: {err}"
            )));
        }
    }
    if prepared.session_id.is_some() && prepared.ephemeral {
        let pid_file = prepared.home.join(".incog-supervisor-pid");
        let _ = std::fs::write(pid_file, pid.to_string());
    }
    let watchdog = expiry_watchdog(pid, prepared.max_age, prepared.idle_timeout);
    let status = incog_process::supervise_wait(&mut child)
        .map_err(|e| SandboxError::ExecutionFailed(e.to_string()));
    if let Some(done) = watchdog {
        done.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let status = status?;
    let exit_code = incog_process::exit_code(status);
    if let Some(proxy) = net_proxy {
        report_blocked(&proxy.blocked());
    }
    Ok((pid, exit_code))
}

const SSH_CONFIG_D: &str = "/etc/ssh/ssh_config.d";

/// OpenSSH refuses an `Include`d config file unless root or the user owns it.
/// Inside the sandbox's user namespace root is unmapped, so the host's
/// root-owned `/etc/ssh/ssh_config.d/*.conf` (Ubuntu ships one from systemd)
/// show as `nobody` and every `ssh` exits with "Bad owner or permissions".
/// When the session can see that directory, it gets user-owned copies with
/// the same content. Kept until the session ends.
fn ssh_config_d_copy(prepared: &PreparedSandbox) -> Option<tempfile::TempDir> {
    let target = Path::new(SSH_CONFIG_D);
    let visible = !prepared.filesystem_default_deny
        || prepared
            .mounts
            .iter()
            .any(|m| target.starts_with(&m.target));
    if !visible || prepared.masked_paths.iter().any(|m| target.starts_with(m)) {
        return None;
    }
    let entries: Vec<_> = std::fs::read_dir(target).ok()?.flatten().collect();
    if entries.is_empty() {
        return None;
    }
    let parent = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let dir = tempfile::Builder::new()
        .prefix("incog-ssh-")
        .tempdir_in(parent)
        .ok()?;
    use std::os::unix::fs::PermissionsExt;
    let write = |name: &std::ffi::OsStr, text: &[u8]| {
        let path = dir.path().join(name);
        let _ = std::fs::write(&path, text);
        // ssh also refuses group- or world-writable includes.
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
    };
    if prepared.net_proxy.is_some() {
        // Sorts first, so plain `ssh` (not only git) goes through the proxy.
        write(
            std::ffi::OsStr::new("00-incog-proxy.conf"),
            b"# Written by Incog: this session reaches the network only through its proxy.\n\
              Host *\n    ProxyCommand /run/incog-exec --connect %h %p\n",
        );
    }
    for entry in entries {
        // Follows symlinks; unreadable files are left out, as ssh would fail on them too.
        if let Ok(text) = std::fs::read(entry.path()) {
            write(&entry.file_name(), &text);
        }
    }
    let _ = std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755));
    Some(dir)
}

/// Points HTTP clients (curl, git, npm, pip, cargo, Go, Node with
/// `NODE_USE_ENV_PROXY`) at the in-sandbox forwarder, and git over SSH at
/// `incog-exec --connect` when port 22 is allowed.
fn apply_proxy_env(cmd: &mut Command, rules: &crate::netproxy::ProxyRules) {
    let url = format!("http://127.0.0.1:{}", crate::netproxy::PROXY_PORT);
    for key in [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
    ] {
        cmd.arg("--setenv").arg(key).arg(&url);
    }
    for key in ["NO_PROXY", "no_proxy"] {
        cmd.arg("--setenv").arg(key).arg("localhost,127.0.0.1,::1");
    }
    cmd.arg("--setenv").arg("NODE_USE_ENV_PROXY").arg("1");
    if rules.ports.contains(&22) {
        cmd.arg("--setenv")
            .arg("GIT_SSH_COMMAND")
            .arg("ssh -o 'ProxyCommand=/run/incog-exec --connect %h %p'");
    }
}

/// After the session: which destinations the policy kept out, so the user
/// knows what to add to `allow_domains`.
fn report_blocked(blocked: &[String]) {
    if blocked.is_empty() {
        return;
    }
    let shown: Vec<&str> = blocked.iter().take(8).map(String::as_str).collect();
    let more = blocked.len().saturating_sub(shown.len());
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    eprintln!(
        "incog: network blocked by policy: {}{tail} (add hosts to [network] allow_domains to permit them)",
        shown.join(", ")
    );
}

/// FR-029: closes the session after `max_age`, or after `idle` without
/// terminal input. Input time is the terminal's access time, as `w` reports it.
fn expiry_watchdog(
    pid: u32,
    max_age: Option<std::time::Duration>,
    idle: Option<std::time::Duration>,
) -> Option<std::sync::Arc<std::sync::atomic::AtomicBool>> {
    use std::sync::atomic::{AtomicBool, Ordering};
    if max_age.is_none() && idle.is_none() {
        return None;
    }
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let started = std::time::Instant::now();
    // The terminal device, so idle time keeps working if stdin is redirected later.
    let tty = std::fs::read_link("/proc/self/fd/0")
        .ok()
        .filter(|p| p.starts_with("/dev/pts") || p.starts_with("/dev/tty"));
    std::thread::spawn(move || {
        let tick = std::time::Duration::from_secs(1);
        while !flag.load(Ordering::Relaxed) {
            std::thread::sleep(tick);
            let reason = if max_age.is_some_and(|m| started.elapsed() >= m) {
                Some("its maximum age")
            } else if idle.is_some_and(|limit| {
                // The kernel refreshes a terminal's times in 8 s steps; allow
                // for that so a session is never closed early.
                let since_input = tty
                    .as_ref()
                    .and_then(|t| std::fs::metadata(t).ok())
                    .and_then(|m| m.accessed().ok())
                    .and_then(|at| at.elapsed().ok())
                    .map(|d| d.saturating_sub(std::time::Duration::from_secs(8)))
                    .unwrap_or_else(|| started.elapsed());
                since_input >= limit && started.elapsed() >= limit
            }) {
                Some("its idle timeout")
            } else {
                None
            };
            if let Some(reason) = reason {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                eprintln!("\r\nincog: closing the session: it reached {reason}");
                let _ = incog_process::terminate_process_tree(pid);
                return;
            }
        }
    });
    Some(done)
}

/// Shells Incog starts with `-i` when no command is given.
fn is_known_shell(base: &str) -> bool {
    matches!(
        base,
        "bash" | "zsh" | "fish" | "sh" | "dash" | "ksh" | "mksh" | "nu"
    )
}

/// History file for a profile shell. zsh gets its own file and SAVEHIST
/// (its default is 0, which saves nothing); sharing `.bash_history` would
/// also mix zsh's `: time:0;cmd` lines into bash's history.
fn profile_history_file(home: &str, shell: &str) -> String {
    match Path::new(shell).file_name().and_then(|n| n.to_str()) {
        Some("zsh") => format!("{home}/.zsh_history"),
        // ksh's history format is its own; dash keeps none; Nushell ignores HISTFILE.
        Some("ksh" | "mksh") => format!("{home}/.ksh_history"),
        _ => format!("{home}/.bash_history"),
    }
}

fn apply_profile_persistent_env(cmd: &mut Command, home: &str, shell: &str) {
    cmd.arg("--setenv")
        .arg("ENV")
        .arg(format!("{home}/{}", incog_environment::POSIX_ENV_FILE));
    cmd.arg("--setenv")
        .arg("HISTFILE")
        .arg(profile_history_file(home, shell));
    cmd.arg("--setenv").arg("SAVEHIST").arg("5000");
    cmd.arg("--setenv")
        .arg("fish_history")
        .arg(format!("{home}/.local/share/fish/fish_history"));
    cmd.arg("--setenv").arg("HISTSIZE").arg("5000");
    cmd.arg("--setenv")
        .arg("XDG_CONFIG_HOME")
        .arg(format!("{home}/.config"));
    cmd.arg("--setenv")
        .arg("XDG_DATA_HOME")
        .arg(format!("{home}/.local/share"));
    cmd.arg("--setenv")
        .arg("XDG_CACHE_HOME")
        .arg(format!("{home}/.cache"));
    cmd.arg("--setenv")
        .arg("XDG_STATE_HOME")
        .arg(format!("{home}/.local/state"));
    cmd.arg("--setenv")
        .arg("XDG_RUNTIME_DIR")
        .arg(format!("{home}/.local/run"));
}

fn apply_ephemeral_privacy_env(cmd: &mut Command, home: &str) {
    cmd.arg("--setenv")
        .arg("ENV")
        .arg(format!("{home}/{}", incog_environment::POSIX_ENV_FILE));
    cmd.arg("--setenv").arg("HISTFILE").arg("/dev/null");
    cmd.arg("--setenv").arg("SAVEHIST").arg("0");
    cmd.arg("--setenv").arg("HISTSIZE").arg("0");
    cmd.arg("--setenv").arg("fish_history").arg("");
    cmd.arg("--setenv")
        .arg("XDG_CONFIG_HOME")
        .arg(format!("{home}/.config"));
    cmd.arg("--setenv")
        .arg("XDG_DATA_HOME")
        .arg(format!("{home}/.local/share"));
    cmd.arg("--setenv")
        .arg("XDG_CACHE_HOME")
        .arg(format!("{home}/.cache"));
    cmd.arg("--setenv")
        .arg("XDG_STATE_HOME")
        .arg(format!("{home}/.local/state"));
    cmd.arg("--setenv")
        .arg("XDG_RUNTIME_DIR")
        .arg(format!("{home}/.local/run"));
}

/// Bind launch cwd when it is outside `$HOME` so `--chdir` succeeds (incognito / profile).
fn ensure_cwd_visible(cmd: &mut Command, cwd: &Path, prepared: &PreparedSandbox) {
    if cwd.starts_with(&prepared.home) {
        return;
    }
    let cwd_s = cwd.display().to_string();
    let already = prepared
        .mounts
        .iter()
        .any(|m| m.target == cwd_s || cwd.starts_with(Path::new(&m.target)));
    if !already && cwd.is_dir() {
        cmd.arg("--bind").arg(&cwd_s).arg(&cwd_s);
    }
}

/// Fixed in-sandbox path for a forwarded agent (host layout is not exposed).
pub const SANDBOX_SSH_AUTH_SOCK: &str = "/run/incog/ssh-auth.sock";

/// Bind the host SSH agent socket read-only at a fixed path (FR-090, AC-010).
///
/// Only called when the policy sets `allow_ssh_agent`. Connecting to a unix
/// socket does not need a writable mount, so `--ro-bind` is enough. Must run
/// after `apply_sandbox_env`, which unsets `SSH_AUTH_SOCK`.
fn forward_ssh_agent(cmd: &mut Command) {
    let Some(host_sock) = host_ssh_agent_socket() else {
        eprintln!(
            "warning: policy allows the SSH agent, but SSH_AUTH_SOCK is not set to a socket on the host"
        );
        return;
    };
    cmd.arg("--ro-bind")
        .arg(&host_sock)
        .arg(SANDBOX_SSH_AUTH_SOCK);
    cmd.arg("--setenv")
        .arg("SSH_AUTH_SOCK")
        .arg(SANDBOX_SSH_AUTH_SOCK);
}

/// Fixed in-sandbox path for the forwarded gpg-agent socket.
pub const SANDBOX_GPG_AGENT_SOCK: &str = "/run/incog/gpg-agent.sock";
const GPG_REDIRECT: &str = "%Assuan%\nsocket=/run/incog/gpg-agent.sock\n";

/// Forward the host gpg-agent's "extra" socket, the restricted one GnuPG
/// provides for remote use: it signs and decrypts with host keys (asking
/// through the host's pinentry) but cannot export, import or delete keys.
/// Inside the sandbox gpg looks for its agent at `$HOME/.gnupg/S.gpg-agent`
/// (there is no `/run/user`); an Assuan redirect file there points it at the
/// forwarded socket.
fn forward_gpg_agent(cmd: &mut Command, home: &Path) {
    let Some(host_sock) = host_gpg_extra_socket() else {
        eprintln!(
            "warning: gpg agent forwarding is on, but the host gpg-agent's extra socket is not available \
             (is gpg installed, and `extra-socket` not disabled in gpg-agent.conf?)"
        );
        return;
    };
    let gnupg = home.join(".gnupg");
    use std::os::unix::fs::PermissionsExt;
    let written = std::fs::create_dir_all(&gnupg)
        .and_then(|()| std::fs::set_permissions(&gnupg, std::fs::Permissions::from_mode(0o700)))
        .and_then(|()| {
            let socket = gnupg.join("S.gpg-agent");
            // A real socket left by an agent started inside an earlier session.
            if std::fs::symlink_metadata(&socket).is_ok_and(|m| !m.is_file()) {
                std::fs::remove_file(&socket)?;
            }
            std::fs::write(socket, GPG_REDIRECT)
        });
    if let Err(e) = written {
        eprintln!(
            "warning: gpg agent not forwarded: cannot write {}: {e}",
            gnupg.display()
        );
        return;
    }
    cmd.arg("--ro-bind")
        .arg(&host_sock)
        .arg(SANDBOX_GPG_AGENT_SOCK);
}

/// A profile that stops forwarding must not keep pointing gpg at a socket
/// that is no longer there: gpg would neither connect nor start its own agent.
fn drop_gpg_redirect(home: &Path) {
    let file = home.join(".gnupg/S.gpg-agent");
    if std::fs::read_to_string(&file).is_ok_and(|t| t == GPG_REDIRECT) {
        let _ = std::fs::remove_file(file);
    }
}

/// The host agent's extra socket, starting the agent if needed. Honours the
/// host `GNUPGHOME`.
fn host_gpg_extra_socket() -> Option<PathBuf> {
    use std::os::unix::fs::FileTypeExt;
    let gpgconf = ["/usr/bin/gpgconf", "/bin/gpgconf", "/usr/local/bin/gpgconf"]
        .into_iter()
        .find(|p| Path::new(p).is_executable())?;
    let quiet = |args: &[&str]| {
        Command::new(gpgconf)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
    };
    quiet(&["--launch", "gpg-agent"])?;
    let out = quiet(&["--list-dirs", "agent-extra-socket"])?;
    let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let is_socket = std::fs::metadata(&path).is_ok_and(|m| m.file_type().is_socket());
    is_socket.then_some(path)
}

fn host_ssh_agent_socket() -> Option<PathBuf> {
    use std::os::unix::fs::FileTypeExt;
    let raw = std::env::var_os("SSH_AUTH_SOCK").filter(|v| !v.is_empty())?;
    let path = std::fs::canonicalize(raw).ok()?;
    let is_socket = std::fs::metadata(&path)
        .map(|m| m.file_type().is_socket())
        .unwrap_or(false);
    is_socket.then_some(path)
}

/// Whether the sandbox may share the host terminal session.
///
/// `bwrap --new-session` detaches the sandbox from the controlling tty, which
/// blocks TIOCSTI keystroke injection but also disables job control (Ctrl-Z,
/// `fg`, `bg`) in interactive shells (AC-012). Interactive sessions keep the
/// tty only when `incog-exec` runs inside, because it installs a mandatory
/// seccomp guard against TIOCSTI/TIOCLINUX instead.
fn shares_host_tty(interactive_tty: bool, exec_helper_in_sandbox: bool) -> bool {
    interactive_tty && exec_helper_in_sandbox
}

fn push_base_args(cmd: &mut Command, prepared: &PreparedSandbox, new_session: bool) {
    cmd.arg("--unshare-user-try");
    cmd.arg("--unshare-pid");
    cmd.arg("--unshare-ipc");
    cmd.arg("--die-with-parent");
    if new_session {
        cmd.arg("--new-session");
    }

    if prepared.network_disabled || prepared.net_proxy.is_some() {
        cmd.arg("--unshare-net");
    }

    if !prepared.filesystem_default_deny {
        append_open_policy_ro_binds(cmd);
        if !prepared.network_disabled {
            append_host_dns_binds(cmd);
        }
    } else if !prepared.network_disabled {
        for path in DNS_ETC_FILES {
            ro_bind_if_exists(cmd, path);
        }
        append_host_dns_binds(cmd);
    }

    cmd.arg("--proc").arg("/proc");
    // Minimal private /dev (null, zero, random, tty, own devpts and /dev/shm), not
    // the host's: no host /dev/shm, other terminals' /dev/pts, or raw devices.
    cmd.arg("--dev").arg("/dev");
    cmd.arg("--tmpfs").arg("/tmp");

    if !prepared.filesystem_default_deny {
        if let Some(cwd) = incog_domain::sandbox::shareable_launch_dir() {
            cmd.arg("--bind").arg(&cwd).arg(&cwd);
        }
    }
}

fn apply_mounts(cmd: &mut Command, mounts: &[&incog_domain::sandbox::MountSpec]) {
    for mount in mounts {
        if mount.read_only {
            cmd.arg("--ro-bind").arg(&mount.host).arg(&mount.target);
        } else {
            cmd.arg("--bind").arg(&mount.host).arg(&mount.target);
        }
    }
}

/// `systemd-run --user --scope` puts the session in its own cgroup with the
/// process, memory and CPU limits; it then execs bwrap in this same process,
/// so the terminal and the tracked PID are unchanged. Without limits, bwrap
/// runs directly.
fn bwrap_command(
    bwrap: &Path,
    limits: &incog_domain::policy::ResourceLimits,
) -> Result<Command, SandboxError> {
    if !limits.needs_scope() {
        return Ok(Command::new(bwrap));
    }
    let systemd_run = ["/usr/bin/systemd-run", "/bin/systemd-run"]
        .into_iter()
        .find(|p| Path::new(p).is_executable())
        .ok_or_else(|| {
            SandboxError::BackendUnavailable(
                "this policy sets [limits] max_processes/max_memory_mb/max_cpu_percent, \
                 which need systemd-run (a systemd user session)"
                    .into(),
            )
        })?;
    let bus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
        || std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| Path::new(&d).join("bus").exists());
    if !bus {
        return Err(SandboxError::BackendUnavailable(
            "this policy sets [limits] that need a systemd user session, \
             but none is reachable (no DBUS_SESSION_BUS_ADDRESS or $XDG_RUNTIME_DIR/bus)"
                .into(),
        ));
    }
    let mut cmd = Command::new(systemd_run);
    cmd.args(["--user", "--scope", "--quiet", "--collect"]);
    if let Some(n) = limits.max_processes {
        cmd.arg("-p").arg(format!("TasksMax={n}"));
    }
    if let Some(mb) = limits.max_memory_mb {
        cmd.arg("-p").arg(format!("MemoryMax={mb}M"));
        cmd.arg("-p").arg("MemorySwapMax=0");
    }
    if let Some(pct) = limits.max_cpu_percent {
        cmd.arg("-p").arg(format!("CPUQuota={pct}%"));
    }
    cmd.arg("--").arg(bwrap);
    Ok(cmd)
}

fn apply_open_file_limit(cmd: &mut Command, max_open_files: Option<u64>) {
    let Some(n) = max_open_files else {
        return;
    };
    use std::os::unix::process::CommandExt;
    // SAFETY: setrlimit is async-signal-safe; nothing else runs in pre_exec.
    unsafe {
        cmd.pre_exec(move || {
            let limit = libc::rlimit {
                rlim_cur: n as libc::rlim_t,
                rlim_max: n as libc::rlim_t,
            };
            if libc::setrlimit(libc::RLIMIT_NOFILE, &limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

/// Hide denied paths: an empty read-only tmpfs over directories, `/dev/null`
/// over files. Only existing host paths are masked, so bwrap never has to
/// create a mount point on a writable host bind.
fn apply_masks(cmd: &mut Command, paths: &[PathBuf]) {
    for path in paths {
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if meta.is_dir() {
            cmd.arg("--perms").arg("0000").arg("--tmpfs").arg(path);
            cmd.arg("--remount-ro").arg(path);
        } else {
            cmd.arg("--ro-bind").arg("/dev/null").arg(path);
        }
    }
}

fn bind_dynamic_linker_deps(cmd: &mut Command) {
    const LINKER_CANDIDATES: &[&str] = &[
        "/lib64/ld-linux-x86-64.so.2",
        "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2",
        "/lib/ld-linux-x86-64.so.2",
    ];
    for path in LINKER_CANDIDATES {
        // On Debian 12 `/lib64/ld-linux-x86-64.so.2` is an absolute symlink.
        // When `/lib64` is already bound, bwrap resolves it against its setup
        // root, where the target does not exist, and fails ("Can't create
        // file"). The real file is reachable through the library dirs.
        if linker_bind_needed(Path::new(path)) {
            ro_bind_if_exists(cmd, path);
        }
    }
    ro_bind_if_exists(cmd, "/lib/x86_64-linux-gnu");
    ro_bind_if_exists(cmd, "/usr/lib/x86_64-linux-gnu");
    ro_bind_if_exists(cmd, "/lib64");
}

fn linker_bind_needed(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink())
}

/// Nix: programs installed with `nix profile` / `nix-env` are reached through
/// `~/.nix-profile`, a link into the read-only store. `PATH` (and `NIX_PROFILES`,
/// `XDG_DATA_DIRS`) name it under the *host* home, which the session does not
/// have, so the link is recreated there as well as in the session's own home.
/// Only the link exists at the host path; nothing of the host home is mounted.
fn link_nix_profile(cmd: &mut Command, session_home: &Path) {
    let Some(host_home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return;
    };
    let Ok(target) = std::fs::canonicalize(host_home.join(".nix-profile")) else {
        return;
    };
    if !target.starts_with("/nix/store") {
        return;
    }
    let mut links = vec![session_home.join(".nix-profile")];
    if host_home != session_home {
        links.push(host_home.join(".nix-profile"));
    }
    for link in links {
        // A profile home that already has the link (or a real directory) keeps it.
        let inside_session = link.starts_with(session_home);
        if inside_session && std::fs::symlink_metadata(&link).is_ok() {
            continue;
        }
        cmd.arg("--symlink").arg(&target).arg(&link);
    }
}

fn ro_bind_if_exists(cmd: &mut Command, path: &str) {
    if Path::new(path).exists() {
        cmd.arg("--ro-bind").arg(path).arg(path);
    }
}

#[cfg(test)]
mod history_tests {
    use super::{linker_bind_needed, profile_history_file};

    #[test]
    fn symlinked_linker_paths_are_not_bound() {
        let dir = tempfile::TempDir::new().unwrap();
        let real = dir.path().join("ld.so");
        std::fs::write(&real, "").unwrap();
        let link = dir.path().join("abs-link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(linker_bind_needed(&real));
        assert!(!linker_bind_needed(&link));
        assert!(!linker_bind_needed(&dir.path().join("missing")));
    }

    #[test]
    fn zsh_and_bash_profile_history_are_separate() {
        assert_eq!(
            profile_history_file("/h", "/usr/bin/zsh"),
            "/h/.zsh_history"
        );
        assert_eq!(profile_history_file("/h", "/bin/bash"), "/h/.bash_history");
    }
}
