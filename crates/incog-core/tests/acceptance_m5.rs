//! Milestone 5 security acceptance (AC-010, AC-011). Requires bubblewrap.

use std::path::PathBuf;

use incog_core::{CreateSessionRequest, SessionService};
use incog_policy::load_policy_by_name;
use incog_sandbox::bubblewrap::{bubblewrap_path, bubblewrap_smoke, incog_exec_path};

macro_rules! sandbox_test {
    ($name:ident $body:block) => {
        #[test]
        #[ignore = "requires bubblewrap + user namespaces"]
        fn $name() $body
    };
}

fn marker_path(suffix: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(".incog-m5-{suffix}.txt"))
}

fn ensure_sandbox() {
    let exec = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/debug/incog-exec")
        .canonicalize()
        .ok();
    if let Some(exec) = exec {
        if exec.is_file() {
            unsafe { std::env::set_var("INCOG_EXEC", &exec) };
        }
    }
    bubblewrap_smoke().expect("bubblewrap smoke");
    assert!(bubblewrap_path().is_some());
    assert!(incog_exec_path().is_some());
}

fn run_shell(policy: &str, temporary: bool, script: &str) -> i32 {
    let policy_obj = load_policy_by_name(policy).expect("policy");
    SessionService::new()
        .create(CreateSessionRequest {
            temporary,
            shell: Some("/usr/bin/sh".into()),
            policy: policy_obj,
            policy_name: policy.into(),
            profile_name: None,
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), script.into()]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .map(|r| r.exit_code)
        .unwrap_or(1)
}

sandbox_test! {
    ac010_no_host_ssh_agent_by_default {
        ensure_sandbox();
        let marker = marker_path("ssh-agent");
        let script = format!(
            "test -z \"$SSH_AUTH_SOCK\" && printf ok > '{}' || exit 1",
            marker.display()
        );
        unsafe {
            std::env::set_var("SSH_AUTH_SOCK", "/tmp/fake-agent.sock");
        }
        assert_eq!(run_shell("restricted", true, &script), 0);
        let body = std::fs::read_to_string(&marker).unwrap();
        assert_eq!(body, "ok");
        let _ = std::fs::remove_file(&marker);
    }
}

sandbox_test! {
    ac011_sensitive_host_env_not_inherited {
        ensure_sandbox();
        let marker = marker_path("secret");
        let script = format!(
            "test -z \"$HOST_LEAK_TEST_SECRET\" && printf ok > '{}' || exit 1",
            marker.display()
        );
        unsafe {
            std::env::set_var("HOST_LEAK_TEST_SECRET", "must-not-appear");
        }
        assert_eq!(run_shell("private", true, &script), 0);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "ok");
        let _ = std::fs::remove_file(&marker);
    }
}

sandbox_test! {
    restricted_disables_network_namespace {
        ensure_sandbox();
        let marker = marker_path("net");
        let script = format!(
            "test -r /proc/net/dev || exit 1; test $(sed -n '3,$p' /proc/net/dev | wc -l) -eq 1 || exit 2; grep -q 'lo:' /proc/net/dev || exit 3; printf ok > '{}'",
            marker.display()
        );
        assert_eq!(run_shell("restricted", true, &script), 0);
        let _ = std::fs::remove_file(&marker);
    }
}
