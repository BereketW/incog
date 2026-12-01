# Codex CLI integration (FR-088, FR-092)

When `[integrations] codex = true` (default **on**), Incog sets:

```bash
export CODEX_HOME="$HOME/.codex"
```

Sessions, auth state, and `config.toml` live under the profile home’s `.codex/` directory—separate from host `~/.codex`.

Disable in profile TOML:

```toml
[integrations]
codex = false
```

Check layout with `incog integrations profile NAME`.