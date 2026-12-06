//! Security regressions from fixs.md. All state lives in temporary fixtures.
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

struct Fixture {
    root: tempfile::TempDir,
    home: PathBuf,
    project: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = tempfile::TempDir::new().unwrap();
        let home = root.path().join("host");
        let project = root.path().join("project");
        for dir in [&home, &project, &root.path().join("tmp")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        Self {
            root,
            home,
            project,
        }
    }
    fn command(&self) -> Command {
        let bin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/incog");
        let mut cmd = Command::new(bin);
        cmd.env_clear()
            .env("HOME", &self.home)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.home.join(".local/bin").display()),
            )
            .env("XDG_DATA_HOME", self.root.path().join("data"))
            .env("XDG_CONFIG_HOME", self.root.path().join("config"))
            .env("TMPDIR", self.root.path().join("tmp"))
            .current_dir(&self.project);
        cmd
    }
    fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }
    fn db(&self) -> incog_storage::SessionStore {
        incog_storage::SessionStore::open(&self.root.path().join("data/incog/incog.db")).unwrap()
    }
}
fn success(output: Output) -> Output {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn default_home_and_binary_mounts_do_not_expose_host_secrets() {
    let f = Fixture::new();
    for secret in [
        ".codex/auth.json",
        ".ssh/id_ed25519",
        ".local/share/keyrings/secret",
    ] {
        let path = f.home.join(secret);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "secret").unwrap();
    }
    let codex = f.home.join(".local/bin/codex");
    std::fs::create_dir_all(codex.parent().unwrap()).unwrap();
    std::fs::write(&codex, "#!/bin/sh\nprintf tool-ok").unwrap();
    std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755)).unwrap();
    let shell = f.project.join("check-shell");
    std::fs::write(&shell, format!("#!/bin/sh\ntest \"$HOME\" != '{}' || exit 10\nfor file in .codex/auth.json .ssh/id_ed25519 .local/share/keyrings/secret; do test ! -e '{}/'\"$file\" || exit 11; done\ntest \"$(codex)\" = tool-ok || exit 12\nprintf '%s' \"$HOME\"\n", f.home.display(), f.home.display())).unwrap();
    std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = success(f.command().arg("--shell").arg(shell).output().unwrap());
    let temporary_home = PathBuf::from(String::from_utf8(output.stdout).unwrap());
    assert!(!temporary_home.exists());
    // Incognito sessions leave no history (FR-033).
    assert!(f.db().list_recent(1).unwrap().is_empty());
    // Standard is an explicit real-home opt-in.
    let shell = f.project.join("standard-shell");
    std::fs::write(&shell, "#!/bin/sh\nprintf '%s' \"$HOME\"").unwrap();
    std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = success(
        f.command()
            .args(["--policy", "standard", "--shell"])
            .arg(shell)
            .output()
            .unwrap(),
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        f.home.to_string_lossy()
    );
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn restricted_executes_system_tools_and_writes_temporary_storage() {
    let f = Fixture::new();
    success(f.run(&["--policy", "restricted", "run", "--", "/bin/sh", "-c", "ls /usr >/dev/null && echo ok > /tmp/check && test $(cat /tmp/check) = ok && test ! -e /etc/ssh && test -z \"$DISPLAY$WAYLAND_DISPLAY\""]));
    // Restricted runs in a temporary home, so it leaves no history either.
    assert!(f.db().list_recent(1).unwrap().is_empty());
}

#[test]
#[ignore = "requires built incog binaries"]
fn malformed_config_fails_and_read_only_commands_do_not_recover() {
    let f = Fixture::new();
    let orphan = f.root.path().join("tmp/incog-orphan");
    std::fs::create_dir_all(&orphan).unwrap();
    std::fs::write(orphan.join(".incog-session"), "orphan").unwrap();
    // Older than the sweep's grace period for homes of starting sessions.
    std::fs::File::open(&orphan)
        .and_then(|d| {
            d.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(600))
        })
        .unwrap();
    success(f.run(&["version"]));
    assert!(orphan.exists());
    assert!(!f.root.path().join("data/incog/incog.db").exists());
    success(f.run(&["recover"]));
    assert!(!orphan.exists());
    let config = f.root.path().join("config/incog");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("config.toml"), "[broken").unwrap();
    assert_eq!(f.run(&["run", "--", "/bin/true"]).status.code(), Some(6));
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn incognito_failure_removes_home_and_leaves_no_history() {
    let f = Fixture::new();
    assert!(!f
        .run(&["run", "--", "/nonexistent-incog-program"])
        .status
        .success());
    // FR-033: nothing about the incognito session is kept once it is cleaned.
    assert!(f.db().list_recent(10).unwrap().is_empty());
    let leftovers: Vec<_> = std::fs::read_dir(f.root.path().join("tmp"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert!(
        leftovers.is_empty(),
        "temporary home left behind: {leftovers:?}"
    );

    // Profile sessions are still history.
    success(f.run(&["profile", "create", "work"]));
    success(f.run(&["--profile", "work", "run", "--", "/bin/true"]));
    let rows = f.db().list_recent(10).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].lifecycle_state, "completed");
}

struct ManagedChild(Child);
impl Drop for ManagedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn close_terminates_tracked_sandbox_and_cleans_home() {
    let f = Fixture::new();
    let mut child = ManagedChild(
        f.command()
            .args([
                "run",
                "--",
                "/bin/sh",
                "-c",
                "echo ready > ready; exec sleep 30",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !f.project.join("ready").exists() {
        assert!(Instant::now() < deadline, "session did not start");
        assert!(child.0.try_wait().unwrap().is_none());
        std::thread::sleep(Duration::from_millis(10));
    }
    let row = f.db().list_running().unwrap().pop().unwrap();
    let pid = row.supervisor_pid.expect("supervisor stored in SQLite");
    assert!(incog_process::is_alive(pid));
    success(f.run(&["close", &row.id]));
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "session did not exit");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!incog_process::is_alive(pid));
    assert!(!std::path::Path::new(row.ephemeral_home.as_ref().unwrap()).exists());
    assert!(f.db().get_session(&row.id).unwrap().is_none());
}

#[test]
#[ignore = "requires built incog binaries"]
fn deletion_requires_ownership_and_stale_lock_files_do_not_block() {
    let f = Fixture::new();
    success(f.run(&["profile", "create", "work"]));
    let home = f.root.path().join("data/incog/profiles/work");
    let marker = std::fs::read(home.join(".incog-session")).unwrap();
    std::fs::write(home.join(".incog-session"), "wrong-owner").unwrap();
    assert!(!f
        .run(&["profile", "delete", "work", "--yes"])
        .status
        .success());
    assert!(home.exists());
    std::fs::write(home.join(".incog-session"), marker).unwrap();
    // Not interactive and no --yes: refused, nothing deleted.
    let refused = f.run(&["profile", "delete", "work"]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--yes"));
    assert!(home.exists());
    std::fs::create_dir_all(f.root.path().join("data/incog/locks")).unwrap();
    std::fs::write(
        f.root.path().join("data/incog/locks/work.lock"),
        "missing-row",
    )
    .unwrap();
    success(f.run(&["profile", "delete", "work", "--yes"]));
    assert!(!home.exists());
}

#[test]
#[ignore = "requires built incog binaries and Landlock"]
fn required_landlock_denies_payload_without_execute_grants() {
    let f = Fixture::new();
    let helper = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/incog-exec");
    // No executable roots are granted: the helper must not fall back to unrestricted exec.
    let mut child = Command::new(helper)
        .args(["/bin/sh", "-c", "cat > payload-ran"])
        .current_dir(&f.project)
        .env_clear()
        .env("INCOG_LANDLOCK", "1")
        .env("INCOG_LANDLOCK_REQUIRED", "1")
        .env("INCOG_LANDLOCK_RO", "/proc")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"should not run")
        .ok();
    assert!(!child.wait().unwrap().success());
    assert!(!f.project.join("payload-ran").exists());
}

/// Run `incog <args>` under a real pseudo-terminal (`script`), feeding `input`.
fn run_in_pty(f: &Fixture, incog_args: &str, input: &str) -> Option<String> {
    if !std::path::Path::new("/usr/bin/script").is_file() {
        eprintln!("skip: util-linux `script` not installed");
        return None;
    }
    let bin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/incog");
    let template = f.command();
    let mut cmd = Command::new("/usr/bin/script");
    cmd.env_clear();
    for (k, v) in template.get_envs() {
        if let Some(v) = v {
            cmd.env(k, v);
        }
    }
    cmd.env("SHELL", "/bin/sh")
        .current_dir(&f.project)
        .args([
            "-qec",
            &format!("'{}' {incog_args}", bin.display()),
            "/dev/null",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("interactive session did not exit");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().unwrap();
    Some(String::from_utf8_lossy(&out.stdout).replace('\r', ""))
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn ac012_interactive_shell_keeps_job_control_with_tty_guard() {
    let f = Fixture::new();
    let input = "echo \"JC=[$-]\"\ngrep '^Seccomp:' /proc/self/status\nexit\n";
    let Some(out) = run_in_pty(&f, "--shell /bin/bash", input) else {
        return;
    };
    assert!(
        !out.contains("no job control"),
        "bwrap --new-session must not detach interactive shells:\n{out}"
    );
    let flags = out
        .lines()
        // Skip the tty echo of the typed command (`JC=[$-]`).
        .filter_map(|l| l.split_once("JC=[").map(|(_, rest)| rest))
        .find(|rest| !rest.starts_with('$'))
        .and_then(|rest| rest.split(']').next())
        .unwrap_or_else(|| panic!("no flags line in output:\n{out}"));
    assert!(flags.contains('m'), "monitor mode off ({flags}):\n{out}");
    // Sharing the host tty is only allowed with the TIOCSTI seccomp guard.
    assert!(
        out.contains("Seccomp:\t2"),
        "tty guard not installed:\n{out}"
    );
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn ssh_agent_socket_forwarded_only_when_policy_allows() {
    let f = Fixture::new();
    let sock_path = f.root.path().join("agent.sock");
    let listener = std::os::unix::net::UnixListener::bind(&sock_path).unwrap();
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"agent-ok");
        }
    });
    let policies = f.root.path().join("config/incog/policies");
    std::fs::create_dir_all(&policies).unwrap();
    std::fs::write(
        policies.join("agent.toml"),
        "name = \"agent\"\n[filesystem]\ndefault = \"allow\"\n[network]\nmode = \"host\"\n\
         [process]\nnew_privileges = false\nallow_ssh_agent = true\n",
    )
    .unwrap();

    let probe = "test \"$SSH_AUTH_SOCK\" = /run/incog/ssh-auth.sock || exit 10; \
                 test -S \"$SSH_AUTH_SOCK\" || exit 11; \
                 python3 -c 'import os,socket; s=socket.socket(socket.AF_UNIX); \
                 s.connect(os.environ[\"SSH_AUTH_SOCK\"]); assert s.recv(8) == b\"agent-ok\"' || exit 12";
    let out = f
        .command()
        .env("SSH_AUTH_SOCK", &sock_path)
        .args(["--policy", "agent", "run", "--", "/bin/sh", "-c", probe])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "agent not reachable (exit {:?}): {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );

    // Default policy: no env var, no socket, no host path leaked (AC-010).
    let host_path = sock_path.display().to_string();
    let denied = format!(
        "test -z \"$SSH_AUTH_SOCK\" || exit 20; test ! -e /run/incog/ssh-auth.sock || exit 21; \
         test ! -e '{host_path}' || exit 22"
    );
    let out = f
        .command()
        .env("SSH_AUTH_SOCK", &sock_path)
        .args(["run", "--", "/bin/sh", "-c", &denied])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "agent leaked without policy (exit {:?}): {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn profile_ssh_agent_switch_forwards_but_never_widens_restricted() {
    let f = Fixture::new();
    let sock_path = f.root.path().join("agent.sock");
    let listener = std::os::unix::net::UnixListener::bind(&sock_path).unwrap();
    std::thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(b"agent-ok");
        }
    });
    success(f.run(&["profile", "create", "work", "--ssh-agent"]));
    success(f.run(&["profile", "create", "plain"]));
    let show = success(f.run(&["profile", "show", "work"]));
    assert!(String::from_utf8_lossy(&show.stdout).contains("ssh_agent=true"));

    let run = |profile: &str, policy: Option<&str>, script: &str| {
        let mut args = vec!["--profile", profile];
        if let Some(p) = policy {
            args.extend(["--policy", p]);
        }
        args.extend(["run", "--", "/bin/sh", "-c", script]);
        f.command()
            .env("SSH_AUTH_SOCK", &sock_path)
            .args(&args)
            .output()
            .unwrap()
    };

    let reach = "test \"$SSH_AUTH_SOCK\" = /run/incog/ssh-auth.sock || exit 10; \
                 python3 -c 'import os,socket; s=socket.socket(socket.AF_UNIX); \
                 s.connect(os.environ[\"SSH_AUTH_SOCK\"]); assert s.recv(8) == b\"agent-ok\"' || exit 11";
    let none =
        "test -z \"$SSH_AUTH_SOCK\" || exit 20; test ! -e /run/incog/ssh-auth.sock || exit 21";

    success(run("work", None, reach));
    success(run("plain", None, none));

    let restricted = success(run("work", Some("restricted"), none));
    assert!(
        String::from_utf8_lossy(&restricted.stderr).contains("agent not forwarded"),
        "restricted must warn that the profile switch was ignored: {}",
        String::from_utf8_lossy(&restricted.stderr)
    );

    success(f.run(&["profile", "update", "work", "--no-ssh-agent"]));
    success(run("work", None, none));
}

/// A sandbox without its own network namespace must not reach host abstract
/// unix sockets (kitty remote control, Xwayland): that would let it type into
/// host terminal windows. Requires Landlock ABI 6 (Linux 6.12+).
#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn host_abstract_unix_sockets_are_unreachable() {
    use std::os::linux::net::SocketAddrExt;
    if incog_sandbox::landlock::abi_version().unwrap_or(0) < 6 {
        eprintln!("skip: kernel lacks Landlock scopes");
        return;
    }
    let f = Fixture::new();
    let name = format!("incog-test-{}", std::process::id());
    let addr = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
    let _listener = std::os::unix::net::UnixListener::bind_addr(&addr).unwrap();
    let probe = format!(
        "python3 -c \"import socket,sys\ns=socket.socket(socket.AF_UNIX)\n\
         try:\n  s.connect('\\0{name}')\nexcept PermissionError:\n  sys.exit(0)\nsys.exit(9)\""
    );
    for policy in ["private", "standard"] {
        let out = f
            .command()
            .args(["--policy", policy, "run", "--", "/bin/sh", "-c", &probe])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{policy}: sandbox reached a host abstract socket (exit {:?}): {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn deny_rules_hide_paths_under_allow_by_default_policies() {
    let f = Fixture::new();
    std::fs::create_dir_all(f.project.join("secrets")).unwrap();
    std::fs::write(f.project.join("secrets/key"), "s3cret").unwrap();
    std::fs::write(f.project.join("token.txt"), "t0ken").unwrap();
    std::fs::write(f.project.join("visible.txt"), "ok").unwrap();
    let policies = f.root.path().join("config/incog/policies");
    std::fs::create_dir_all(&policies).unwrap();
    let project = f.project.display();
    std::fs::write(
        policies.join("masked.toml"),
        format!(
            "name = \"masked\"\n[filesystem]\ndefault = \"allow\"\n\
             [[filesystem.rules]]\npath = \"{project}/secrets\"\naccess = \"deny\"\n\
             [[filesystem.rules]]\npath = \"{project}/token.txt\"\naccess = \"deny\"\n\
             [network]\nmode = \"host\"\n[process]\nnew_privileges = false\n"
        ),
    )
    .unwrap();
    let probe = "test \"$(cat visible.txt)\" = ok || exit 10; \
                 cat secrets/key 2>/dev/null && exit 11; \
                 test -s token.txt && exit 12; \
                 touch secrets/new 2>/dev/null && exit 13; \
                 echo x > token.txt 2>/dev/null && exit 14; exit 0";
    let out = f
        .command()
        .args(["--policy", "masked", "run", "--", "/bin/sh", "-c", probe])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "denied path visible or writable (exit {:?}): {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    // The host files are untouched.
    assert_eq!(
        std::fs::read_to_string(f.project.join("token.txt")).unwrap(),
        "t0ken"
    );
    assert!(!f.project.join("secrets/new").exists());
}

#[test]
#[ignore = "requires built incog binaries"]
fn profile_and_session_data_are_owner_only() {
    let f = Fixture::new();
    // An older install left world-readable directories behind.
    let data = f.root.path().join("data/incog");
    let old_home = data.join("profiles/old");
    std::fs::create_dir_all(&old_home).unwrap();
    for d in [&data, &data.join("profiles"), &old_home] {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o775)).unwrap();
    }
    success(f.run(&["profile", "create", "work"]));
    success(f.run(&["sessions", "--all"]));
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    for dir in [
        data.clone(),
        data.join("profiles"),
        data.join("profiles/work"),
        old_home.clone(),
        f.root.path().join("config/incog/profiles"),
    ] {
        assert_eq!(mode(&dir), 0o700, "{}", dir.display());
    }
    assert_eq!(mode(&data.join("incog.db")), 0o600);
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn named_project_sessions_can_be_listed_inspected_and_closed() {
    let f = Fixture::new();
    let elsewhere = f.root.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    success(f.run(&["profile", "create", "work"]));
    let mut child = ManagedChild(
        f.command()
            .args(["--profile", "work", "--name", "build", "--project"])
            .arg(&elsewhere)
            .args(["run", "--", "/bin/sh", "-c", "pwd > where; exec sleep 30"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while !elsewhere.join("where").exists() {
        assert!(
            Instant::now() < deadline,
            "session did not start in --project"
        );
        assert!(child.0.try_wait().unwrap().is_none());
        std::thread::sleep(Duration::from_millis(10));
    }
    let project = std::fs::canonicalize(&elsewhere).unwrap();
    assert_eq!(
        std::fs::read_to_string(elsewhere.join("where"))
            .unwrap()
            .trim(),
        project.to_str().unwrap()
    );
    let listed = String::from_utf8(success(f.run(&["sessions"])).stdout).unwrap();
    assert!(listed.contains("name=build"), "{listed}");
    assert!(
        listed.contains(&format!("cwd={}", project.display())),
        "{listed}"
    );
    let inspected = String::from_utf8(success(f.run(&["inspect", "build"])).stdout).unwrap();
    assert!(inspected.contains("state:     running"), "{inspected}");
    assert!(inspected.contains("(running)"), "{inspected}");

    // Bulk close refuses without confirmation when not interactive.
    let out = f
        .command()
        .args(["close", "--all"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "closed without confirmation"
    );
    success(f.run(&["close", "build"]));
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "session did not exit");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn config_versions_defaults_and_cleanup_options() {
    let f = Fixture::new();
    let config = f.root.path().join("config/incog/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let write = |text: &str| std::fs::write(&config, text).unwrap();

    write("version = 2\n");
    let out = f.run(&["run", "--", "/bin/true"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("upgrade Incog"));

    write("[defaults]\nhistory = \"shared\"\n");
    assert!(!f.run(&["run", "--", "/bin/true"]).status.success());

    // A global default can take the network away from a host-network policy.
    write("version = 1\n[defaults]\nnetwork = \"disabled\"\n");
    success(f.run(&[
        "--policy",
        "standard",
        "run",
        "--",
        "/bin/sh",
        "-c",
        "test \"$(tail -n +3 /proc/net/dev | cut -d: -f1 | tr -d ' ')\" = lo",
    ]));

    // cleanup_on_exit = false keeps the temporary home, and recover leaves it.
    write("[general]\ncleanup_on_exit = false\n");
    success(f.run(&["run", "--", "/bin/sh", "-c", "echo kept > \"$HOME/note\""]));
    success(f.run(&["recover"]));
    let homes: Vec<_> = std::fs::read_dir(f.root.path().join("tmp"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert_eq!(homes.len(), 1, "{homes:?}");
    assert_eq!(
        std::fs::read_to_string(homes[0].join("note")).unwrap(),
        "kept\n"
    );
}

fn write_policy(f: &Fixture, name: &str, body: &str) {
    let dir = f.root.path().join("config/incog/policies");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(format!("{name}.toml")),
        format!("name = \"{name}\"\n{body}"),
    )
    .unwrap();
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn restricted_network_allows_only_listed_tcp_ports() {
    if incog_sandbox::landlock::abi_version().unwrap_or(0) < 4 {
        eprintln!("skip: kernel lacks Landlock network rules");
        return;
    }
    let f = Fixture::new();
    let allowed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (a, o) = (
        allowed.local_addr().unwrap().port(),
        other.local_addr().unwrap().port(),
    );
    write_policy(
        &f,
        "net",
        &format!(
            "[filesystem]\ndefault = \"allow\"\n[network]\nmode = \"restricted\"\nallow_tcp_ports = [{a}]\n"
        ),
    );
    let probe = format!(
        "import socket,sys\n\
         def c(p):\n  s=socket.socket()\n  try:\n    s.connect(('127.0.0.1',p)); return 'ok'\n  except PermissionError:\n    return 'denied'\n\
         s=socket.socket()\n\
         try:\n  s.bind(('127.0.0.1',0)); s.listen(); l='ok'\nexcept PermissionError:\n  l='denied'\n\
         sys.exit(0 if (c({a}),c({o}),l)==('ok','denied','denied') else 7)"
    );
    success(f.run(&["--policy", "net", "run", "--", "python3", "-c", &probe]));
    // Ports without the restricted mode are a policy error, not ignored.
    write_policy(&f, "bad", "[network]\nallow_tcp_ports = [1]\n");
    assert!(!f
        .run(&["--policy", "bad", "run", "--", "/bin/true"])
        .status
        .success());
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn open_file_limit_applies_and_unknown_limit_keys_fail() {
    let f = Fixture::new();
    write_policy(
        &f,
        "lim",
        "[filesystem]\ndefault = \"allow\"\n[limits]\nmax_open_files = 64\n",
    );
    success(f.run(&[
        "--policy",
        "lim",
        "run",
        "--",
        "/bin/sh",
        "-c",
        "test \"$(ulimit -n)\" = 64",
    ]));
    write_policy(&f, "typo", "[limits]\nmax_processs = 3\n");
    assert!(!f
        .run(&["--policy", "typo", "run", "--", "/bin/true"])
        .status
        .success());
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn project_preset_sees_only_system_files_and_the_project() {
    let f = Fixture::new();
    std::fs::create_dir_all(f.home.join(".ssh")).unwrap();
    std::fs::write(f.home.join(".ssh/id_ed25519"), "key").unwrap();
    let host_home = f.home.display();
    let probe = format!(
        "echo w > written && test ! -e '{host_home}/.ssh/id_ed25519' && test -r /etc/passwd \
         && test ! -e /etc/shadow && test \"$HOME\" != '{host_home}'"
    );
    success(f.run(&["--policy", "project", "run", "--", "/bin/sh", "-c", &probe]));
    assert!(f.project.join("written").exists());
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn max_age_closes_the_session_and_cleans_up() {
    let f = Fixture::new();
    let started = Instant::now();
    let out = f.run(&["--max-age", "2s", "run", "--", "/bin/sleep", "30"]);
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "session was not closed"
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("maximum age"));
    let leftovers = std::fs::read_dir(f.root.path().join("tmp"))
        .unwrap()
        .count();
    assert_eq!(leftovers, 0, "temporary home left behind");
    assert!(!f
        .run(&["--idle-timeout", "10s", "sessions"])
        .status
        .success());
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn errors_carry_id_operation_and_hint_and_json_events_are_emitted() {
    let f = Fixture::new();
    let out = f.run(&["close", "deadbeef"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("error[E-SESSION-NOT-FOUND]"), "{err}");
    assert!(err.contains("operation: close session"), "{err}");
    assert!(err.contains("try: "), "{err}");

    let out = f
        .command()
        .env("INCOG_LOG_FORMAT", "json")
        .args(["run", "--", "/bin/true"])
        .output()
        .unwrap();
    let events: Vec<String> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.starts_with('{'))
        .map(String::from)
        .collect();
    assert!(
        events
            .iter()
            .any(|e| e.contains("\"event\":\"session.start\"")),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| e.contains("\"event\":\"session.end\"")),
        "{events:?}"
    );
    // Plain runs stay quiet.
    let out = f.run(&["run", "--", "/bin/true"]);
    assert!(!String::from_utf8_lossy(&out.stderr).contains("session.start"));
}
