# Shell and tool integrations

Incog isolates developer tools through **profile homes** and **environment variables**. Runtime logic lives in `crates/incog-adapters`; this directory holds copy-paste shell helpers and tool-specific notes.

## Quick setup

1. Build and install `incog` + `incog-exec` on your `PATH`.
2. Source one shell snippet below.
3. Run `incog integrations list` to see what is installed on the host.
4. Create a profile: `incog profile create work`.
5. Inspect: `incog integrations inspect claude --profile work`.
6. Start an isolated session: `incog-profile work` or `incog --profile work`.
7. Optional: copy Claude sessions from host — `incog integrations import claude --profile work --from host` (see [claude-code/README.md](./claude-code/README.md)).

**Shell:** Profiles use their own `HOME` dotfiles — not your host `~/.zshrc`. By default Incog installs **minimal zsh/bash/fish** starters; optional host copy: see [shell/README.md](./shell/README.md).

Disable a tool without wiping profile data:

```bash
incog profile update work --no-claude
incog profile update work --no-codex
```

SSH agent forwarding is opt-in per profile: `incog profile update work --ssh-agent` (see the [user guide](../docs/user/guide.md#ssh-agent-in-profiles)).

## Shell snippets

| Shell | File |
|-------|------|
| Bash | [bash/incog.bash](./bash/incog.bash) |
| Zsh | [zsh/incog.zsh](./zsh/incog.zsh) |
| Fish | [fish/incog.fish](./fish/incog.fish) |

```bash
# bash — add to ~/.bashrc on the host
source /path/to/incog/integrations/bash/incog.bash

# zsh — add to ~/.zshrc on the host
source /path/to/incog/integrations/zsh/incog.zsh
```

```fish
source /path/to/incog/integrations/fish/incog.fish
```

## Tool-specific docs

- [git](./git/README.md) — identity and `GIT_CONFIG_GLOBAL`
- [claude-code](./claude-code/README.md) — `CLAUDE_CONFIG_DIR`
- [codex](./codex/README.md) — `CODEX_HOME`

## FR mapping

| FR | Coverage |
|----|----------|
| FR-086 | Generic CLI pattern via `INCOG_PROFILE` + profile env |
| FR-087 | Claude Code adapter + docs |
| FR-088 | Codex adapter + docs |
| FR-089 | Git adapter (existing) |
| FR-090 | SSH agent: per-profile `--ssh-agent` or policy `allow_ssh_agent`, + probe |
| FR-091 | `incog integrations list` |
| FR-092 | Separate dirs per profile home |