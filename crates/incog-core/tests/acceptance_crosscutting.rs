//! Cross-cutting acceptance: AC-014 (no output persistence), NFR-001 (session start latency).

use std::path::PathBuf;
use std::time::Instant;

use incog_core::{CreateSessionRequest, SessionService};
use incog_policy::load_policy_by_name;
use incog_sandbox::bubblewrap::{bubblewrap_path, bubblewrap_smoke, incog_exec_path};
use incog_storage::{data_dir, SessionStore};
use rusqlite::Connection;

const NFR001_BUDGET_MS: u128 = 500;

macro_rules! sandbox_test {
    ($name:ident $body:block) => {
        #[test]
        #[ignore = "requires bubblewrap + user namespaces"]
        fn $name() $body
    };
}

fn ensure_sandbox() {
    let exec = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

fn run_private_ephemeral(script: &str) -> i32 {
    let policy = load_policy_by_name("private").expect("policy");
    SessionService::new()
        .create(CreateSessionRequest {
            temporary: true,
            shell: Some("/usr/bin/sh".into()),
            policy,
            policy_name: "private".into(),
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
    ac014_terminal_output_not_persisted {
        ensure_sandbox();
        let token = format!("INCOG_AC014_{}", uuid::Uuid::new_v4());
        let script = format!("printf '%s' '{token}'");
        assert_eq!(run_private_ephemeral(&script), 0);

        let db_path = data_dir().join("incog.db");
        let db_bytes = std::fs::read(&db_path).unwrap_or_default();
        let db_text = String::from_utf8_lossy(&db_bytes);
        assert!(
            !db_text.contains(&token),
            "session DB must not store terminal output"
        );

        let store = SessionStore::open_default().expect("store");
        let recent = store.list_recent(20).expect("recent");
        for row in recent {
            assert!(!row.shell.contains(&token));
            assert!(!row.id.contains(&token));
        }

        if let Ok(entries) = std::fs::read_dir(data_dir()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("log") {
                    let body = std::fs::read_to_string(&path).unwrap_or_default();
                    assert!(!body.contains(&token), "log files must not capture output");
                }
            }
        }
    }
}

#[test]
fn ac014_session_schema_has_no_transcript_columns() {
    let db_path = data_dir().join("incog.db");
    if !db_path.exists() {
        return;
    }
    let conn = Connection::open(&db_path).expect("open db");
    let mut stmt = conn.prepare("PRAGMA table_info(sessions)").expect("pragma");
    let forbidden = [
        "stdout",
        "stderr",
        "transcript",
        "command_log",
        "shell_input",
        "output",
    ];
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .expect("rows");
    for name in rows.flatten() {
        let lower = name.to_lowercase();
        assert!(
            !forbidden.iter().any(|f| lower.contains(f)),
            "sessions table must not persist shell I/O (found column {name})"
        );
    }
}

sandbox_test! {
    nfr001_ephemeral_true_start_under_500ms {
        ensure_sandbox();
        let policy = load_policy_by_name("private").expect("policy");
        let start = Instant::now();
        let result = SessionService::new()
            .create(CreateSessionRequest {
                temporary: true,
                shell: None,
                policy,
                policy_name: "private".into(),
                profile_name: None,
                run_command: Some(vec!["/bin/true".into()]),
                name: None,
                max_age_secs: None,
                idle_timeout_secs: None,
            })
            .expect("session");
        let elapsed = start.elapsed();
        assert_eq!(result.exit_code, 0);
        assert!(
            elapsed.as_millis() <= NFR001_BUDGET_MS,
            "ephemeral session with /bin/true took {}ms (budget {NFR001_BUDGET_MS}ms)",
            elapsed.as_millis()
        );
    }
}
