//! Milestone 4 acceptance (profiles). Ignored unless bubblewrap works.

use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use incog_core::{create_profile, CreateSessionRequest, SessionService};
use incog_policy::load_policy_by_name;
use incog_profile::ProfileLock;
use incog_sandbox::bubblewrap::{bubblewrap_path, bubblewrap_smoke, incog_exec_path};
use tempfile::TempDir;

macro_rules! sandbox_test {
    ($name:ident $body:block) => {
        #[test]
        #[ignore = "requires bubblewrap + user namespaces (see incog doctor; cargo test -- --include-ignored)"]
        fn $name() $body
    };
}

/// Marker files under the crate dir (bind-mounted for `private` policy).
fn marker_path(suffix: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!(".incog-m4-{suffix}-{}.txt", std::process::id()))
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
    assert!(bubblewrap_path().is_some(), "bwrap missing");
    assert!(
        incog_exec_path().is_some(),
        "incog-exec missing; cargo build --bins"
    );
    bubblewrap_smoke().expect("bubblewrap smoke");
}

fn with_isolated_profiles<F: FnOnce()>(f: F) {
    let _guard = incog_profile::testing::env_test_lock();
    let tmp = TempDir::new().expect("tmpdir");
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", tmp.path().join("config"));
        std::env::set_var("XDG_DATA_HOME", tmp.path().join("data"));
    }
    create_profile("work", None).expect("work");
    create_profile("personal", None).expect("personal");
    f();
}

fn run_profile_markers(
    profile: &str,
    home_marker: &std::path::Path,
    hist_marker: Option<&std::path::Path>,
) -> i32 {
    let script = if let Some(hist) = hist_marker {
        format!(
            "printf '%s' \"$HOME\" > '{}'; printf '%s' \"$HISTFILE\" > '{}'",
            home_marker.display(),
            hist.display()
        )
    } else {
        format!("printf '%s' \"$HOME\" > '{}'", home_marker.display())
    };
    SessionService::new()
        .create(CreateSessionRequest {
            temporary: false,
            shell: Some("/usr/bin/sh".into()),
            policy: load_policy_by_name("private").expect("policy"),
            policy_name: "private".into(),
            profile_name: Some(profile.into()),
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), script]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .map(|r| r.exit_code)
        .unwrap_or(1)
}

sandbox_test! {
    ac007_two_profiles_concurrently {
        ensure_sandbox();
        with_isolated_profiles(|| {
            let marker_work = marker_path("home-work");
            let marker_personal = marker_path("home-personal");
            let (tx, rx) = mpsc::channel();
            thread::scope(|scope| {
                scope.spawn(|| {
                    let code = run_profile_markers("work", &marker_work, None);
                    tx.send(("work", code)).ok();
                });
                scope.spawn(|| {
                    let code = run_profile_markers("personal", &marker_personal, None);
                    tx.send(("personal", code)).ok();
                });
            });
            let mut codes = Vec::new();
            for _ in 0..2 {
                codes.push(rx.recv().unwrap());
            }
            assert!(codes.iter().all(|(_, c)| *c == 0), "both profiles must run: {codes:?}");
            let home_work = std::fs::read_to_string(&marker_work).unwrap();
            let home_personal = std::fs::read_to_string(&marker_personal).unwrap();
            assert_ne!(home_work.trim(), home_personal.trim());
            let _ = std::fs::remove_file(&marker_work);
            let _ = std::fs::remove_file(&marker_personal);
        });
    }
}

sandbox_test! {
    ac008_independent_shell_history_paths {
        ensure_sandbox();
        with_isolated_profiles(|| {
            let hist_work = marker_path("hist-work");
            let hist_personal = marker_path("hist-personal");
            let home_work = marker_path("noop-work");
            let home_personal = marker_path("noop-personal");
            assert_eq!(
                run_profile_markers("work", &home_work, Some(&hist_work)),
                0
            );
            assert_eq!(
                run_profile_markers("personal", &home_personal, Some(&hist_personal)),
                0
            );
            let h1 = std::fs::read_to_string(&hist_work).unwrap();
            let h2 = std::fs::read_to_string(&hist_personal).unwrap();
            assert_ne!(h1, h2);
            assert!(h1.contains(".bash_history"));
            assert!(h1.contains("work"));
            assert!(h2.contains("personal"));
            for p in [&hist_work, &hist_personal, &home_work, &home_personal] {
                let _ = std::fs::remove_file(p);
            }
        });
    }
}

sandbox_test! {
    ac048_profile_collision_prevention {
        ensure_sandbox();
        with_isolated_profiles(|| {
            let _first = ProfileLock::try_acquire("work", "session-a").expect("lock a");
            let second = ProfileLock::try_acquire("work", "session-b");
            assert!(second.is_err(), "second writable session must not take lock");
        });
    }
}
