# Incog v0.1.14: your shell, however you set it up

Sessions now pick up far more of your shell setup than Oh My Zsh, still without running your rc file.

## Install / upgrade

Debian and Ubuntu with the [APT repository](https://incog.bereketw.me/install.html): `sudo apt update && sudo apt upgrade`. Arch: `yay -S incog-bin`. Any distribution:

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

## New

- **Known zsh plugins and prompts, from any plugin manager.** When your config mentions them, incognito sessions and profiles load `zsh-autosuggestions`, `zsh-syntax-highlighting`, `fast-syntax-highlighting`, `zsh-history-substring-search`, `zsh-completions`, `zsh-autocomplete`, `zsh-vi-mode`, `fzf-tab`, `zsh-autopair`, `zsh-you-should-use`, `zsh-z`, Powerlevel10k, Spaceship and Pure. They are found wherever they were installed: Oh My Zsh, zinit, antidote, zplug, antigen, zgenom, sheldon, a distribution package, or a directory such as `~/.zsh/`.
- **Starship, zoxide, direnv and fzf** in zsh, bash and fish, when that shell's rc sets them up. Starship's `~/.config/starship.toml` comes with it.
- **Still private.** Your rc file is read for these known pieces and never run, so exports, aliases and tokens in it stay out. Under `~/.config` and `~/.local/share`, only a directory that is itself a known plugin is shared, read-only, and nothing beside it.
- **Website:** a copy icon on every command line.

Tested live with the autosuggestions and syntax-highlighting plugins in the Oh My Zsh, by-hand, zinit and antidote layouts. The other layouts, plugins and the four tools are covered by fixture tests and have not been run against the real programs; reports are welcome.

## Changed

- The website and the APT repository are at **https://incog.bereketw.me**. The old address keeps working; an APT source already using it needs no change.

Full list: [CHANGELOG.md](../../CHANGELOG.md).
