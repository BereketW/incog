//! Acceptance tests for milestones 1–3 (bubblewrap + unprivileged user namespaces + `incog-exec`).
//!
//! **Ignored by default** so `cargo test --workspace` succeeds on hosts without sandboxes.
//! When bubblewrap works (`incog doctor` → `bwrap_runtime: ok`):
//!
//! ```bash
//! cargo build --bins
//! cargo test -p incog-core --test acceptance_m1_m3 -- --include-ignored --test-threads=1
//! ```

macro_rules! sandbox_test {
    ($(#[$meta:meta])* $name:ident $body:block) => {
        #[test]
        #[ignore = "requires bubblewrap + user namespaces (see incog doctor; cargo test -- --include-ignored)"]
        $(#[$meta])*
        fn $name() $body
    };
}

use incog_core::{CreateSessionRequest, SessionService};
use incog_domain::ids::PolicyId;
use incog_domain::policy::{FilesystemDefault, SecurityPolicy};
use incog_policy::load_policy_by_name;
use incog_sandbox::bubblewrap::{bubblewrap_path, bubblewrap_smoke, incog_exec_path};

/// Marker files live under the crate dir (always bind-mounted for private policy).
fn marker_path(suffix: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!(".incog-{suffix}-{}.txt", std::process::id()))
}

fn wire_incog_exec_for_tests() {
    let exec = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug/incog-exec")
        .canonicalize()
        .ok();
    if let Some(exec) = exec {
        if exec.is_file() {
            // SAFETY: test setup only, single-threaded.
            unsafe { std::env::set_var("INCOG_EXEC", &exec) };
        }
    }
}

/// Same checks as `incog doctor` / `incog --temporary`.
fn ensure_sandbox() {
    wire_incog_exec_for_tests();
    if bubblewrap_path().is_none() {
        panic!("bwrap not found; install bubblewrap");
    }
    if incog_exec_path().is_none() {
        panic!("incog-exec missing; run `cargo build --bins`");
    }
    if let Err(reason) = bubblewrap_smoke() {
        panic!("sandbox required for acceptance tests: {reason}");
    }
}

sandbox_test! {
    ac000_bwrap_host_requirements {
        ensure_sandbox();
    }
}

sandbox_test! {
    ac002_ephemeral_shell_runs {
    ensure_sandbox();
    let service = SessionService::new();
    let result = service
        .create(CreateSessionRequest {
            temporary: true,
            shell: Some("/usr/bin/sh".into()),
            policy: load_policy_by_name("private").expect("private policy"),
            policy_name: "private".into(),
            profile_name: None,
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), "exit 0".into()]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .expect("session");
    assert_eq!(result.exit_code, 0);
    }
}

sandbox_test! {
    ac003_history_not_host_file {
    ensure_sandbox();
    let host_hist = format!(
        "{}/.bash_history",
        std::env::var("HOME").expect("HOME")
    );
    let marker = marker_path("test-hist");
    let script = format!(
        "printf '%s' \"$HISTFILE\" > '{}'; test ! -f '{host_hist}' || exit 2",
        marker.display()
    );
    let service = SessionService::new();
    let result = service
        .create(CreateSessionRequest {
            temporary: true,
            shell: Some("/usr/bin/sh".into()),
            policy: load_policy_by_name("private").unwrap(),
            policy_name: "private".into(),
            profile_name: None,
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), script]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .unwrap();
    assert_eq!(result.exit_code, 0);
    let histfile = std::fs::read_to_string(&marker).unwrap();
    let _ = std::fs::remove_file(&marker);
    assert_eq!(histfile, "/dev/null");
    }
}

sandbox_test! {
    ac004_ephemeral_home_not_host {
    ensure_sandbox();
    let host_home = std::env::var("HOME").unwrap();
    let marker = marker_path("test-home");
    let script = format!("printf '%s' \"$HOME\" > '{}'", marker.display());
    let result = SessionService::new()
        .create(CreateSessionRequest {
            temporary: true,
            shell: Some("/usr/bin/sh".into()),
            policy: load_policy_by_name("private").unwrap(),
            policy_name: "private".into(),
            profile_name: None,
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), script]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .expect("session");
    assert_eq!(result.exit_code, 0);
    let session_home = std::fs::read_to_string(&marker).expect("marker");
    let _ = std::fs::remove_file(&marker);
    assert_ne!(session_home.trim(), host_home);
    }
}

sandbox_test! {
    ac005_temp_home_removed_after_exit {
    ensure_sandbox();
    let marker = marker_path("test-path");
    let script = format!("printf '%s' \"$HOME\" > '{}'", marker.display());
    let result = SessionService::new()
        .create(CreateSessionRequest {
            temporary: true,
            shell: Some("/usr/bin/sh".into()),
            policy: load_policy_by_name("private").unwrap(),
            policy_name: "private".into(),
            profile_name: None,
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), script]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .expect("session");
    assert_eq!(result.exit_code, 0);
    let session_home = std::fs::read_to_string(&marker).expect("marker");
    let _ = std::fs::remove_file(&marker);
    assert!(
        !std::path::Path::new(&session_home.trim()).exists(),
        "ephemeral home should be removed: {session_home}"
    );
    }
}

sandbox_test! {
    ac009_restricted_cannot_read_host_ssh {
    ensure_sandbox();
    let host_home = std::env::var("HOME").unwrap();
    let ssh_dir = format!("{host_home}/.ssh");
    if !std::path::Path::new(&ssh_dir).exists() {
        eprintln!("skip: no host ~/.ssh to test");
        return;
    }
    let script = format!(
        "test -e '{ssh_dir}' && test -r '{ssh_dir}' && exit 1; exit 0"
    );
    let result = SessionService::new()
        .create(CreateSessionRequest {
            temporary: true,
            shell: Some("/usr/bin/sh".into()),
            policy: load_policy_by_name("restricted").unwrap(),
            policy_name: "restricted".into(),
            profile_name: None,
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), script]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .unwrap();
    assert_eq!(result.exit_code, 0, "restricted session must not read ~/.ssh");
    }
}

#[allow(dead_code)]
fn fallback_private() -> SecurityPolicy {
    SecurityPolicy {
        id: PolicyId::new_v4(),
        name: "private".into(),
        filesystem_default: FilesystemDefault::Allow,
        filesystem_rules: vec![],
        network_disabled: false,
        no_new_privileges: true,
        allow_ssh_agent: false,
        allow_gpg_agent: false,
        sanitize_host_env: true,
        enforce_landlock: incog_domain::policy::HardeningMode::Off,
        enforce_seccomp: incog_domain::policy::HardeningMode::Off,
        allowed_tcp_ports: None,
        allowed_domains: None,
        limits: Default::default(),
    }
}
