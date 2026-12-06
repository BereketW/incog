# Incog v0.1.10: tables, your zsh, and full docs

Listings are readable tables, incognito zsh gets your Oh My Zsh setup, the Claude import is per project and incremental, and every command has a man page.

## Install / upgrade

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Also as a `.deb` (below), on the AUR (`incog-bin`), and as an RPM via `scripts/build-rpm.sh 0.1.10`.

## New

- **Tables on a terminal.** `incog sessions`, `profile list`, `profile show`, `policy list`, `inspect`, `doctor`, credential and integration listings are aligned, coloured tables that fit your terminal (orange for incognito, blue for profiles, as in the session badge). `policy list` says what each policy is for; `inspect` describes the policy in words. Piped output keeps the one-line format, so scripts are unaffected; `NO_COLOR` and `INCOG_PLAIN=1` are respected.
- **Your zsh in incognito.** Oh My Zsh theme and plugins (autosuggestions, syntax highlighting, Powerlevel10k) load by default, read-only. Your `.zshrc` stays out, and now so do `~/.oh-my-zsh/custom/*.zsh` files, where exports and tokens often live. `[shell] incognito_theme = false` gives the plain prompt.
- **Claude import, per project.** `incog integrations import claude --profile work --project .` imports just this repository's conversations and prompt history. Running it again copies only what changed, and it shows what it copies by category, with sizes.

  ```bash
  incog integrations import claude --profile work --project . --dry-run
  ```

- **Man pages** for every command: `man incog`, `man incog-profile-create`, ... The website has the [command reference](https://incog-cli.vercel.app/cli.html) and the [guide](https://incog-cli.vercel.app/docs.html).

## Changed

- The Claude import no longer copies `sessions/`, `shell-snapshots/` (a dump of your host shell's functions, aliases and `PATH`) or `session-env/`; Claude Code recreates them in the profile.

## Fixed

- Building from source no longer needs `libseccomp-dev`; the runtime library is enough.
- A session was refused when `HOME` contained `..`; `HOME` is now resolved before mount checks.

Full list: [CHANGELOG.md](../../CHANGELOG.md).
