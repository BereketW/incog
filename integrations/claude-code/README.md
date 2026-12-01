# Claude Code integration (FR-087, FR-092)

When `[integrations] claude_code = true` in the profile TOML (default **on**), Incog sets:

```bash
export CLAUDE_CONFIG_DIR="$HOME/.config/claude"
```

That directory is created under the **profile home** on `incog profile create`. Authenticate and use Claude Code inside `incog --profile NAME`; credentials stay under that tree, not in host `~/.claude`.

Disable for a profile by editing `~/.config/incog/profiles/NAME.toml`:

```toml
[integrations]
claude_code = false
```

Use a `restricted` or custom policy if the tool needs network access.

## Running the CLI inside Incog

Profile sessions **read-only mount** your host native install (e.g. `~/.local/bin` and `~/.local/share/claude`) so the real binary is on `PATH`. Config and credentials stay under the profile via `CLAUDE_CONFIG_DIR`.

If `claude` fails with “native binary not installed”, you likely hit the broken **`/usr/bin/claude`** npm wrapper because `~/.local` was not visible—update Incog and retry, or install the [native Claude Code build](https://code.claude.com) under `~/.local/bin`.

## Copy sessions from host or another profile (on request)

Incog **never** auto-syncs Claude state. When you want the same conversation history in a profile:

```bash
# Exit Claude in the profile first. Then on the host:
incog integrations import claude --profile personal --from host --full
incog integrations import claude --profile work --from personal

# Preview:
incog integrations import claude --profile personal --from host --full --dry-run

# Include OAuth + machine identity (use only if you intend to share login):
incog integrations import claude --profile personal --from host --full --with-auth
```

**`--full`** merges **`plugins/`** (themes/extensions), **`settings.json`**, **`agents/`**, session helpers, and **`CLAUDE.md`**, plus the default **`sessions/`**, **`projects/`**, **`plans/`**, **`skills/`**, and **`history.jsonl`**. It skips large cache/telemetry trees.

When Claude is enabled on a profile, Incog **read-only binds** every host path listed under that profile’s **`projects/`** folder (decoded from Claude’s `-home-user-repo` slugs) so you can keep editing **host checkouts** from inside the sandbox. Re-start the profile shell after import so new mounts apply.