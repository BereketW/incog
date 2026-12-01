# Incog user guide

## Concepts

- **Incognito** (`incognito` / `incog --temporary`) — disposable home, no long-lived shell history in your real `~`. Starts in the **directory where you ran the command**.
- **Profile** (`incog-profile NAME`) — persistent managed identity: separate home, git config, optional Claude/Codex trees, credentials.
- **Policy** — filesystem and network rules (`private`, `restricted`, …). Default: `private`.

## Everyday commands

```bash
incog doctor
incog sessions
incog close --all

incognito
incog --profile personal
incog run --profile work -- npm test

incog profile list
incog profile create work --description "Day job"
incog profile import-shell-config work    # host zshrc + omz mounts
incog integrations import claude --profile personal --from host --full
```

## Shell integration

Host machine (once): see [integrations/shell/README.md](../../integrations/shell/README.md).

Profiles use **minimal** starters unless you pass `--copy-shell-config`. Copied zshrc gets **Oh My Zsh / p10k** via read-only host binds when you start a session.

Prompt badge: `󱦰 personal` or `󱦰 incognito` (Powerlevel10k segment + `INCOG_INDICATOR`).

## Claude / Codex in profiles

- Config lives under the profile home (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`).
- Import host sessions: `incog integrations import claude --profile NAME --from host --full`.
- Host project paths listed in Claude `projects/` are **read-only** mounted at the same absolute path (not whole `$HOME`).

## Policies

```bash
incog policy list
incog policy show restricted
incog --policy restricted --temporary
```

`restricted` disables network and enables Landlock/seccomp when the kernel supports them. If not, Incog prints a **warning** at session start (AC-013).

## Recovery

After a crash or killed sandbox:

```bash
incog recover
```

Clears stale session rows and ephemeral temp dirs where safe.

## Limitations (see also [threat-model.md](./threat-model.md))

- Not a VM; host kernel bugs and misconfiguration can break isolation.
- Terminal emulators may keep scrollback outside Incog’s control.
- Profile sessions with host workspace mounts can **read** host project trees you imported into Claude metadata.
- `sudo incog` is unsupported — use your normal user shell with `incog` on `PATH`.