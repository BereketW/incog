# Incog implementation checklist

Tracks MVP and post-MVP work against `srs.md`, `sad.md`, and acceptance criteria (AC-001–AC-016).

**Legend:** `[ ]` not started · `[~]` scaffolded · `[x]` done

---

## Reconciled workspace layout

| Source | Decision |
|--------|----------|
| `sad.md` §13 | `incog-domain` — pure domain types, no infra imports |
| `repo.md` | `incog-adapters` — Git / SSH / AI CLI integrations |
| Both | Keep **both** crates; adapters depend on domain, never bypass policy |

See `docs/architecture/crate-layout.md` for dependency rules.

---

## Milestone 1 — CLI and execution prototype (SAD §17)

- [x] Rust workspace and crate boundaries
- [x] Clap CLI (`incog`, subcommands stubbed)
- [x] Shell detection from `/etc/passwd` / `$SHELL`
- [x] Bubblewrap command generation (centralized in `incog-sandbox`)
- [x] Interactive shell execution with stdio inheritance
- [x] `incog doctor` — bwrap, user/mount namespaces, kernel features
- [x] `incog run -- <cmd>` and `incog version`
- [x] Acceptance tests: `cargo build --bins && cargo test -p incog-core --test acceptance_m1_m3 -- --include-ignored --test-threads=1`

**P0 FRs:** FR-001–FR-009, FR-059–FR-060, FR-064–FR-067

---

## Milestone 2 — Policy engine

- [x] Typed policy models (`incog-domain`)
- [x] Compiler (`incog-policy::compile_policy`)
- [x] TOML load from `~/.config/incog/policies/` + bundled `policies/`
- [x] Path expansion (`$HOME`, `~`), conflict validation
- [x] `SandboxPlan` mounts + default deny + network flag
- [x] Bubblewrap applies policy mounts; `--policy` / `incog policy list|show|validate|inspect`
- [x] Fail-closed when mandatory mount cannot be applied

---

## Milestone 3 — Ephemeral session lifecycle

- [x] Session lifecycle states (`incog-session`)
- [x] Temporary HOME / XDG bootstrap in ephemeral dir
- [x] History suppression + XDG env in ephemeral sessions
- [x] Process supervisor — spawn/wait, PID file, terminate tree
- [x] Cleanup manager — ownership markers + orphan `/tmp` scan
- [x] SQLite session metadata (`incog sessions`)
- [x] `incog close`, `incog close --all`, `incog recover`, recovery on startup/doctor
- [x] Acceptance tests (`acceptance_m1_m3.rs` — AC-002–AC-005, AC-009), orphan cleanup tests (AC-006), FR-034 disclaimer, `no_new_privileges` via `incog-exec`

---

## Milestone 4 — Identity profiles

- [x] Profile create / list / show / delete / update + TOML on disk
- [x] Separate managed home per profile (`isolated_home` sandbox)
- [x] Writable profile lock + recover stale locks (FR-048)
- [x] `incog --profile <name>` (rejects `--temporary`)
- [x] `incog-adapters::git` identity isolation in profile home
- [x] Credential references + explicit `--import` (FR-044–FR-045 MVP)
- [x] AC-007–AC-008, FR-048 acceptance tests (`acceptance_m4.rs`)
- [x] FR-035–FR-043, FR-047 (env, shell bootstrap, history paths, visibility)

---

## Milestone 5 — Security hardening

- [x] Landlock ABI probe + `doctor` check (`incog-sandbox/src/landlock`)
- [x] Seccomp kernel probe + `doctor` check (syscall BPF profiles: follow-up)
- [x] Network namespace via `restricted` policy (`network.mode = disabled`)
- [x] Host env filter + `--clearenv` (`env_filter`, AC-011)
- [x] SSH agent off by default (`allow_ssh_agent` in policy TOML, AC-010)
- [x] Security regression tests (`tests/security/`, `acceptance_m5.rs`)
- [x] In-process Landlock + seccomp via `incog-exec` (`harden.rs`, restricted policy)
- [x] `incog close --all` (SRS)
- [x] Ephemeral Fish history + `XDG_RUNTIME_DIR` under session home

---

## Milestone 6 — Public beta

- [x] Install docs: `cargo install`, `scripts/install-release.sh`, [docs/user/install.md](../user/install.md)
- [x] User guide + threat model ([docs/user/guide.md](../user/guide.md), [threat-model.md](../user/threat-model.md))
- [x] Compatibility matrix ([docs/user/compatibility.md](../user/compatibility.md))
- [x] CI: `.github/workflows/ci.yml` (fmt, clippy, unit tests, doctor smoke; acceptance with `continue-on-error`)
- [x] Debian `.deb` via `debian/` + `scripts/build-deb.sh` (depends on `bubblewrap`)
- [x] AC-013 session warnings when Landlock/seccomp requested but unavailable

---

## Integrations (Phase 5 / P1)

- [x] `integrations/zsh`, `bash`, `fish` helper snippets + [integrations/README.md](../../integrations/README.md)
- [x] Git, Claude Code, Codex, SSH probes in `incog-adapters`
- [x] Profile bootstrap + runtime env (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GIT_CONFIG_GLOBAL`)
- [x] `incog integrations list|profile` (FR-091)
- [x] FR-086–FR-092 (`integrations inspect`, profile `--no-claude`/`--codex`, `acceptance_integrations.rs`)
- [~] FR-093 extensible plugin registry (deferred)

---

## Cross-cutting (ongoing)

- [x] Structured errors + stable exit codes (`incog-domain::exit`, `CoreError::exit_code`, [cli-exit-codes.md](./cli-exit-codes.md))
- [x] Secret redaction in diagnostics (FR-102: `redact_text`, redacting stderr writer, profile `show`)
- [x] NFR-001: session start &lt; 500ms (`acceptance_crosscutting.rs`, `--include-ignored`)
- [x] No command output persistence (AC-014: schema guard + integration test)

---

## Suggested next PR-sized tasks

1. Landlock/Seccomp restricted policy → **Milestone 5**
2. SSH agent / env filtering tests (AC-010–AC-011)
3. Debian package + install path for `incog` / `incog-exec`