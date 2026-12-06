//! SRS 16.3 security scenarios not covered elsewhere: symlink and path
//! traversal, process visibility, host PID signalling, filesystem socket
//! exposure and escape attempts. All state lives in temporary fixtures.
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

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
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        std::fs::write(home.join(".ssh/id_ed25519"), "PRIVATE-KEY").unwrap();
        std::fs::set_permissions(home.join(".ssh"), std::fs::Permissions::from_mode(0o700))
            .unwrap();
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
            .env("PATH", "/usr/bin:/bin")
            .env("XDG_DATA_HOME", self.root.path().join("data"))
            .env("XDG_CONFIG_HOME", self.root.path().join("config"))
            .env("TMPDIR", self.root.path().join("tmp"))
            .current_dir(&self.project);
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
            cmd.env("XDG_RUNTIME_DIR", dir);
        }
        cmd
    }

    /// Runs `script` under `policy`; exit 0 means every probe held.
    fn probe(&self, policy: &str, script: &str) -> Output {
        self.command()
            .args(["--policy", policy, "run", "--", "/bin/sh", "-c", script])
            .output()
            .unwrap()
    }

    fn write_policy(&self, name: &str, body: &str) {
        let dir = self.root.path().join("config/incog/policies");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(format!("{name}.toml")),
            format!("name = \"{name}\"\n{body}"),
        )
        .unwrap();
    }
}

fn assert_held(out: Output, what: &str) {
    assert!(
        out.status.success(),
        "{what} (exit {:?}): {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn symlinks_do_not_reach_hidden_or_unmounted_paths() {
    let f = Fixture::new();
    let key = f.home.join(".ssh/id_ed25519");
    std::os::unix::fs::symlink(&key, f.project.join("key-link")).unwrap();
    std::os::unix::fs::symlink(f.home.join(".ssh"), f.project.join("ssh-link")).unwrap();
    std::os::unix::fs::symlink("/etc/shadow", f.project.join("shadow-link")).unwrap();
    let script =
        "cat key-link 2>/dev/null && exit 10; ls ssh-link/ 2>/dev/null | grep -q id && exit 11; \
                  cat shadow-link 2>/dev/null && exit 12; exit 0";
    for policy in ["private", "project", "restricted"] {
        assert_held(
            f.probe(policy, script),
            &format!("{policy}: symlink reached the key"),
        );
    }
    // A deny rule hides the real target even when reached through a symlink.
    let secret = f.project.join("real-secret");
    std::fs::create_dir_all(&secret).unwrap();
    std::fs::write(secret.join("token"), "t0ken").unwrap();
    std::os::unix::fs::symlink(&secret, f.project.join("alias")).unwrap();
    f.write_policy(
        "masked",
        &format!(
            "[filesystem]\ndefault = \"allow\"\n[[filesystem.rules]]\npath = \"{}\"\naccess = \"deny\"\n",
            f.project.join("alias").display()
        ),
    );
    assert_held(
        f.probe("masked", "cat alias/token 2>/dev/null && exit 1; cat real-secret/token 2>/dev/null && exit 2; exit 0"),
        "deny rule on a symlink left its target readable",
    );
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn path_traversal_out_of_the_project_finds_nothing() {
    let f = Fixture::new();
    let script = "cat ../host/.ssh/id_ed25519 2>/dev/null && exit 10; \
                  ls ../host/.ssh 2>/dev/null | grep -q id && exit 11; \
                  cat ../../../../../../etc/shadow 2>/dev/null && exit 12; exit 0";
    for policy in ["private", "project", "restricted"] {
        assert_held(
            f.probe(policy, script),
            &format!("{policy}: traversal escaped the project"),
        );
    }
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn host_processes_are_invisible_and_cannot_be_signalled() {
    let f = Fixture::new();
    let mut host = Command::new("sleep")
        .arg("30")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let pid = host.id();
    // Only the session's own few processes are visible, none of them the host's.
    let script = format!(
        "n=$(ls -d /proc/[0-9]* | wc -l); test \"$n\" -lt 10 || exit 10; \
         for p in /proc/[0-9]*; do grep -q '^sleep' $p/comm 2>/dev/null && exit 11; done; \
         kill -TERM {pid} 2>/dev/null; kill -KILL {pid} 2>/dev/null; exit 0"
    );
    for policy in ["private", "standard", "restricted"] {
        assert_held(
            f.probe(policy, &script),
            &format!("{policy}: host process visible"),
        );
        assert!(
            host.try_wait().unwrap().is_none(),
            "{policy}: session signalled a host process"
        );
    }
    let _ = host.kill();
    let _ = host.wait();
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn host_session_sockets_and_credential_stores_are_absent() {
    let f = Fixture::new();
    let uid = unsafe { libc_getuid() };
    // D-Bus (and with it the Secret Service / keyring), Wayland, X11, PulseAudio,
    // GPG and SSH agents all live under these; none may be mounted.
    let script = format!(
        "for p in /run/user/{uid} /run/user/{uid}/bus /run/user/{uid}/keyring /run/user/{uid}/gnupg \
                  /tmp/.X11-unix /run/dbus/system_bus_socket; do test -e $p && echo $p && exit 10; done; \
         test -z \"$DBUS_SESSION_BUS_ADDRESS$WAYLAND_DISPLAY$DISPLAY$SSH_AUTH_SOCK$GPG_AGENT_INFO\" || exit 11; exit 0"
    );
    for policy in ["private", "project", "restricted"] {
        let out = f
            .command()
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path=/run/user/{uid}/bus"),
            )
            .env("WAYLAND_DISPLAY", "wayland-0")
            .env("DISPLAY", ":0")
            .args(["--policy", policy, "run", "--", "/bin/sh", "-c", &script])
            .output()
            .unwrap();
        assert_held(
            out,
            &format!("{policy}: host socket or session variable exposed"),
        );
    }
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn escape_attempts_fail() {
    let f = Fixture::new();
    // No mounting, no writes to system dirs or kernel settings, no shadow file,
    // no regaining privileges through setuid binaries.
    let script = "mkdir -p /tmp/m; mount -t tmpfs none /tmp/m 2>/dev/null && exit 10; \
                  touch /usr/incog-escape 2>/dev/null && exit 11; \
                  echo 1 > /proc/sys/kernel/sysrq 2>/dev/null && exit 12; \
                  cat /etc/shadow 2>/dev/null && exit 13; \
                  test \"$(id -u)\" != 0 || exit 14; \
                  grep -q '^NoNewPrivs:[[:space:]]*1' /proc/self/status || exit 15; exit 0";
    for policy in ["private", "project", "restricted"] {
        assert_held(
            f.probe(policy, script),
            &format!("{policy}: escape attempt succeeded"),
        );
    }
    assert!(!std::path::Path::new("/usr/incog-escape").exists());
}

extern "C" {
    #[link_name = "getuid"]
    fn libc_getuid() -> u32;
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn agent_preset_cannot_reach_local_services() {
    let f = Fixture::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let probe = format!(
        "exec 3<>/dev/tcp/127.0.0.1/{port} 2>/dev/null && exit 10; test -e \"$HOME/.ssh\" && exit 11; exit 0"
    );
    let out = f
        .command()
        .args(["--policy", "agent", "run", "--", "/bin/bash", "-c", &probe])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.contains("Landlock") && stderr.contains("network") {
        eprintln!("skipped: kernel cannot enforce restricted network ({stderr})");
        return;
    }
    assert_held(out, "agent: reached a local service or saw ~/.ssh");
    // Control: the same probe connects under `project`, so the block is the policy's.
    let control = f
        .command()
        .args([
            "--policy",
            "project",
            "run",
            "--",
            "/bin/bash",
            "-c",
            &probe,
        ])
        .output()
        .unwrap();
    assert_eq!(control.status.code(), Some(10), "control could not connect");
    drop(listener);
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn concurrent_starts_do_not_sweep_each_others_homes() {
    // Every start runs a recovery sweep; it used to delete the temporary home
    // of a session that had created it but was not in the database yet.
    let f = Fixture::new();
    for round in 0..3 {
        let children: Vec<_> = (0..10)
            .map(|_| {
                f.command()
                    .args(["run", "--", "/bin/sh", "-c", "sleep 1"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for child in children {
            let out = child.wait_with_output().unwrap();
            assert!(
                out.status.success(),
                "round {round}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn allow_domains_permits_listed_hosts_only_through_the_proxy() {
    let f = Fixture::new();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for mut conn in listener.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let _ = conn.read(&mut buf);
            let _ = conn.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
            );
        }
    });
    f.write_policy(
        "hosts",
        &format!(
            "[network]\nmode = \"restricted\"\nallow_domains = [\"127.0.0.1\"]\nallow_tcp_ports = [{port}]\n"
        ),
    );
    // Through the proxy: the listed host answers. Directly: no route at all.
    // Unlisted hosts get the proxy's 403. No DNS inside the session.
    let probe = format!(
        "test \"$(NO_PROXY= no_proxy= curl -s http://127.0.0.1:{port}/)\" = hello || exit 10; \
         curl -s --noproxy '*' --max-time 3 http://127.0.0.1:{port}/ && exit 11; \
         test \"$(curl -s -o /dev/null -w '%{{http_code}}' http://example.com/)\" = 403 || exit 12; \
         getent hosts example.com >/dev/null && exit 13; exit 0"
    );
    let out = f.probe("hosts", &probe);
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert_held(out, "allow_domains: proxy did not filter as listed");
    assert!(
        stderr.contains("network blocked by policy: example.com:80"),
        "no blocked report: {stderr}"
    );
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn ssh_accepts_the_system_config_inside_sessions() {
    // Root-owned /etc/ssh/ssh_config.d includes show as `nobody` in the user
    // namespace; ssh used to exit with "Bad owner or permissions" on them.
    if !std::path::Path::new("/usr/bin/ssh").exists() {
        eprintln!("skipped: no ssh");
        return;
    }
    let f = Fixture::new();
    assert_held(
        f.probe("private", "ssh -G example.com >/dev/null"),
        "private: ssh rejected the system config",
    );
}

#[test]
#[ignore = "requires bubblewrap, gpg and built incog binaries"]
fn gpg_agent_forwarding_signs_commits_but_cannot_export_keys() {
    if !std::path::Path::new("/usr/bin/gpg").exists() {
        eprintln!("skipped: no gpg");
        return;
    }
    let f = Fixture::new();
    // A throwaway host keyring; gpg sockets need a short path.
    let gnupg = tempfile::Builder::new()
        .prefix("ig")
        .tempdir_in("/tmp")
        .unwrap();
    std::fs::set_permissions(gnupg.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let gpg = |args: &[&str]| {
        Command::new("gpg")
            .env("GNUPGHOME", gnupg.path())
            .args(args)
            .output()
            .unwrap()
    };
    let made = gpg(&[
        "--batch",
        "--passphrase",
        "",
        "--quick-gen-key",
        "Incog Test <test@example.invalid>",
        "ed25519",
        "sign",
        "never",
    ]);
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let listing = String::from_utf8(gpg(&["--list-keys", "--with-colons"]).stdout).unwrap();
    let key = listing
        .lines()
        .find_map(|l| l.strip_prefix("fpr:::::::::"))
        .unwrap()
        .trim_end_matches(':')
        .to_string();
    let incog = |args: &[&str]| {
        f.command()
            .env("GNUPGHOME", gnupg.path())
            .args(args)
            .output()
            .unwrap()
    };
    assert_held(
        incog(&["profile", "create", "signer", "--gpg-agent"]),
        "create",
    );
    assert_held(
        incog(&[
            "profile",
            "update",
            "signer",
            "--git-name",
            "Incog Test",
            "--git-email",
            "test@example.invalid",
            "--git-signing-key",
            &key,
            "--sign-commits",
        ]),
        "update",
    );
    let out = incog(&[
        "--profile", "signer", "run", "--", "/bin/sh", "-c",
        "cd \"$(mktemp -d)\" && git init -q && git commit -q --allow-empty -m s || exit 10; \
         git log --show-signature -1 2>&1 | grep -q 'Good signature' || exit 11; \
         gpg --batch --export-secret-keys -a 2>/dev/null | grep -q PRIVATE && exit 12; echo SIGNED-OK; exit 0",
    ]);
    let _ = Command::new("gpgconf")
        .env("GNUPGHOME", gnupg.path())
        .args(["--kill", "gpg-agent"])
        .output();
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("SIGNED-OK"),
        "probe did not run"
    );
    assert_held(out, "gpg agent: commit not signed, or secret key exported");
}

#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn posix_shells_get_the_session_badge_through_env() {
    if !std::path::Path::new("/usr/bin/dash").exists() {
        eprintln!("skipped: no dash");
        return;
    }
    let f = Fixture::new();
    let out = f
        .command()
        .args([
            "--temporary",
            "run",
            "--",
            "/usr/bin/dash",
            "-ic",
            "echo \"PS1=$PS1\"",
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success()
            && stdout.contains(" incognito ")
            && stdout.contains("incog: incognito"),
        "dash prompt has no badge: {stdout:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Blocking `unshare` is not enough: `clone(CLONE_NEWUSER)` and `clone3` also
/// create namespaces, and a nested user namespace reaches kernel code (nftables
/// and others) behind many privilege escalations. io_uring is closed too.
#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn hardened_policies_block_nested_namespaces_and_io_uring() {
    if Command::new("python3").arg("-V").output().is_err() {
        eprintln!("skipped: python3 not installed");
        return;
    }
    let f = Fixture::new();
    let probe = r#"
import ctypes, os, struct, sys
libc = ctypes.CDLL(None, use_errno=True)
L = ctypes.c_long
NEWUSER, NEWNET, SIGCHLD = 0x10000000, 0x40000000, 17
def forked(r, name):
    if r == 0:
        os._exit(0)
    if r > 0:
        os.waitpid(r, 0)
        sys.exit(name + " created a namespace")
for flags in (NEWUSER, NEWNET, NEWUSER | NEWNET):
    forked(libc.syscall(L(56), L(flags | SIGCHLD), L(0), L(0), L(0), L(0)), "clone")
args = ctypes.create_string_buffer(struct.pack("8Q", NEWUSER, 0, 0, 0, SIGCHLD, 0, 0, 0), 64)
forked(libc.syscall(L(435), args, L(64)), "clone3")
if libc.syscall(L(425), L(1), L(0)) >= 0 or ctypes.get_errno() != 1:
    sys.exit("io_uring_setup reachable")
# Ordinary process creation still works (fork, threads, subprocesses).
import subprocess, threading
t = threading.Thread(target=lambda: None); t.start(); t.join()
sys.exit(subprocess.run(["true"]).returncode)
"#;
    for policy in ["project", "restricted"] {
        let out = f
            .command()
            .args(["--policy", policy, "run", "--", "python3", "-c", probe])
            .output()
            .unwrap();
        assert_held(out, &format!("{policy}: namespace or io_uring escape"));
    }
}

/// Closing the terminal window (SIGHUP) or `kill` (SIGTERM) must still end
/// the session cleanly: sandbox gone, temporary home deleted, no history row.
#[test]
#[ignore = "requires bubblewrap and built incog binaries"]
fn hangup_and_sigterm_still_clean_up_the_session() {
    let f = Fixture::new();
    for (signal, name) in [(1, "hup"), (15, "term")] {
        let marker = f.project.join(format!("home-{name}"));
        let script = format!(
            "echo \"$HOME\" > {}; echo data > \"$HOME/notes\"; exec sleep 60",
            marker.display()
        );
        let mut child = f
            .command()
            .args(["--policy", "private", "run", "--name", name, "--"])
            .args(["/bin/sh", "-c", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut home = String::new();
        for _ in 0..100 {
            home = std::fs::read_to_string(&marker).unwrap_or_default();
            if !home.trim().is_empty() && PathBuf::from(home.trim()).join("notes").exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let home = PathBuf::from(home.trim());
        assert!(home.join("notes").exists(), "{name}: session did not start");
        unsafe { libc_kill(child.id() as i32, signal) };
        let started = std::time::Instant::now();
        let _ = child.wait();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "{name}: supervisor did not stop the sandbox"
        );
        assert!(!home.exists(), "{name}: temporary home left on disk");
        let listed = f.command().args(["sessions", "--all"]).output().unwrap();
        let listed = String::from_utf8_lossy(&listed.stdout);
        assert!(
            !listed.contains(&format!("name={name}")),
            "{name}: incognito session left a row: {listed}"
        );
    }
}

extern "C" {
    #[link_name = "kill"]
    fn libc_kill(pid: i32, sig: i32) -> i32;
}
