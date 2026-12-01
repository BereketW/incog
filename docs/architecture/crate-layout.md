# Crate layout (reconciled)

`repo.md` listed `incog-adapters` but omitted `incog-domain`. `sad.md` §13 lists `incog-domain` but places integrations under `integrations/` rather than a dedicated adapter crate.

**Resolution:**

```
CLI → incog-core → incog-domain
                 ↘ infrastructure crates implement traits / repositories
incog-adapters → incog-domain (integration metadata only; policy via incog-policy)
```

| Crate | Role |
|-------|------|
| `incog-cli` | Clap, stdout/stderr, exit codes — no sandbox args |
| `incog-core` | Use cases: create/close/list session, profiles |
| `incog-domain` | Session, Profile, SecurityPolicy, SandboxPlan |
| `incog-session` | Lifecycle FSM, session IDs |
| `incog-policy` | Parse, normalize, validate, compile → SandboxPlan |
| `incog-sandbox` | `SandboxBackend` + bubblewrap/landlock/seccomp |
| `incog-environment` | Allowlisted env + XDG paths |
| `incog-process` | Child processes, signals, cgroup/group investigation |
| `incog-cleanup` | Owned resource registry + idempotent cleanup |
| `incog-profile` | Profile persistence orchestration |
| `incog-credentials` | Explicit credential references |
| `incog-storage` | SQLite + config paths |
| `incog-adapters` | Git, SSH, AI CLI tool-specific paths |

**Not a crate:** `integrations/*` holds shell snippets and docs; runtime logic stays in `incog-adapters`.

**Dependency rule:** `incog-domain` must not depend on any other `incog-*` crate.