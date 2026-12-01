# Incog v0.1.1 — Security hardening and one-line install

**Upgrade from v0.1.0 recommended.** v0.1.0 had security issues found in review; all are fixed here. Details: [fixs.md](https://github.com/BereketW/incog/blob/main/fixs.md).

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Prebuilt for x86_64 and aarch64 Linux (glibc 2.35+). Needs only `bubblewrap`. A `.deb` is attached too.

## Security fixes

- `incog close` and `incog recover` now actually terminate sandboxed processes.
- Host `~/.codex` (including `auth.json`) is no longer mounted into sessions; tool mounts are narrow and never cover `~/.local` or `$HOME`.
- Bare `incog` uses a temporary home; only `--policy standard` exposes your real home.
- Landlock/seccomp fail closed under `restricted`; binaries under read-only paths can execute.
- The TIOCSTI terminal-injection filter can no longer be bypassed with high bits in the ioctl request.

## Improvements

- Job control (Ctrl-Z, `fg`, `bg`) works in interactive sessions.
- SSH agent forwarding works; enable per profile with `incog profile update NAME --ssh-agent`.
- Failed sessions are recorded and cleaned up; orphan scan honours `$TMPDIR`.
- Apache-2.0 / MIT licence files included.

## Known limits

See the [threat model](https://github.com/BereketW/incog/blob/main/docs/user/threat-model.md): Incog isolates files and identities, not a hostile kernel; network is shared except under `restricted`.
