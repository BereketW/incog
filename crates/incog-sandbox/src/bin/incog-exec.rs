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

    let ret = unsafe { libc::prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) };
    if ret != 0 {
        eprintln!("PR_SET_NO_NEW_PRIVS failed");
        std::process::exit(1);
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
    eprintln!(
        "incog-exec failed to exec {}: {error}",
        program.to_string_lossy()
    );
    std::process::exit(1);
}
