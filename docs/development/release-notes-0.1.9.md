# Incog v0.1.9: works from anywhere

This release fixes Incog refusing to start from your home directory, makes a lone binary work, and cleans up the CLI. Every feature is now checked end to end by `scripts/feature-test.sh`.

## Install / upgrade

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Also as a `.deb` (below), on the AUR (`incog-bin`), and as an RPM via `scripts/build-rpm.sh 0.1.9`.

## Fixed

- **Starting from your home directory works.** Opening a terminal and running `incog` failed with "implicit mount exposes host identity data", because the launch directory holds `~/.ssh` and the rest. The session now starts in its own home and says why your directory is not shared. Any other directory is shared as before.
- **`incog doctor` on Ubuntu 24.04+** no longer warns about mount namespaces where bubblewrap works fine.
- `--shell /bad/path` names the path instead of claiming no shell is installed. `profile show` for a missing profile exits 6 like `--profile`.

## Changed

- **`incog profile delete` asks first**, since it removes the profile's logins, history and files. Pass `--yes` in scripts.
- **A command that cannot be started exits 127 or 126**, as in a shell: `incog: cmd: command not found`.
- **Less help clutter:** session options belong to `incog` and `incog run` (before or after `run`), not every subcommand.

## New

- **Built-in policy presets:** a binary from `cargo install`, or copied without its `share/` directory, finds `private`, `agent` and the rest.
- `--shell fish` takes a bare name.
- **[Security page](https://incog-cli.vercel.app/security.html)** on the website, and an end-to-end feature suite (`scripts/feature-test.sh`). ksh, mksh and dash are checked interactively alongside bash, zsh and fish.

Full list: [CHANGELOG.md](../../CHANGELOG.md).
