# Incog v0.1.0 — Public beta

Terminal session isolation on Linux using Bubblewrap: ephemeral **incognito** sessions, named **profiles**, and TOML **policies**.

## Highlights

- Ephemeral and profile sandboxes with separate homes and history handling
- Policies: `private`, `standard`, `restricted`, `ephemeral`
- Profile CRUD, git identity, credential references with explicit `--import`
- Integrations: Git, Claude Code, Codex, SSH probes; optional workspace import/mounts
- Shell helpers (zsh/bash/fish), omz/p10k read-only binds for imported rc
- `incog doctor`, sessions/recover/close, SQLite session metadata
- Landlock/seccomp via `incog-exec` when policy and kernel allow

## Requirements

- Linux + **bubblewrap** (`bwrap`)
- Unprivileged user namespaces (see `incog doctor`)

## Docs

- [User guide](../user/guide.md)
- [Install](../user/install.md)
- [Compatibility](../user/compatibility.md)
- [Threat model](../user/threat-model.md)

## Known limits

- Not a VM; host compromise breaks isolation
- No official macOS/Windows support
- Debian package is minimal; distro `bubblewrap` required