# Incog — fixes from code review (v0.1.0)

Found during a full read of the repository on 2026-12-01. Ordered by severity.
Status legend: `[ ]` open · `[x]` fixed.

**Implementation status:** All listed fixes implemented. The descriptions below preserve the original review findings and proposals; see the implementation notes at the end for the chosen solutions.

| # | Severity | Area | Summary |
|---|----------|------|---------|
| 1 | Critical | process | `incog close` / `recover` never kill the session |
| 2 | Critical | adapters | Host `~/.codex` (incl. `auth.json`) mounted into sandboxes |
| 3 | High | adapters | Binary-ancestor mounts can expose all of `~/.local` |
| 4 | High | sandbox | Default `incog` binds the real `$HOME` read-write |
| 5 | High | sandbox | Landlock read-only rules omit `Execute` → `restricted` can't run binaries |
| 6 | High | sandbox | Landlock failure only warns (violates fail-closed) |
| 7 | Medium | lifecycle | Orphan scan only looks in `/tmp`; recovery runs on every command; smoke test on every session |
| 8 | Medium | packaging/CI | Missing `libseccomp-dev`; acceptance job never fails CI |
| 9 | Low | misc | Slug decoding, `kill -0` subprocess, unused `SessionType::Restricted`, etc. |
| 10 | High | sandbox | Interactive shells have no job control (`--new-session`), AC-012 |
| 11 | High | sandbox | `allow_ssh_agent` cannot work: socket never mounted, env var unset again |

---

## 1. `incog close` / `recover` cannot terminate processes — Critical

- [x] **Where:** `crates/incog-process/src/lib.rs:52`
- **Problem:** `signal_pid` runs `kill - TERM <pid>` (dash and signal are separate argv entries).
  procps rejects it: `kill: failed to parse argument: '-'`. Verified: the target process stays alive.
  The failure is swallowed, so `close_session` marks the session `interrupted` while the sandbox keeps running.
  Recovery and `close --all` are equally broken (FR-065).
- **Fix:** send signals with `libc::kill` instead of spawning `kill`. This also fixes `is_alive` (item 9).

```rust
fn signal_pid(pid: u32, sig: libc::c_int) -> Result<(), ProcessError> {
    let ret = unsafe { libc::kill(pid as libc::pid_t, sig) };
    if ret == 0 {
        return Ok(());
    }
    let err = std::io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::ESRCH) {
        return Ok(()); // already gone
    }
    Err(ProcessError::Io(err.to_string()))
}

pub fn is_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
        || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}
```

  Add `libc = "0.2"` to `incog-process/Cargo.toml`. Call `signal_pid(pid, libc::SIGTERM)` / `libc::SIGKILL`.
- **Also:** the PID stored is the `bwrap` PID. With `--die-with-parent` + `--unshare-pid`, killing bwrap takes
  down the PID namespace, so signalling bwrap is enough — but add a check after `SIGKILL` that it actually died
  and return `TerminationTimeout` if not.
- **Test:** unit test that spawns `sleep 30`, calls `terminate_process_tree`, asserts `!is_alive(pid)`.

---

## 2. Host Codex credentials mounted into sandboxes — Critical

- [x] **Where:** `crates/incog-adapters/src/execution/mounts.rs:49`
- **Problem:** `codex_host_paths()` adds host `~/.codex` as a read-only mount at the same path. That directory holds
  `auth.json`. It is mounted into **every ephemeral session** (`session_service.rs` calls
  `tool_execution_mounts(true, true)`) and every Codex-enabled profile. `CODEX_HOME` is redirected, but any code in
  the sandbox can `cat ~/.codex/auth.json`. Violates FR-039, FR-092, NFR-019.
- **Fix:** remove the line. Codex binaries are not installed under `~/.codex`; the binary-ancestor logic already
  covers the install location.

```rust
fn codex_host_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(bin) = codex::detect_binary() {
        push_binary_ancestors(&mut paths, &bin);
    }
    paths
}
```

- **Test:** acceptance test — create a fake host `~/.codex/auth.json` (temp `HOME`), start an ephemeral session,
  assert the file is not readable.

---

## 3. Binary-ancestor mounts can expose `~/.local` (or `$HOME`) — High

- [x] **Where:** `crates/incog-adapters/src/execution/mounts.rs:67-80` (`push_binary_ancestors`), plus the
  unconditional `~/.local/bin` mounts at lines ~36 and ~50.
- **Problem:** the grandparent of the canonical binary path is mounted. For a non-symlinked `~/.local/bin/codex`
  that is `~/.local` → all of `~/.local/share` (keyrings, app data) becomes readable. A binary at `~/bin/claude`
  would expose `$HOME` itself. FR-054 lists `~/.local/share` as sensitive.
- **Fix:** mount the narrowest path, and refuse sensitive roots.

```rust
fn push_binary_ancestors(out: &mut Vec<PathBuf>, bin: &Path) {
    let home = host_home();
    let real = std::fs::canonicalize(bin).unwrap_or_else(|_| bin.to_path_buf());
    // The binary itself (file bind) plus its install dir only when it is a dedicated
    // versioned tree (e.g. ~/.local/share/claude/versions/<v>), never a shared bin dir.
    for candidate in [Some(real.clone()), Some(bin.to_path_buf())]
        .into_iter()
        .flatten()
    {
        if is_safe_mount(&candidate, home.as_deref()) {
            push_if_exists(out, candidate);
        }
    }
    if let Some(dir) = real.parent() {
        if is_dedicated_install_dir(dir) && is_safe_mount(dir, home.as_deref()) {
            push_if_exists(out, dir.to_path_buf());
        }
    }
}

fn is_safe_mount(p: &Path, home: Option<&Path>) -> bool {
    let Some(home) = home else { return true };
    if p == home { return false; }
    for deny in [".local", ".local/share", ".config", ".ssh", ".gnupg", ".aws", ".codex", ".claude"] {
        if p == home.join(deny) { return false; }
    }
    true
}
```

  `is_dedicated_install_dir` = path contains `claude/versions`, `node_modules/@anthropic-ai`,
  `node_modules/@openai/codex`, etc. Node-based installs need their package dir; whole `~/.local` never.
- Replace the blanket `~/.local/bin` mount with file binds of the `claude` / `codex` entries only.
- Run `validate_deny_vs_mounts`-style checks against FR-054 sensitive paths for **all** adapter mounts
  (SRS §14.4: adapters must not grant access on their own).

---

## 4. Default `incog` (no flags) binds the real home read-write — High

- [x] **Where:** `crates/incog-sandbox/src/bubblewrap/mod.rs:122` (prepare falls back to host `HOME`) +
  `launch.rs` `--bind $HOME $HOME`.
- **Problem:** `incog` with the default `private` policy gives the sandbox full RW access to `~/.ssh`, `~/.aws`, etc.
  Only env vars are cleaned. SRS §17.1 says `incog` should "enter a private session"; FR-054/FR-058 are violated
  for the default path.
- **Fix (pick one, recommended first):**
  1. Make bare `incog` behave like `incog --temporary` (ephemeral home, cwd bound RW). Keep host-home access only
     for the `standard` policy, which the SRS defines as "retains the normal user environment" (§8.1).
  2. Or keep host home but add a deny-overlay: `--tmpfs` over `~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.config`,
     `~/.local/share`, `~/.codex`, `~/.claude` when the policy is not `standard`.
- Update `docs/user/guide.md` and `threat-model.md` to state exactly what the default exposes.

---

## 5. Landlock rules block executing binaries under `restricted` — High

- [x] **Where:** `crates/incog-sandbox/src/harden.rs:55`
- **Problem:** the ruleset handles all FS access rights, but read-only paths only get `ReadFile | ReadDir`.
  `Execute` is handled and not granted, so after `restrict_self()`, `exec` of `/usr/bin/sh` fails with `EACCES`.
  Hidden on hosts without Landlock (including the current dev box: `doctor` → landlock warn).
- **Fix:**

```rust
let ro_access = AccessFs::ReadFile | AccessFs::ReadDir | AccessFs::Execute;
ruleset = ruleset.add_rules(path_beneath_rules(path, ro_access))?;
```

  Also add the read-only binds that Bubblewrap always adds (`/usr`, `/lib*`, `/etc`, dynamic linker paths,
  `/dev`, `/proc`, `/tmp`) to the Landlock path lists. `push_harden_env` currently only passes `prepared.mounts`
  + home, so `/dev/null`, `/proc/self`, `/tmp` writes are also denied.
- Use the detected ABI (`crate::landlock::abi_version()`) instead of hard-coding `ABI::V5`.
- **Test:** acceptance test under `restricted` that runs `/usr/bin/sh -c 'ls /usr >/dev/null && echo ok > /tmp/x'`
  on a Landlock-capable runner.

---

## 6. Landlock / seccomp degrade silently-ish instead of failing closed — High

- [x] **Where:** `crates/incog-sandbox/src/harden.rs:21`, `bubblewrap/mod.rs` (`prepare` drops `enforce_*` when
  unavailable), `seccomp/mod.rs`.
- **Problem:**
  - `incog-exec` prints a warning and continues when Landlock fails at runtime. FR-099 / ADR-012 require
    fail-closed for mandatory restrictions.
  - `kernel_supports_basic_filter()` only checks `PR_GET_SECCOMP >= 0`, i.e. "seccomp exists", not that a filter
    can be loaded.
  - Seccomp denylist misses `open_by_handle_at`, `keyctl`, `add_key`, `request_key`, `bpf`, `userfaultfd`,
    `perf_event_open`, `process_vm_readv`, `name_to_handle_at`, `ioctl(TIOCSTI)`, and non-native arch (x32/i386)
    syscalls.
- **Fix:**
  - Add a policy field `landlock = "required" | "best_effort" | "off"` (same for seccomp). `restricted` → required.
  - In `validate()`: if required and unavailable, return `SandboxError::ValidationFailed` (exit 4) instead of a
    warning. Keep the AC-013 warning for best-effort.
  - In `incog-exec`: on Landlock/seccomp error with `INCOG_*_REQUIRED=1`, `exit(1)` — never exec the payload.
  - Seccomp: extend the denylist above; set `ctx.add_arch(ScmpArch::Native)` and make non-native arches
    `KillProcess` (or `Errno`). Block `TIOCSTI` via an `ioctl` argument rule.
  - Replace the probe with an actual trial: fork, load an allow-all filter in the child, report success.

---

## 7. Lifecycle & cleanup gaps — Medium

- [x] **Orphan scan path** — `crates/incog-core/src/recovery.rs:59` hard-codes `/tmp`, but ephemeral homes are
  created with `tempfile::Builder` under `std::env::temp_dir()` (`$TMPDIR`). Use `std::env::temp_dir()`.
  Better: create ephemeral homes under `$XDG_RUNTIME_DIR/incog/sessions/` (SRS §10.1, SAD §9.1) with mode `0700`.
- [x] **Recovery on every command** — `crates/incog-cli/src/main.rs:278` runs `recover_interrupted_sessions()`
  before every subcommand (`version`, `policy list`, …). Restrict to session-starting commands, `doctor`,
  `recover`, `sessions`, `close`.
- [x] **Smoke test per session** — `bubblewrap/mod.rs:52` spawns a full `bwrap` smoke run in `validate()` on every
  session start. Cache the result (e.g. once per process, or a stamp file keyed by bwrap version + kernel release),
  or drop it from `validate` and only fail on the real launch. Helps NFR-001 (500 ms).
- [x] **No cleanup verification** — `session_service.rs` only logs a `warn!` when the ephemeral home still exists
  after the session. FR-031 asks for verification: call `cleanup_if_owned` explicitly after `execute` returns,
  then record `Failed` in SQLite if removal failed.
- [x] **Session record state** — `mark_completed(.., Completed)` is written even when the shell crashed or
  `execute` errored (error path never updates the row → stays `running` until recovery). Wrap `execute` and mark
  `Failed` on error.
- [x] **Supervisor PID** — `upsert_running` stores `supervisor_pid: None`; PID only lives in a side file.
  Update the DB row after spawn so `close` doesn't depend on the runtime file.
- [x] **Profile lock stale check** — `lock.rs` `lock_stale` returns `false` when the session row is missing, so a
  lock file left by a crash before the DB insert is never cleared. Acquisition still works (`flock` succeeds on
  the leftover file), but `ProfileStore::delete` refuses with "profile is active" because it only checks that the
  file exists. Since `flock` is the real guard, treat "file exists but flock succeeds" as stale (in both
  `release_stale` and `delete`) instead of consulting SQLite.

---

## 8. Packaging & CI — Medium

- [x] **`debian/control`** — `libseccomp` crate links system libseccomp. Replace `libssl-dev` (unused) with
  `libseccomp-dev`; add `libseccomp2` to `Depends` (or `${shlibs:Depends}`).
- [x] **`.github/workflows/ci.yml`** — install `libseccomp-dev` in both jobs.
- [x] **Acceptance job** — `continue-on-error: true` means a security regression never fails CI. Make it required
  on `ubuntu-latest` (user namespaces work there; may need
  `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0` on 24.04 runners).
- [x] **clippy** — run with `-D warnings` (listed as a follow-up in `release-0.1.0.md`).
- [x] **Tests run sequentially** — `acceptance_m4.rs` `with_isolated_profiles` mutates `XDG_*` without
  `env_test_lock()` (other files use it). Add the guard.
- [x] **Network test** — `restricted_disables_network_namespace` passes when `ping` is missing. Check
  `ip link` / `/sys/class/net` shows only `lo` instead.

---

## 9. Low-severity / cleanup

- [x] `claude_workspaces.rs:17` — slug decode turns every `-` into `/` (`my-repo` → `my/repo`). Since the decoded
  path is filtered by `is_dir()`, wrong guesses are dropped, but real repos with dashes are never mounted.
  Fix: prefer the `cwd` field from session `.jsonl` (already scraped) and only use slug decoding as fallback,
  trying dash/slash combinations greedily against the filesystem.
- [x] `claude_workspaces.rs` `extract_json_string_field` — hand-rolled JSON scan; breaks on escaped quotes and
  reads every `.jsonl` under the Claude root (can be large). Use `serde_json` and only read the first lines of
  each session file.
- [x] Workspace mounts are RO at the same absolute path, but `private` policy also binds the launch cwd RW — if
  the user starts the profile inside an imported project, it becomes writable. Document or make explicit.
- [x] `SessionType::Restricted` is never produced; `incog --policy restricted` is recorded as `persistent`.
  Derive it from `plan.filesystem_default_deny`.
- [x] `incog-session` `begin_create` assigns a random `policy_id` unrelated to the loaded policy.
- [x] `incog-policy/src/config.rs` `load_config` silently ignores TOML parse errors (`unwrap_or_default`). Return
  an error (exit 6) so a typo in `default_policy` doesn't silently change behaviour.
- [x] `credentials/refs.rs` `is_blocked_sensitive_default(..) && !expanded.exists()` — the block only triggers
  when the file does **not** exist, so it never protects anything. Decide intent: either block sensitive
  paths unless `--force`, or remove the dead check.
- [x] `ProfileStore::delete` uses `remove_dir_all` on the profile home without an ownership marker check (FR-021).
  Verify `.incog-session` content matches `doc.id` before deleting.
- [x] `write_profile_git_config` uses Rust `{:?}` for values — escapes like `\u{..}` are not git-config syntax.
  Write a proper git-config quoted string.
- [x] `document.rs` trailing stray comment `// ProfileId uses uuid::Uuid inside - need to check…` — remove.
- [x] `inspect.rs` `read_version` — both branches of the `flag` if/else are `"--version"`; simplify.
- [x] `repo.md` mentions `docs/user-guide/` and `tests/compatibility/`, which don't exist (actual: `docs/user/`).
- [x] `restricted.toml` grants `/etc` read in full (every user-readable file: SSH client config, package-manager
  and network config, etc.). Consider narrowing to what shells need (`/etc/passwd`, `/etc/group`, `/etc/nsswitch.conf`,
  `/etc/ld.so.cache`, `/etc/localtime`, `/etc/ssl`).
- [x] `env_filter.rs` forwards `DISPLAY` / `WAYLAND_DISPLAY` / host `XDG_RUNTIME_DIR` value, but the sockets aren't
  mounted (fine) — then `XDG_RUNTIME_DIR` is overridden later. Drop these from the default allowlist for
  `restricted` to keep the SRS §12.5 socket rule explicit.

---

## 10. Interactive shells lose job control — High (AC-012)

- [x] **Where:** `crates/incog-sandbox/src/bubblewrap/launch.rs` (`push_base_args`, `shares_host_tty`),
  `crates/incog-sandbox/src/harden.rs` (`apply_tty_guard`, `add_tty_injection_rules`)
- **Problem:** every sandbox ran with `bwrap --new-session`, which detaches it from the controlling tty. bash
  printed `cannot set terminal process group … no job control`; Ctrl-Z / `fg` / `bg` did not work.
- **Fix:** when stdin is a terminal and `incog-exec` runs inside the sandbox, skip `--new-session` and set
  `INCOG_TTY_GUARD=1`. `incog-exec` then installs a mandatory seccomp filter denying `ioctl(TIOCSTI)` and
  `ioctl(TIOCLINUX)` (the reason `--new-session` existed), fail-closed. Non-tty runs keep `--new-session`.
  The ioctl request is matched on its low 32 bits (`MaskedEqual(0xffff_ffff)`), because the kernel truncates it;
  the `restricted` seccomp profile's TIOCSTI rule had the same high-bit bypass and now shares this code.
- **Tests:** `harden::tests::tty_guard_blocks_injection_including_high_bit_requests` (unit, incl. high-bit
  bypass); `acceptance_regressions::ac012_interactive_shell_keeps_job_control_with_tty_guard` (real pty via
  `script`: bash has `m` flag, no warning, `Seccomp: 2`).

---

## 11. SSH agent forwarding could never work — High (FR-090)

- [x] **Where:** `crates/incog-sandbox/src/env_filter.rs`, `crates/incog-sandbox/src/bubblewrap/launch.rs`
  (`forward_ssh_agent`)
- **Problem:** with `allow_ssh_agent = true`, `SSH_AUTH_SOCK` was set and then removed again by the
  sanitizer's `--unsetenv`; the socket itself was never bind-mounted (`/tmp` is a fresh tmpfs, `/run` absent).
- **Fix:** canonicalize the host socket, verify it is a socket, `--ro-bind` it to the fixed path
  `/run/incog/ssh-auth.sock` (host layout not exposed) and set `SSH_AUTH_SOCK` after env sanitization.
  Warns if the policy allows the agent but the host has none. `SandboxEnvOptions.allow_ssh_agent` removed.
- **Tests:** `acceptance_regressions::ssh_agent_socket_forwarded_only_when_policy_allows` (connects through the
  forwarded socket under an `allow_ssh_agent` policy; default policy sees no env var, no socket, no host path).
- [x] **Per-profile switch:** `incog profile create|update NAME --ssh-agent` (`--no-ssh-agent` to disable),
  stored as `[integrations] ssh_agent` (default `false`). It adds forwarding to permissive policies only; under a
  default-deny policy (`restricted`) it is ignored with a warning, so a profile never widens a restrictive policy
  (SRS §14.4). Tests: `session_service::tests::profile_ssh_agent_never_widens_default_deny_policy`,
  `acceptance_regressions::profile_ssh_agent_switch_forwards_but_never_widens_restricted`.

---

## 12. Sandboxes could reach host abstract unix sockets — Critical

- [x] **Where:** `crates/incog-sandbox/src/harden.rs` (`apply_scope`), `bubblewrap/launch.rs` (`INCOG_SCOPE`)
- **Problem:** policies without `--unshare-net` (`private`, `standard`, `ephemeral`) share the host network
  namespace, which includes abstract unix sockets. Sandboxed code could connect to kitty's remote-control socket
  (`@kitty-PID`, enabled by `allow_remote_control socket-only`) and `send-text` into unsandboxed host windows, or
  reach Xwayland's abstract X11 socket. Verified: a `private` session connected to `@kitty-PID`.
- **Fix:** `incog-exec` applies a Landlock ruleset scoping `AbstractUnixSocket` and `Signal` (ABI 6, Linux 6.12+)
  in every sandbox. Sockets and signals inside the sandbox still work. Best effort on older kernels.
- **Test:** `acceptance_regressions::host_abstract_unix_sockets_are_unreachable` (binds a host abstract socket,
  asserts `private` and `standard` sessions get `EPERM`).

---

## Suggested order

1. #1 (kill) and #2 (codex auth mount): small, isolated, high impact.
2. #3 and #4: change what is mounted by default; update docs and threat model alongside.
3. #5 and #6 together: Landlock/seccomp correctness + fail-closed, with a Landlock-capable CI runner.
4. #7, #8, then #9 as cleanup PRs.


## Implementation notes

- **1:** Direct `libc::kill`, positive PID validation, zombie-aware liveness, TERM/KILL waits, and termination timeout reporting. `close --all` now propagates failures.
- **2–3:** Removed host authentication/configuration directory binds and blanket binary-ancestor mounts. Execution mounts cover individual files and recognized npm/pnpm package trees only, including Codex platform packages. Policy deny rules and protected host identity paths are checked after adding integrations, workspace, and shell mounts; explicit policy/credential grants remain explicit exceptions.
- **4:** Bare private/restricted sessions now use temporary homes in both CLI and core APIs. Only an unprofiled, non-temporary `standard` session uses the real home. Launch cwd is represented in the validated plan; private sessions reject cwd grants that expose host identity stores.
- **5–6:** Fixed Landlock ABI detection using its syscall, selected the detected ABI, granted execute on read-only paths, added proc/dev/tmp grants, and checked actual enforcement status. Policies support `required`, `best_effort`, and `off`; legacy booleans remain accepted (`true` means required). Required failures abort. The seccomp probe installs a trial filter in a helper subprocess instead of using fork in a potentially multithreaded caller. Restricted seccomp blocks the listed syscalls, terminal injection, and unsupported architectures.
- **7:** Recovery scans `std::env::temp_dir()` (including custom TMPDIR), runs only for relevant commands, and validation no longer performs a duplicate Bubblewrap launch. Session completion verifies/remediates leftover ephemeral homes, records failed execution/cleanup, and stores supervisor PIDs in SQLite immediately after spawn. Profile locks use stable advisory-lock files outside writable profile homes; the kernel releases locks after a crash, so stale file contents cannot prevent deletion. The optional XDG runtime-directory relocation was not needed for the TMPDIR fix.
- **8:** Debian/CI dependencies include libseccomp, shared-library dependencies are generated, sandbox acceptance failures fail CI, helper binaries are built before acceptance, and clippy warnings are errors. Fixed existing warnings to keep the stricter check passing. Tests include the profile environment guard and a network-interface check independent of ping availability.
- **9:** Workspace discovery prefers bounded, parsed JSON cwd metadata; filesystem-aware slug fallback preserves dashes. Documented writable launch-directory precedence, recorded restricted session types and the actual policy ID, surfaced configuration errors with exit 6, removed the misleading credential-import check, rejected credential target traversal, verified profile ownership before deletion, fixed Git quoting, narrowed restricted `/etc` mounts, removed host display/runtime environment hints, and cleaned the listed comments/docs/version-flag code.

### Verification

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo build --bins`
- `cargo test --workspace -- --include-ignored --test-threads=1`
- Real Bubblewrap, Landlock, and seccomp exercised on this host; regression coverage includes host secrets, temporary default homes, close/cleanup, malformed config, profile deletion, required Landlock behavior, and syscall/ioctl denial.
- Sandboxed pnpm-installed `codex --version` runs successfully using narrow package mounts.

Debian package assembly and hosted GitHub Actions were not executed locally; their dependency and enforcement configuration was updated.
