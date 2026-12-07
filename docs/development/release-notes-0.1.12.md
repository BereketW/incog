# Incog v0.1.12: your shell in profiles, NixOS, distribution-ready

Profiles get your zsh theme and plugins, Incog works on NixOS, and it now builds as an official Debian package and as a nixpkgs package.

## Install / upgrade

Debian and Ubuntu with the [APT repository](https://incog-cli.vercel.app/install.html): `sudo apt update && sudo apt upgrade`. Arch: `yay -S incog-bin`. Any distribution:

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

## New

- **Profiles get your zsh theme and plugins.** Profiles made without `--copy-shell-config` now load your Oh My Zsh theme and plugins (autosuggestions, syntax highlighting, Powerlevel10k) read-only, as incognito sessions do, and keep their own history. Your `.zshrc` and `~/.oh-my-zsh/custom/*.zsh` still stay out. A profile `.zshrc` you never edited is updated for you; an edited one is left alone. Turn it off with `[shell] host_theme = false` (`incognito_theme` still works).
- **NixOS support.** Sessions reach programs in `/nix/store`, system and per-user profiles, and `~/.nix-profile`, in every policy. Before, a session on NixOS could not start a shell.
- **Ready for distributions.** Incog builds in Debian unstable from Debian's own crates and as a nixpkgs package; both are checked on every change. The panel icon is implemented on `zbus` instead of `ksni`, with the same menu.

## Fixed

- `incog sessions | head -1` and other listings piped into a program that stops reading could crash with "Broken pipe".
- Hardened policies refused to start on systems missing a standard directory such as `/lib`.
- Eleven subcommands (`profile create`, `profile list`, `policy list`, ...) had no description in `--help` or their man pages.

## For packagers and source builds

- Building from source needs Rust 1.89 or newer (was 1.75). Dependencies: `toml` 1, `rusqlite` 0.40, `libseccomp` 0.4, `clap_mangen` 0.3, `zbus` 6.
- `--no-default-features` turns off `tray` and `bundled-sqlite` (then the system `libsqlite3` is linked).

Full list: [CHANGELOG.md](../../CHANGELOG.md).
