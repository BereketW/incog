# Incog v0.1.13: a smoother first run

Fixes for profiles that kept a plain prompt on 0.1.12, and a pass over every command so each one says what happened and what to do next.

## Install / upgrade

Debian and Ubuntu with the [APT repository](https://incog-cli.vercel.app/install.html): `sudo apt update && sudo apt upgrade`. Arch: `yay -S incog-bin`. Any distribution:

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

## Fixed

- **Profiles that still had a plain prompt.** A profile whose `.zshrc` was the distribution's untouched new-user file (written by zsh on the profile's first start, under early Incog versions) did not get your Oh My Zsh theme and plugins in 0.1.12. It does now.
- **Powerlevel10k no longer downloads its git helper for every session.** Each new session home fetched `gitstatusd` before the first prompt, which stalled incognito sessions on a slow connection and hung them offline. Sessions use the copy already in your `~/.cache/gitstatus`, read-only.
- **Sessions wrongly marked as failed.** An interactive session was listed as failed when the last command you typed in it failed. Only `incog run -- cmd` reports the command's failure now.

## New

- **`incog profile create` tells you what to do next:** how to open the profile, see its settings and set its git identity.
- **Leaving an incognito shell confirms the cleanup:** `incog: removed /tmp/incog-XXXX (verified gone)`.
- **The panel icon shows what is running:** blue for profile sessions, orange when an incognito session is running, as in the terminal badge. Its tooltip names them.

## Changed

- A session ended with `incog close` is shown as **closed**, not "interrupted".
- `incog profile update` lists what it changed and refuses an empty change.
- Plainer output (`incog recover`, the session list, tool names) and hints that name the next command for common mistakes.

Full list: [CHANGELOG.md](../../CHANGELOG.md).
