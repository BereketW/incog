# SRS traceability

Where each requirement of `srs.md` is implemented and how it is checked. Audited against the code on 2026-12-02 (after 0.1.5). Tests named here live in `crates/incog-core/tests/` unless a crate is given; "manual" means checked by hand as described, not by an automated test.

Status: **done**: implemented and checked. **done (doc)**: the requirement is documentation. **partial**: see the note.

## 4.1 Core CLI

| Req | Status | Where / how checked |
|---|---|---|
| FR-001 entry point | done | `incog` binary (`crates/incog-cli`) |
| FR-002 one-command session | done | bare `incog`; `ac002_ephemeral_shell_runs` |
| FR-003 three session types | done | incognito (`--temporary`, default), profile (`--profile`), restricted (`--policy restricted`) |
| FR-004 shell selection | done | `--shell`; `run_shell` (m5) |
| FR-005 default shell detection | done | `$SHELL` / passwd, `[general] default_shell` |
| FR-006 run a command | done | `incog run -- …`; used by most acceptance tests |
| FR-007 help | done | clap help on every command; `docs/user/cli.md` generated from it |
| FR-008 version | done | `incog version` prints Incog and bubblewrap versions |
| FR-009 capability detection | done | backend `validate` before launch; `ac000_bwrap_host_requirements` |
| FR-010 doctor | done | `incog doctor` (bwrap, namespaces, Landlock ABI, seccomp, network rules, systemd scope, shells, sockets) |

## 4.2 Session management

| Req | Status | Where / how checked |
|---|---|---|
| FR-011 unique id | done | UUID v4 `SessionId` |
| FR-012 concurrent sessions | done | `ac007_two_profiles_concurrently`, `concurrent_starts_do_not_sweep_each_others_homes` |
| FR-013 listing fields | done | `incog sessions`: id, name, profile, shell, type, time, cwd, state |
| FR-014 terminate | done | `incog close <id|prefix|name>`; `close_terminates_tracked_sandbox_and_cleans_home` |
| FR-015 cleanup | done | `ac005_temp_home_removed_after_exit` |
| FR-016 lifecycle states | done | creating → validating → preparing → running → terminating → cleaning → completed/failed/interrupted (`incog-session`); `starting/running/terminating/cleaning/...` stored and shown; storage test `session_is_starting_until_its_process_exists` |
| FR-017 naming | done | `--name`; `named_project_sessions_can_be_listed_inspected_and_closed` |
| FR-018 metadata | done | SQLite `sessions` + `session_resources` (schema v2) |
| FR-019 cleanup policies | done | `cleanup_on_exit`, `max_session_age`, `idle_timeout`; `config_versions_defaults_and_cleanup_options` |
| FR-020 orphan detection | done | `incog recover`, start-up sweep; `incog-cleanup` tests |
| FR-021 safe cleanup | done | ownership marker required; `deletion_requires_ownership_and_stale_lock_files_do_not_block` |

## 4.3 Incognito

| Req | Status | Where / how checked |
|---|---|---|
| FR-022 temporary session | done | `ac002_ephemeral_shell_runs` |
| FR-023 temporary home | done | `ac004_ephemeral_home_not_host` |
| FR-024 temporary storage | done | private `/tmp` in the sandbox; `restricted_executes_system_tools_and_writes_temporary_storage` |
| FR-025 history isolation | done | `ac003_history_not_host_file` |
| FR-026 scrollback policy | done (doc) | disclosure printed at start; `docs/user/threat-model.md`; kitty integration styles the window only |
| FR-027 temporary config | done | XDG dirs inside the temporary home |
| FR-028 env allowlist | done | `ac011_sensitive_host_env_not_inherited` |
| FR-029 expiry | done | `--max-age`, `--idle-timeout`; `max_age_closes_the_session_and_cleans_up`; idle checked manually in a pty |
| FR-030 cleanup on exit | done | `ac005_temp_home_removed_after_exit` |
| FR-031 cleanup verification | done | `cleanup_if_owned` checks the path is gone; result stored as `cleanup_state` |
| FR-032 interrupted sessions | done | `incog recover`; `incognito_failure_removes_home_and_leaves_no_history` |
| FR-033 no ephemeral history | done | row deleted after cleanup unless `persist_ephemeral_metadata`; storage test `temporary_home_is_tracked_as_a_resource` |
| FR-034 privacy disclosure | done | printed for every incognito session (`show_ephemeral_disclaimer`) |

## 4.4 Identity profiles

| Req | Status | Where / how checked |
|---|---|---|
| FR-035–FR-036 create/list/show/update/edit/delete | done | `incog profile …` |
| FR-037–FR-038 own config and home | done | `~/.config/incog/profiles/NAME.toml`, `~/.local/share/incog/profiles/NAME` (0700); `profile_and_session_data_are_owner_only` |
| FR-039 credential isolation | done | `two_profiles_isolated_claude_and_git_config` |
| FR-040 concurrent identities | done | `ac007_two_profiles_concurrently` |
| FR-041 selection | done | `--profile` |
| FR-042, FR-071 profile env | done | `incog profile update --env`; `incog profile env` |
| FR-043 shell startup files | done | per-profile `.zshrc`/`.bashrc`/`config.fish`, `import-shell-config` |
| FR-044 external secret references | done | `credential add --env VAR -- COMMAND`; `incog-credentials` test `command_reference_puts_secret_only_in_env`; manual: not in logs or on disk |
| FR-045 explicit import | done | `credential add --file … --import` |
| FR-046 credential cleanup | done | command secrets live only in the session environment; file references are mounts that end with the session |
| FR-047 identity visibility | done | prompt badge, title, banner, `INCOG_PROFILE` |
| FR-048 collision prevention | done | profile lock; `ac048_profile_collision_prevention` |

## 4.5 Filesystem

| Req | Status | Where / how checked |
|---|---|---|
| FR-049, FR-060 mount namespace | done | bubblewrap |
| FR-050–FR-051, FR-053 ro/rw/project | done | policy rules, `--project`; `project_preset_sees_only_system_files_and_the_project` |
| FR-052 deny rules | done | `deny_rules_hide_paths_under_allow_by_default_policies` |
| FR-054 sensitive dirs | done | `ac009_restricted_cannot_read_host_ssh`, `default_home_and_binary_mounts_do_not_expose_host_secrets` |
| FR-055 path validation | done | canonicalisation in `incog-policy`; implicit-mount guard |
| FR-056 symlinks | done | `symlinks_do_not_reach_hidden_or_unmounted_paths` |
| FR-057, FR-097 preview | done | `--preview`, `incog policy inspect` |
| FR-058 host protection | done | `path_traversal_out_of_the_project_finds_nothing`, private `/dev` |

## 4.6 Process and namespaces

| Req | Status | Where / how checked |
|---|---|---|
| FR-059 user ns | done | `--unshare-user-try` |
| FR-061 PID ns | done | `host_processes_are_invisible_and_cannot_be_signalled` |
| FR-062 IPC ns | done | `--unshare-ipc` |
| FR-063, FR-082 network ns | done | `restricted_disables_network_namespace` |
| FR-064–FR-065 process tree, termination | done | supervisor PID, `close`; `close_terminates_tracked_sandbox_and_cleans_home` |
| FR-066 escape prevention | done | `escape_attempts_fail`, `host_abstract_unix_sockets_are_unreachable` |
| FR-067 no_new_privs | done | `escape_attempts_fail` checks `NoNewPrivs: 1` |
| FR-068 limits | done | `[limits]`; `open_file_limit_applies_and_unknown_limit_keys_fail`; process/memory caps checked manually |

## 4.7 Environment

| Req | Status | Where / how checked |
|---|---|---|
| FR-069–FR-070 allowlist, sensitive vars | done | `ac011_sensitive_host_env_not_inherited` |
| FR-072 safe inspection | done | `incog profile env` (secrets redacted) |
| FR-073 validation | done | `validate_env_entry`; `incog-profile` test `rejects_bad_env_tools_and_signing_format` |

## 4.8 Shells

| Req | Status | Where / how checked |
|---|---|---|
| FR-074 detection | done | `incog doctor` lists shells |
| FR-075 no host rc | done | profile/incognito homes carry their own rc files |
| FR-076 custom init | done | profile rc files, `incog profile edit` |
| FR-077–FR-078 history | done | `ac008_independent_shell_history_paths`, `ac003_history_not_host_file`; zsh/fish checked in a pty |
| FR-079 exit handling | done | supervisor waits for the shell, then cleans up |
| FR-080 compatibility | done | `docs/user/compatibility.md` (bash, zsh, fish checked) |

## 4.9 Network

| Req | Status | Where / how checked |
|---|---|---|
| FR-081 host / disabled / restricted / custom | done | `[network] mode`, `allow_tcp_ports`, `allow_domains`, `[defaults] network` |
| FR-083 restrictions | done | `restricted_network_allows_only_listed_tcp_ports`, `agent_preset_cannot_reach_local_services`, `allow_domains_permits_listed_hosts_only_through_the_proxy` |
| FR-084 DNS | done | resolver files bound for default-deny with network |
| FR-085 visibility | done | `--preview`, `policy inspect`, session banner |

## 4.10 Developer tools

| Req | Status | Where / how checked |
|---|---|---|
| FR-086, FR-093 generic tools | done | `incog profile tool`; adapter model in `incog-adapters` |
| FR-087–FR-088 Claude Code, Codex | done | `ephemeral_claude_and_codex_env_under_session_home` |
| FR-089 git incl. signing | done | `incog-adapters` git tests; signed commit verified manually |
| FR-090 SSH agent | done | `ssh_agent_socket_forwarded_only_when_policy_allows`, `profile_ssh_agent_switch_forwards_but_never_widens_restricted` |
| FR-091 capability detection | done | `incog integrations list/inspect` |
| FR-092 config separation | done | `two_profiles_isolated_claude_and_git_config` |

## 4.11 Policies

| Req | Status | Where / how checked |
|---|---|---|
| FR-094 presets | done | `standard`, `private`, `restricted`, `ephemeral`, `project`, `agent` (AI agent sandbox) |
| FR-095 customisation | done | TOML in `~/.config/incog/policies/` |
| FR-096 validation | done | `incog policy validate`; malformed policies rejected |
| FR-098 versioning | done | `version` field; newer files refused |
| FR-099 fail closed | done | `required_landlock_denies_payload_without_execute_grants`; restricted network and limits refuse to start when unenforceable |
| FR-100 degradation warning | done | best-effort hardening warns; doctor reports |

## 4.12 Logging

| Req | Status | Where / how checked |
|---|---|---|
| FR-101 structured events | done | `INCOG_LOG_FORMAT=json`; `errors_carry_id_operation_and_hint_and_json_events_are_emitted` |
| FR-102 redaction | done | redacting writer, `redact_text` |
| FR-103 audit metadata | done | sessions table incl. policy snapshot |
| FR-104 no input/output persisted | done | `ac014_terminal_output_not_persisted`, `ac014_session_schema_has_no_transcript_columns` |
| FR-105 debug mode | done | `--debug` with disclosure notice |

## 5 Non-functional

| Req | Status | Where / how checked |
|---|---|---|
| NFR-001 start < 500 ms | done | `nfr001_ephemeral_true_start_under_500ms`; `scripts/bench.sh`: median 73–89 ms |
| NFR-002–NFR-005 overhead | done | `scripts/bench.sh` (8.5 MB per supervisor; homes are not copies of `$HOME`) |
| NFR-006–NFR-009 reliability | done | state machine; failed starts marked failed; idempotent `recover`; `--die-with-parent` |
| NFR-010, NFR-021–NFR-022 local only | done | no network calls, no telemetry |
| NFR-011 no root | done | unprivileged bwrap |
| NFR-012 no silent weakening | done | see FR-099/100 |
| NFR-013 OS enforcement | done | namespaces, Landlock, seccomp |
| NFR-014–NFR-015 no shell interpolation | done | argv-only `Command` construction |
| NFR-016–NFR-017 least privilege | done | default policy is temporary home + read-only system |
| NFR-018, NFR-024 honest claims | done (doc) | `SECURITY.md`, threat model, disclosure |
| NFR-019 credential refs not logged | done | manual check with `--debug`; redaction |
| NFR-020 adversarial tests | done | `acceptance_security.rs` |
| NFR-023 ephemeral not persisted | done | see FR-033 |
| NFR-025–NFR-027 Linux, glibc, runtime detection | done | Ubuntu, Debian 12, Fedora 41, Arch checked; doctor |
| NFR-028 terminal-agnostic | done | core never depends on an emulator |
| NFR-029 shell/terminal docs | done | `docs/user/compatibility.md` |
| NFR-030–NFR-031 modular, replaceable backend | done | SAD layering; `SandboxBackend` trait |
| NFR-032 tests | done | unit, integration, security suites in CI |
| NFR-033 versioned formats | done | config/profile/policy `version`; DB `schema_version` |
| NFR-034 stable CLI, exit codes | done | `docs/development/cli-exit-codes.md` |

## Other sections

| Section | Status | Notes |
|---|---|---|
| 9 CLI commands | done | every listed command runs as written, incl. bare `policy validate` / `policy inspect` |
| 10 configuration | done | the 10.2 config and 10.4 policy examples load as written; runtime files in `$XDG_RUNTIME_DIR/incog` |
| 11 data model | done | sessions: profile_id, started_at, ended_at, cleanup_state, policy_snapshot; `session_resources`; profile created/updated; credential id/created_at. Policies are files: name is the id, `version` field, timestamps are the file's |
| 12 security architecture | done | layers 1–8; D-Bus and sockets not exposed (`host_session_sockets_and_credential_stores_are_absent`) |
| 13 PTY | done | `ac012_interactive_shell_keeps_job_control_with_tty_guard` |
| 14 adapters | done | Git, SSH, Claude Code, Codex, npm/pnpm, Docker, each with a declared spec (`incog integrations inspect`) |
| 15 errors | done | diagnostic id, operation, hint |
| 16.1–16.3, 16.6 tests | done | see above; forbidden operations are asserted to fail |
| 16.4 compatibility | partial | distros and shells checked; terminals: kitty used throughout, GNOME Terminal, WezTerm, Alacritty and Konsole not tested (Incog does not depend on the emulator, NFR-028) |
| 16.5 performance | done | `scripts/bench.sh`, results in `docs/user/compatibility.md` |
| 17 UX | done | bare `incog` works; banner shows profile, type, policy, network, storage |
| 18 MVP | done | all items |
| 20 AC-001–AC-016 | done | `ac0xx_*` tests; AC-001/AC-016 by design and docs |
| 22.1 distribution | done | GitHub releases, `.deb`, RPM, `cargo install --path`, AUR file |
| 22.3 documentation | done | README, install, guide, CLI reference, threat model, `SECURITY.md`, compatibility, troubleshooting, `CONTRIBUTING.md`, `docs/architecture/` |
