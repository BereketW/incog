# Incog — progress

**Last updated:** December 1, 2026  
**Version:** 0.1.0 (pre-release)

Plain-language snapshot of what works today. For requirement IDs and checkboxes, see [implementation-checklist.md](./implementation-checklist.md).

---

## What Incog is

Incog is a **Linux CLI** that runs your shell or commands inside a **Bubblewrap** sandbox from the terminal you already use. It is not a new terminal app.

Main ideas:

- **Ephemeral (“incognito”)** — temporary home, no normal shell history file, cleanup when you exit.
- **Policies** — named rules for filesystem and network (e.g. `private`, `restricted`).
- **Profiles** — persistent managed identities (separate home, git config, env, credentials).
- **Sessions** — local SQLite history, recovery after crashes, close/recover.

---

## What you can do right now

### Profile shell (not blank, not host dotfiles)

Profiles get **minimal zsh/bash/fish templates** under the profile home (sourcing `.profile.incog`). Host `PATH` and `/usr` still apply. Optional one-shot host rc copy:

```bash
incog profile create work
incog profile create work --copy-shell-config
incog profile import-shell-config work
```

See [integrations/shell/README.md](../../integrations/shell/README.md).

### Run a session

```bash
cargo build --bins
cargo run -p incog-cli -- --temporary
cargo run -p incog-cli --
cargo run -p incog-cli -- --profile work
cargo run -p incog-cli -- run -- npm test
```

### Profiles (Milestone 4)

```bash
cargo run -p incog-cli -- profile create work --description "day job"
cargo run -p incog-cli -- profile list
cargo run -p incog-cli -- profile show work
cargo run -p incog-cli -- profile update work --git-email you@corp.example --set-env INCOG_ROLE=eng
cargo run -p incog-cli -- profile credential list work
cargo run -p incog-cli -- profile credential add work deploy --file ./key.pem --import
cargo run -p incog-cli -- profile delete work
```

### Policies

```bash
cargo run -p incog-cli -- policy list
cargo run -p incog-cli -- --policy restricted --temporary
```

### Health and metadata

```bash
cargo run -p incog-cli -- doctor
cargo run -p incog-cli -- sessions --all
cargo run -p incog-cli -- recover
```

### Data on disk

| What | Where |
|------|--------|
| Session database | `~/.local/share/incog/incog.db` |
| Profile definitions | `~/.config/incog/profiles/*.toml` |
| Profile homes | `~/.local/share/incog/profiles/<name>/` |
| Policies (optional) | `~/.config/incog/policies/*.toml` |

---

## Milestone status

### ✅ Milestones 1–3 — CLI, policy, ephemeral lifecycle

See checklist; acceptance tests in `acceptance_m1_m3.rs` (ignored by default; `--include-ignored` with working bubblewrap).

### ✅ Milestone 4 — Identity profiles (MVP complete)

- Profile CRUD + `profile update` + credential references (`credential add|list|remove`)
- Managed home, git identity in profile tree, profile-scoped `HISTFILE`, `INCOG_PROFILE` / PS1 hint
- `incog --profile <name>`, collision lock (FR-048), recovery clears stale locks
- Acceptance tests `acceptance_m4.rs` (AC-007, AC-008, FR-048), ignored by default

**Deferred (P1 / M6+):** external secret providers beyond `file`, detached concurrent TTY sessions, explicit credential import UX polish.

### ✅ Milestone 5 — Security hardening (MVP)

- `bwrap --clearenv` + explicit allowlist; sensitive host env stripped (AC-011)
- SSH agent not forwarded unless `allow_ssh_agent = true` in policy (AC-010)
- `restricted` uses `--unshare-net`; acceptance ping test in `acceptance_m5.rs`
- `incog doctor`: landlock ABI + seccomp probes
- In-process **Landlock** + **seccomp** via `incog-exec` for policies with `landlock` / `seccomp`
- `incog close --all`; ephemeral **Fish** history suppression + session-scoped `XDG_RUNTIME_DIR`

### ✅ Integrations (FR-086–FR-092)

- Shell helpers: `integrations/{bash,zsh,fish}/`
- Adapters: Git, Claude Code (`CLAUDE_CONFIG_DIR`), Codex (`CODEX_HOME`), SSH agent probe
- `incog integrations list`, `profile NAME`, `inspect claude --profile NAME`
- `incog profile update NAME --no-claude` / `--codex`
- Acceptance: `acceptance_integrations.rs` (profile CLAUDE/CODEX isolation, SSH, ephemeral env)

### ✅ Milestone 6 — Public beta (MVP)

- Root [README.md](../../README.md), [docs/user/](../user/) install guide, user guide, threat model, compatibility matrix
- `scripts/install-release.sh`, `cargo install` paths documented
- GitHub Actions CI (fmt, clippy, tests, `incog doctor` smoke; sandbox acceptance optional job)
- Required Landlock/seccomp fail closed; explicit best-effort policies warn when unavailable (AC-013)
- Formal Debian package maintenance still optional; install via build script or `cargo install`

---

## Cross-cutting (privacy and CLI)

- **Exit codes:** documented in [cli-exit-codes.md](./cli-exit-codes.md); `incog doctor` exits **3** when checks fail.
- **FR-102:** errors and `RUST_LOG` lines redact sensitive env patterns; `incog profile show` masks secret env keys.
- **AC-014 / FR-104:** SQLite stores session metadata only (no stdout/stderr); see `acceptance_crosscutting.rs`.
- **NFR-001:** ephemeral `/bin/true` start budget **500ms** (sandbox test).

## Testing

```bash
cargo test --workspace
cargo test -p incog-core --test acceptance_m1_m3 -- --include-ignored --test-threads=1
cargo test -p incog-core --test acceptance_m4 -- --include-ignored --test-threads=1
cargo test -p incog-core --test acceptance_m5 -- --include-ignored --test-threads=1
cargo test -p incog-core --test acceptance_crosscutting -- --include-ignored --test-threads=1
cargo test -p incog-core --test acceptance_integrations -- --include-ignored --test-threads=1
```

Hosts without user namespaces: unit tests pass; sandbox acceptance tests stay **ignored**.

---

## Related docs

- [SRS](../../srs.md) · [SAD](../../sad.md)
- [Implementation checklist](./implementation-checklist.md)
- [Example profile TOML](../examples/profile-work.toml)
Profile advisory locks now live in the application data `locks/` directory and are released by the kernel; persistent lock files are harmless. Landlock detection uses the create-ruleset version syscall.
