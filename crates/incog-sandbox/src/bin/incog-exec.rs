//! Internal helper: set `no_new_privs` then exec the real command (used inside bubblewrap).

#[cfg(not(unix))]
fn main() {
    eprintln!("incog-exec is only supported on Unix");
    std::process::exit(1);
}

#[cfg(unix)]
fn main() {
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    const PR_SET_NO_NEW_PRIVS: libc::c_int = 38;

    let mut args = std::env::args_os();
    let _argv0 = args.next();
    let program = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("usage: incog-exec <program> [args...]");
            std::process::exit(2);
        }
    };

    if program == "--probe-seccomp" {
        std::process::exit(if incog_sandbox::seccomp::trial_filter() {
            0
        } else {
            1
        });
    }
    let argv: Vec<_> = args.collect();
    let proxy_socket = std::env::var_os(incog_sandbox::harden::ENV_NET_PROXY)
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from);

    if program == "--connect" {
        // SSH ProxyCommand: `incog-exec --connect %h %p`.
        let (Some(socket), [host, port]) = (proxy_socket.as_ref(), argv.as_slice()) else {
            eprintln!(
                "usage: incog-exec --connect HOST PORT (inside a session with allow_domains)"
            );
            std::process::exit(2);
        };
        if let Err(e) = incog_sandbox::netproxy::connect_stdio(
            socket,
            &host.to_string_lossy(),
            &port.to_string_lossy(),
        ) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    let ret = unsafe { libc::prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) };
    if ret != 0 {
        eprintln!("PR_SET_NO_NEW_PRIVS failed");
        std::process::exit(1);
    }

    // Before hardening, so the forwarder is not bound by the session's
    // seccomp filter; it lives inside the sandbox all the same.
    if let Some(socket) = &proxy_socket {
        if let Err(e) = incog_sandbox::netproxy::spawn_forwarder(socket) {
            eprintln!("incog-exec network proxy failed: {e}");
            std::process::exit(1);
        }
    }

    if let Err(e) = incog_sandbox::harden::apply_from_environment() {
        eprintln!("incog-exec hardening failed: {e}");
        std::process::exit(1);
    }

    let mut cmd = Command::new(&program);
    cmd.args(&argv);
    cmd.stdin(std::process::Stdio::inherit());
    cmd.stdout(std::process::Stdio::inherit());
    cmd.stderr(std::process::Stdio::inherit());

    let error = cmd.exec();
    // Shell conventions, which scripts and agents rely on: 127 when the
    // command does not exist, 126 when it exists but cannot be run.
    let name = program.to_string_lossy();
    let (code, why) = match error.kind() {
        std::io::ErrorKind::NotFound => (127, "command not found".to_string()),
        std::io::ErrorKind::PermissionDenied => (
            126,
            "permission denied (not executable, or not allowed by the policy)".to_string(),
        ),
        _ => (126, error.to_string()),
    };
    eprintln!("incog: {name}: {why}");
    std::process::exit(code);
}
