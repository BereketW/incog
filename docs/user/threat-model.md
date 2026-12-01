# Threat model (0.1.0)

Incog helps **separate identities and shrink accidental data mixing** on a single Linux user account. It is **not** a substitute for a separate OS user, VM, or hardware isolation.

## Goals

- Ephemeral sessions with a **temporary home** and reduced history leakage to host dotfiles.
- **Profile** homes with distinct git identity, env, and tool config (Claude/Codex).
- **Policy-driven** filesystem and network restrictions (mount namespaces, optional Landlock/seccomp).
- **Explicit** credential import — no silent copying of host secret stores.

## Non-goals

- Protecting against **root on the host** or a malicious host administrator.
- Hiding activity from **kernel or hypervisor** adversaries.
- Clearing **terminal scrollback**, **clipboard**, or **GPU** buffers (see AC-016).
- Blocking **side channels** or **covert network** exfiltration if policy allows network.

## Trust boundaries

| Trusted | Untrusted (treat as hostile) |
|---------|----------------------------|
| Host kernel + `bwrap` as packaged | Arbitrary code you run *inside* the sandbox |
| Your choice of policy and profile mounts | Host paths you explicitly ro-bind for workspaces |
| Incog binaries you built or installed | Compromised host `~/.claude` before import |

## Typical risks

1. **Over-mounted host paths** — importing Claude projects or shell config can expose host trees. Prefer narrow profiles.
2. **Writable cwd** — starting a session in a host repo gives write access to that directory under `private` policy.
3. **Degraded hardening** — only explicitly best-effort policies may warn and continue without Landlock/seccomp. The bundled `restricted` policy fails closed.
4. **Stale sessions** — use `incog recover` and `incog close --all` so locks and temp dirs do not block profiles.

## Recommendations

- Use **`restricted`** for untrusted code; **`private`** for daily dev with integrations.
- Keep **secrets** in profile credential imports or profile-local tool login, not in shell rc copies.
- Run `incog doctor` after kernel or distro upgrades.
## Default home and project access

Bare `incog` uses a disposable home. Only `--policy standard` without `--temporary` or a profile opts into a writable real home. The launch project directory remains writable, even if imported Claude metadata also names it as a read-only workspace. Start outside that project to retain its read-only import. Host tool mounts contain individual executables and dedicated npm packages; host Claude/Codex authentication directories are not mounted automatically.
