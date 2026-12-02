//! Integration isolation acceptance (FR-092): profiles, env, mounts, SSH.

use incog_core::{CreateSessionRequest, SessionService};
use incog_policy::load_policy_by_name;
use incog_profile::{testing::env_test_lock, ProfileStore};
use incog_sandbox::bubblewrap::{bubblewrap_path, bubblewrap_smoke, incog_exec_path};
use std::fs;
use tempfile::TempDir;

macro_rules! sandbox_test {
    ($name:ident $body:block) => {
        #[test]
        #[ignore = "requires bubblewrap + user namespaces"]
        fn $name() $body
    };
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

fn with_temp_profiles<F>(f: F)
where
    F: FnOnce(&TempDir),
{
    let _guard = env_test_lock();
    let tmp = TempDir::new().expect("tempdir");
    unsafe {
        std::env::set_var("XDG_DATA_HOME", tmp.path().join("data"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.path().join("config"));
    }
    f(&tmp);
}

fn run_profile_shell(profile: &str, script: &str) -> i32 {
    let policy = load_policy_by_name("private").expect("policy");
    SessionService::new()
        .create(CreateSessionRequest {
            temporary: false,
            shell: Some("/usr/bin/sh".into()),
            policy,
            policy_name: "private".into(),
            profile_name: Some(profile.into()),
            run_command: Some(vec!["/usr/bin/sh".into(), "-c".into(), script.into()]),
            name: None,
            max_age_secs: None,
            idle_timeout_secs: None,
        })
        .map(|r| r.exit_code)
        .unwrap_or(1)
}

sandbox_test! {
    two_profiles_isolated_claude_and_git_config {
        ensure_sandbox();
        with_temp_profiles(|_tmp| {
            ProfileStore::create("alpha", Some("a".into())).expect("alpha");
            ProfileStore::create("beta", Some("b".into())).expect("beta");

            let alpha_home = ProfileStore::home_path("alpha");
            let beta_home = ProfileStore::home_path("beta");
            fs::create_dir_all(alpha_home.join(".config/claude")).unwrap();
            fs::create_dir_all(beta_home.join(".config/claude")).unwrap();
            fs::write(alpha_home.join(".config/claude/secret"), "ALPHA").unwrap();
            fs::write(beta_home.join(".config/claude/secret"), "BETA").unwrap();

            let alpha_secret = alpha_home.join(".config/claude/secret");
            let beta_script = format!(
                "test -z \"$CLAUDE_CONFIG_DIR\" && exit 10; \
                 test \"$(cat \"$CLAUDE_CONFIG_DIR/secret\")\" = BETA || exit 11; \
                 test -r '{}' && exit 12; \
                 test \"$(cat \"$GIT_CONFIG_GLOBAL\")\" != \"\" -o -f \"$GIT_CONFIG_GLOBAL\"; \
                 exit 0",
                alpha_secret.display()
            );
            assert_eq!(
                run_profile_shell("beta", &beta_script),
                0,
                "beta must use its own CLAUDE_CONFIG_DIR and not read alpha secrets"
            );

            let alpha_script = format!(
                "test \"$(cat \"$CLAUDE_CONFIG_DIR/secret\")\" = ALPHA || exit 20; \
                 test -r '{}' && exit 21; \
                 exit 0",
                beta_home.join(".config/claude/secret").display()
            );
            assert_eq!(
                run_profile_shell("alpha", &alpha_script),
                0,
                "alpha must not read beta secrets"
            );
        });
    }
}

sandbox_test! {
    ephemeral_claude_and_codex_env_under_session_home {
        ensure_sandbox();
        with_temp_profiles(|_tmp| {
            let policy = load_policy_by_name("private").expect("policy");
            let script = r#"
    test -n "$CLAUDE_CONFIG_DIR" || exit 1
    test -n "$CODEX_HOME" || exit 2
    echo "$CLAUDE_CONFIG_DIR" | grep -q '.config/claude' || exit 3
    echo "$CODEX_HOME" | grep -q '.codex' || exit 4
    exit 0
    "#;
            let code = SessionService::new()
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
                .map(|r| r.exit_code);
            assert!(matches!(code, Ok(0)), "ephemeral session must scope tool config under temp HOME: {code:?}");
        });
    }
}

sandbox_test! {
    ssh_agent_not_forwarded_in_profile {
        ensure_sandbox();
        with_temp_profiles(|_tmp| {
            ProfileStore::create("ssh-test", None).expect("create");
            unsafe {
                std::env::set_var("SSH_AUTH_SOCK", "/tmp/fake-incog-integration-agent");
            }
            let script = "test -z \"$SSH_AUTH_SOCK\" || exit 1";
            assert_eq!(
                run_profile_shell("ssh-test", script),
                0,
                "SSH agent must not forward without allow_ssh_agent"
            );
        });
    }
}

#[test]
fn inspect_parse_tool_names() {
    use incog_adapters::parse_tool_name;
    use incog_adapters::IntegrationId;
    assert_eq!(parse_tool_name("claude"), Some(IntegrationId::ClaudeCode));
    assert_eq!(parse_tool_name("codex"), Some(IntegrationId::Codex));
}
