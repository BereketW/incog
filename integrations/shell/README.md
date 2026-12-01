# Profile shell bootstrap

Incog profile sessions use a **managed `HOME`**, not your host dotfiles. Each profile gets its own shell config so identities stay separate.

## Default: minimal template

On `incog profile create`, Incog installs a small starter config for **bash**, **zsh**, and **fish** under the profile home:

| Shell | File in profile `HOME` |
|-------|-------------------------|
| bash | `.bashrc` (identity), `.bash_profile` → sources `.bashrc` on login shells |
| zsh | `.zshrc` (from [../zsh/incog-profile.zsh](../zsh/incog-profile.zsh)) |
| fish | `.config/fish/config.fish` |

Every template sources **`$HOME/.profile.incog`** (profile name, env vars). **`~/.incog/prompt.zsh`** registers a **Powerlevel10k** segment (`󱦰 personal`) or prefixes plain zsh — visible beside your path (e.g. `󱦰 personal` before `~/personal/incog`).

You keep **host `PATH`** and **system packages** (`/usr`, …); you do **not** automatically get host `~/.zshrc`, omz, or starship unless you copy or install them into the profile.

## Optional: copy host startup file

One-shot import of your host rc file into the profile (wrapped so Incog identity still applies):

```bash
incog profile create personal --copy-shell-config
incog profile import-shell-config personal
```

This copies the host `.zshrc` / `.bashrc` / fish config **into the profile only**. On each profile session, Incog **read-only binds** host trees your rc references (e.g. `~/.oh-my-zsh`, `~/powerlevel10k`, custom plugin dirs) into `$HOME` inside the profile when they are not already present locally — so autosuggestions, syntax highlighting, and themes work without cloning omz into the profile.

Re-run `incog profile import-shell-config NAME` after you change host plugins, then start a **new** profile shell.

## Host machine: source helpers from `~/.bashrc`

On the **host** (outside Incog), add helpers once:

```bash
source /path/to/incog/integrations/bash/incog.bash
```

Or copy from [../bash/bashrc.snippet](../bash/bashrc.snippet).

## Editing

```bash
incog profile show personal   # see home path
$EDITOR ~/.local/share/incog/profiles/personal/.zshrc
```

Changes persist with the profile; they never touch your host `~/.zshrc`.