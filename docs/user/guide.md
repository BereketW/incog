# Incog user guide

## Concepts

- **Incognito** (`incognito` / `incog --temporary`) — disposable home, no long-lived shell history in your real `~`. Starts in the **directory where you ran the command**.
- **Profile** (`incog-profile NAME`) — persistent managed identity: separate home, git config, optional Claude/Codex trees, credentials.
- **Policy** — filesystem and network rules (`private`, `restricted`, …). Default: `private`.

Bare `incog` and unprofiled `incog run` use a temporary home by default. `incog --policy standard` explicitly uses your real home with write access. The directory you start in is shared with the session, except your home itself, a directory above it, or one holding keys and logins (`~/.ssh`, `~/.config`, ...): from there the session starts in its own home and says so.

The launch directory is writable unless an explicit policy mount already makes it read-only. Imported Claude workspace mounts are read-only; when the same directory is the launch directory, the launch-directory grant takes precedence and it is writable.

## Everyday commands

```bash
incog doctor
incog sessions                 # running sessions; --all for history
incog inspect build            # one session: id, id prefix or name
incog close build
incog close --all              # asks first; --yes to skip

incognito
incog --profile personal
incog --profile work --name build --project ~/src/app   # named, starts in that project
incog run --profile work -- npm test
incog --max-age 2h --idle-timeout 20m   # any session: close after 2h, or 20 min idle

incog profile list
incog profile create work --description "Day job"
incog profile edit work                   # $EDITOR, validated before it is saved
incog profile import-shell-config work    # host zshrc + omz mounts
incog integrations import claude --profile personal --from host --full
```

Incognito sessions are not kept in `incog sessions --all` once they end and their temporary home is removed. Profile sessions are.

On a terminal, listings (`sessions`, `profile list`, `profile show`, `policy list`, `inspect`, `doctor`) are drawn as tables sized to the window; short IDs and names work wherever an ID is asked for. Piped into another program they print one line per item, a format scripts can rely on. `NO_COLOR=1` drops the colour; `INCOG_PLAIN=1` gives the one-line format on a terminal too.

Shell completion is installed by the release tarball, `.deb` and AUR package. To set it up by hand: `incog completion zsh > ~/.local/share/zsh/site-functions/_incog` (that directory must be in `fpath`), `incog completion bash > ~/.local/share/bash-completion/completions/incog`, or `incog completion fish > ~/.config/fish/completions/incog.fish`.

## Shell integration

Host machine (once): see [integrations/shell/README.md](../../integrations/shell/README.md).

**Your Oh My Zsh, theme and plugins**

| Session | What you get |
|---------|--------------|
| Profile made with `--copy-shell-config` (or after `incog profile import-shell-config NAME`) | Your copied `.zshrc`, with host `~/.oh-my-zsh`, `~/powerlevel10k`, custom plugins and `~/.p10k.zsh` bound **read-only** |
| Other profiles | A starter `.zshrc` that loads your shell's theme and plugins read-only (not your host `.zshrc`), with the profile's own history. Edit it freely; remove its theme block, or install Oh My Zsh inside the profile, to manage the shell yourself |
| Incognito | Your shell's theme and plugins, read-only (see below), but **not** your rc files: exports, aliases and tokens kept there stay out. History is not saved. |
| Incognito and profiles, with `host_theme = false` | A clean zsh with only the Incog badge |

**What is shared from your shell setup.** Incog reads your shell config for a list of known things and never runs it, so exports, aliases and tokens written there stay out:

- **Oh My Zsh:** your `ZSH_THEME` and `plugins=(...)`, with Oh My Zsh itself and its custom plugins and themes. The scripts in `~/.oh-my-zsh/custom/*.zsh` are not shared.
- **Known zsh plugins and prompts**, when your config mentions them: `zsh-autosuggestions`, `zsh-syntax-highlighting`, `fast-syntax-highlighting`, `zsh-history-substring-search`, `zsh-completions`, `zsh-autocomplete`, `zsh-vi-mode`, `fzf-tab`, `zsh-autopair`, `zsh-you-should-use`, `zsh-z`, and the prompts Powerlevel10k (with `~/.p10k.zsh`), Spaceship and Pure.
- **Wherever a plugin manager put them:** zinit, antidote, zplug, antigen, zgenom and sheldon, a distribution package under `/usr/share`, or a directory such as `~/.zsh/`. Incog loads the plugin files itself; the manager is not run. Each plugin's own directory is bound read-only and nothing beside it.
- **Tools set up with one line in your rc**, in zsh, bash and fish: Starship (with `~/.config/starship.toml`), zoxide, direnv and fzf.

Not carried over: aliases, functions and exports, plugins not in the list above, and other frameworks (Prezto, Oh My Bash, Bash-it, Oh My Fish). To get your whole shell config in a profile, copy it: `incog profile create NAME --copy-shell-config` or `incog profile import-shell-config NAME`.

For a plain prompt in incognito and profiles, in `~/.config/incog/config.toml`:

```toml
[shell]
host_theme = false
```

Sessions can use the shared theme files but cannot change them on the host. To customise a profile's shell independently, install Oh My Zsh inside the profile; a real install there takes precedence over the host bind.

Prompt badge: orange `incognito` or a blue profile name (a Powerlevel10k segment when p10k is loaded).

## Claude / Codex in profiles

- Config lives under the profile home (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`).
- Import host sessions: `incog integrations import claude --profile NAME --from host --full`.
- Host project paths listed in Claude `projects/` are **read-only** mounted at the same absolute path (not whole `$HOME`).
- For an agent you let run commands on its own, use the `agent` policy: `incog --profile work --policy agent`. It can reach the internet over HTTPS and git over SSH, but not services on your machine (databases, dev servers, the Docker API). `agent-strict` goes further: only the hosts Claude Code, Codex, GitHub and the main package registries need. Copy `policies/agent-strict.toml` to `~/.config/incog/policies/` under a new name to change the list.

## npm, pnpm and Docker in profiles

Registry logins are per profile. Sessions point `npm_config_userconfig` at the profile's `~/.npmrc` (pnpm follows the profile's XDG dirs) and `DOCKER_CONFIG` at the profile's `~/.docker`. Your host `~/.npmrc` and `~/.docker/config.json` are not visible. The Docker daemon socket is never mounted by Incog.

`incog integrations list` shows what is installed; `incog integrations inspect docker` lists what each adapter changes, where it keeps state and its limits.

## Knowing where you are, and switching

- **Inside a session** the prompt starts with a coloured badge (orange `incognito`, blue for a profile name), the terminal tab is titled `incog: NAME · ~/dir`, and a one-line banner with the Incog mark is shown at start. Terminals that draw images (kitty, WezTerm, Ghostty, iTerm2) show the mark as a picture. Set `INCOG_NO_INDICATOR=1` to turn the banner and title off.
- **In kitty** (remote control on, the default `allow_remote_control socket-only` is enough) your own window changes while the session runs: the Incog logo appears in the top-right corner, the tab turns orange (incognito) or blue (profile), and the background takes a slight tint. All three go back when you exit. Only that window is touched.
- **`--window`** opens the session in a new terminal window that the desktop shows with the **Incog icon** in the dock and Alt+Tab, grouped apart from your normal terminals: `incog --window --profile work`, `incognito --window`. On Wayland a window's icon is fixed when it opens, so this is the only way to get the real icon. Works with kitty, WezTerm, foot and Alacritty; GNOME Terminal, Ptyxis and Konsole open the window with their own icon.
- **Ctrl+Alt+I** (with the shell helpers sourced) opens a menu: incognito, each profile, restricted, a new profile, doctor. The same menu is `incog pick`.
- **Panel icon:** `incog tray` puts the Incog mark in your top bar. It turns blue while profile sessions run and orange when an incognito session is running (the colours of the terminal badge), and its tooltip names what is running; its menu lists running sessions (with Close), opens new incognito, profile or restricted windows, and has a "Start at login" switch. Works on KDE and most desktops; on GNOME it needs the AppIndicator extension (enabled by default on Ubuntu).
- **App launcher:** `incog desktop install` adds "Incog" with its icon to your desktop's app grid. Right-click it for one entry per profile; each opens a new Incog-icon window (`--window`) already in that session. On GNOME, new apps go to the last page of the grid: press Super and type `incog` to find it. Profiles you create or delete later are added or removed automatically. `incog desktop remove` takes it out again.

Icons are from [Phosphor Icons](https://phosphoricons.com) (MIT).

## Git signing and tool configs in profiles

```bash
# SSH commit signing through the forwarded agent (needs --ssh-agent):
incog profile update work --ssh-agent --git-signing-format ssh \
  --git-signing-key "key::$(cat ~/.ssh/id_ed25519.pub)" --sign-commits

# OpenPGP commit signing through the forwarded gpg-agent:
incog profile update work --gpg-agent --git-signing-key 0xYOURKEYID --sign-commits

# Keep a tool's config in the profile home even if it ignores $HOME/XDG dirs:
incog profile tool add work gh GH_CONFIG_DIR=.config/gh
incog profile tool list work

incog profile env work      # what a session gets; secret values shown as [REDACTED]
```

Profile environment names must be valid shell names, and Incog's own variables (`HOME`, `INCOG_*`, `SSH_AUTH_SOCK`, `GIT_CONFIG_GLOBAL`, `HISTFILE`) cannot be overridden.

## SSH agent in profiles

Off by default (AC-010). To use your host agent for `git push` / `ssh` in a profile:

```bash
incog profile create work --ssh-agent        # or, for an existing profile:
incog profile update work --ssh-agent        # --no-ssh-agent to turn it off
```

The agent socket is mounted read-only at `/run/incog/ssh-auth.sock` and `SSH_AUTH_SOCK` points there. Your private keys stay in the host agent; code in the session can *use* them while the session runs but cannot read them. Under default-deny policies such as `restricted`, the profile switch is ignored with a warning; only `allow_ssh_agent = true` in the policy itself can enable it there.

## gpg-agent in profiles

Off by default. `--gpg-agent` (`--no-gpg-agent` to turn it off) forwards your host gpg-agent's *extra* socket, the restricted one GnuPG provides for remote use: the session can sign (and decrypt) with your host keys, with the passphrase asked by your host's pinentry, but cannot export, import or delete keys. When the profile has an OpenPGP `--git-signing-key`, its public key is copied into the profile's keyring at session start, so `git commit -S` works without importing anything. The same rules as the SSH agent apply: ignored under default-deny policies unless the policy sets `allow_gpg_agent = true`.

## Policies

```bash
incog policy list
incog policy show restricted
incog policy validate                 # check every policy file
incog policy inspect                  # the policy a bare `incog` would use
incog policy inspect project          # effective permissions, in words
incog --policy project --preview      # what this session would get; does not start it
incog --policy restricted --temporary
```

| Preset | Home | Files | Network |
|---|---|---|---|
| `private` (default) | temporary | system read-only, working dir writable | host |
| `ephemeral` | temporary | like `private` | host |
| `project` | temporary | only system files read-only and the project writable; `~/.ssh`, `~/.gnupg`, `~/.aws` hidden | host |
| `restricted` | temporary | like `project` | none |
| `agent` | temporary | like `project` | outgoing TCP to 22, 80, 443 only, to any host (local services only on those ports); UDP and DNS unfiltered; Linux 6.7+ |
| `agent-strict` | temporary | like `project` | only listed hosts (Claude Code, Codex, GitHub, npm, PyPI, crates.io) through Incog's proxy; no DNS or UDP; any kernel |
| `standard` | your real home | everything | host |

Restricted network (Linux 6.7+): outgoing TCP only to the listed ports, and no listening on TCP. UDP (so DNS) and unix sockets are not affected. If the kernel cannot enforce it, the session does not start.

```toml
[network]
mode = "restricted"
allow_tcp_ports = [443, 22]
```

Restricted to hosts: add `allow_domains` and the session can reach only those hosts. It gets its own network namespace with nothing but loopback, so there is no direct TCP, no UDP and no DNS. Its only way out is a proxy Incog runs outside the sandbox, which connects to the listed hosts on the listed ports (80 and 443 if `allow_tcp_ports` is empty). This works on any kernel; it doesn't need Landlock network rules.

```toml
[network]
mode = "restricted"
allow_domains = ["github.com", "*.github.com", "*.githubusercontent.com", "registry.npmjs.org", "api.anthropic.com"]
allow_tcp_ports = [443, 22]
```

- `github.com` matches only that name; `*.github.com` matches every name below it but not `github.com` itself. An IP address (`10.0.0.5`) matches only that address.
- Programs find the proxy through `HTTPS_PROXY`, `HTTP_PROXY` and `ALL_PROXY`, which curl, git, npm, pnpm, pip, cargo, Go, Claude Code and Codex all use; Node's own `fetch` gets it through `NODE_USE_ENV_PROXY=1`. A program that ignores these variables cannot connect at all.
- With port 22 allowed, `ssh` and git over SSH go through the proxy as well (`GIT_SSH_COMMAND`, plus a `ProxyCommand` for plain `ssh` where `/etc/ssh` is visible).
- A name that resolves to this machine or to a link-local address (such as cloud metadata at `169.254.169.254`) is refused, even when it is listed; list the IP itself if you mean it.
- A name matched only by a wildcard must also resolve to a public address: anyone who controls a name under `*.example.com` could point it at your LAN. To reach an internal host (`10.x`, `192.168.x`, `100.64.x`, `fd00::/8`), list its exact name (`git.corp.example`) or its IP.
- The proxy serves at most 256 connections at once per session.
- An allow-list limits where traffic goes, not what it carries: a session can still upload to any listed host. See [security-model.md](./security-model.md#2-what-can-still-reach-the-host).
- When the session ends, Incog lists the destinations it blocked, so you know what to add.

Resource limits. `max_processes`, `max_memory_mb` and `max_cpu_percent` put the session in its own systemd user scope (cgroup), so they need a systemd user session; `max_open_files` works everywhere.

```toml
[limits]
max_processes = 200
max_memory_mb = 4096
max_cpu_percent = 200   # two cores
max_open_files = 4096
```

`restricted` disables network and requires Landlock and seccomp. If either cannot be applied, the session fails before the payload runs. Custom policies can use `landlock = "best_effort"` or `seccomp = "best_effort"` to allow a warning and reduced hardening, or `"off"` to disable it. Legacy `true` means `"required"`; `false` means `"off"`. Restricted system configuration mounts are limited to account, loader, timezone, and certificate files.

To hide something even from an allow-by-default policy, add a `deny` rule. Denied directories appear empty and unreadable inside the session, and denied files read as empty; neither can be written. A deny rule wins over the system directories, your home and the working directory. An *allow* rule for a path inside a denied one is rejected as ambiguous.

```toml
# ~/.config/incog/policies/work.toml
name = "work"
[filesystem]
default = "allow"
[[filesystem.rules]]
path = "~/.aws"
access = "deny"
```

## Configuration

`~/.config/incog/config.toml` (all keys optional):

```toml
version = 1                      # file format; newer files are refused, not half-read

[general]
default_policy = "private"
default_shell = "zsh"
cleanup_on_exit = true           # false: keep an incognito home after exit (path is printed)
max_session_age = "8h"           # incognito sessions close after this long
idle_timeout = "30m"             # ... or after this long without keyboard input (at least 1m)

[privacy]
show_ephemeral_disclaimer = true
persist_ephemeral_metadata = false  # true: keep incognito sessions in `sessions --all`

[shell]
host_theme = true                # your Oh My Zsh theme/plugins in incognito and profiles (not .zshrc)

[defaults]
network = "host"                 # "disabled": no network in any session
history = "isolated"             # the only supported value
environment = "allowlist"        # the only supported value
```

Profile files (`~/.config/incog/profiles/*.toml`) and policy files carry the same `version` key. Files without it are version 1.

## Secrets from a password manager

Instead of storing a token in a profile, reference the command that prints it. Incog runs it on the host when a profile session starts and puts the output into one environment variable of that session; the secret is never written to disk, the profile file or the session database, and is gone when the session ends.

```bash
incog profile credential add work github --env GH_TOKEN -- pass show work/github
incog profile credential add work npm --env NPM_TOKEN -- secret-tool lookup service npm
incog profile credential list work
```

The command runs without a shell and can prompt in your terminal (for example for a GPG passphrase). If it fails or prints nothing, the session does not start. Processes of your own user on the host can read a running session's environment, as with any environment variable.

## Diagnostics

Errors name a diagnostic id, the operation that failed and a safe next step:

```
error[E-PROFILE-NOT-FOUND]: profile not found: wrok
  operation: start session
  try: list profiles with `incog profile list`
```

`incog --debug ...` logs debug detail to stderr for that run (secret-looking values redacted, nothing written to disk). `INCOG_LOG_FORMAT=json` prints structured events (`session.start`, `session.end`) as JSON lines; `RUST_LOG` sets the level. `incog doctor` also lists installed shells and whether restricted networks and resource limits are available.

## Recovery

After a crash or killed sandbox:

```bash
incog recover
```

Clears stale session rows and ephemeral temp dirs where safe.

## Limitations (see also [security-model.md](./security-model.md) and [threat-model.md](./threat-model.md))

- Not a VM; host kernel bugs and misconfiguration can break isolation.
- The project directory is writable, and anything a session writes there (git hooks, `.git/config`, build scripts, `.envrc`) runs with your full privileges if you later use it outside Incog. Review changes, including in `.git/`, after an untrusted session.
- `private` and `project` share your network, so sessions can reach services listening on your localhost. Use `restricted` or `agent-strict` to cut that off.
- Terminal emulators may keep scrollback outside Incog’s control.
- Profile sessions with host workspace mounts can **read** host project trees you imported into Claude metadata.
- `sudo incog` is unsupported — use your normal user shell with `incog` on `PATH`.