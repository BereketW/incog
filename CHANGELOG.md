# Changelog

All notable changes. Versions follow [SemVer](https://semver.org); pre-1.0 minor versions may change behaviour.

## Unreleased

### Fixed
- Website: on phones, lines in the home page's terminal demo overlapped once they wrapped. The demo has a fixed height and its lines were being squeezed to fit; they now keep their height and older lines scroll off the top.

### Changed
- Website: page addresses no longer end in `.html` (`incog.bereketw.me/docs`, `/cli`, `/security`); the old addresses redirect. `incog --help` prints the new ones.
- Website: on a wide screen the home page nav shows every link, as before. On a narrow one it shows Incog, Docs and Security, with a hamburger that opens the rest downward into a panel with the theme switch and Install. Tucked-away links cannot be reached by keyboard until it is open; Escape and a click outside close it.
- Website: the per-line copy buttons in the docs are large enough to tap (24px).
- Website: search engines and link previews. Every page has a canonical URL and social preview tags with an image, the home page describes Incog as software in structured data, and there is a `sitemap.xml` and `robots.txt`. Docs pages have titles and descriptions that say what the page covers, and breadcrumbs in structured data; the home page's questions are in structured data too. The site sends `X-Content-Type-Options`, `X-Frame-Options` and `Referrer-Policy` headers.
- Website: every icon is from Phosphor, as the footer credits. The copy, theme, search, GitHub and sidebar icons added recently were a different outline style. On narrow screens the nav's Docs and Security sit centred between the logo and the hamburger.
- Website: page views are counted with Vercel Web Analytics, which uses no cookies and collects no personal data; the footer says so. The `incog` tool itself has no telemetry.

## 0.1.14 — 2026-12-07

### Added
- **Much more of your shell setup is shared with sessions, not only Oh My Zsh.** Still without running your rc file:
  - Known zsh plugins and prompts when your config mentions them: `zsh-autosuggestions`, `zsh-syntax-highlighting`, `fast-syntax-highlighting`, `zsh-history-substring-search`, `zsh-completions`, `zsh-autocomplete`, `zsh-vi-mode`, `fzf-tab`, `zsh-autopair`, `zsh-you-should-use`, `zsh-z`, Powerlevel10k, Spaceship and Pure.
  - Found wherever they were installed: zinit, antidote, zplug, antigen, zgenom, sheldon, a distribution package, or a directory such as `~/.zsh/`. The plugin manager itself is not run.
  - Starship, zoxide, direnv and fzf in zsh, bash and fish, when that shell's rc sets them up. Starship's `~/.config/starship.toml` comes with it.
  - Under `~/.config` and `~/.local/share`, only a directory that is itself a known plugin (and the Starship config file) is ever shared, read-only; nothing beside it.
  - Tested live with the autosuggestions and syntax-highlighting plugins in the Oh My Zsh, by-hand, zinit and antidote layouts. The other layouts, the other plugins and the four tools are covered by fixture tests only and have not been run against the real programs.
- Website: a copy icon on every command line. On the home page, the install line and the three "Get started" commands; in the docs, each command in a terminal block copies on its own, without its trailing comment.

### Changed
- The website and the APT repository are at **https://incog.bereketw.me** (`https://incog.bereketw.me/apt`). The old address, `incog-cli.vercel.app`, keeps working, so an APT source already set up with it needs no change.

## 0.1.13 — 2026-12-07

### Added
- The panel icon's colour says what is running, matching the terminal badge: blue while only profile sessions run, orange when an incognito session is running, plain when idle. Its tooltip names them ("2 sessions running: incognito, work").

### Changed
- `incog profile create` ends with what to do next (`incog --profile NAME`, `incog profile show NAME`, setting the git identity) and no longer prints the internal ID.
- Leaving an interactive incognito session prints `incog: removed /tmp/incog-XXXX (verified gone)`.
- A session ended with `incog close` is recorded and shown as **closed**, not "interrupted". An interactive session whose shell exits non-zero (the last command you typed failed) is no longer shown as "failed"; `incog run -- cmd` still is.
- `incog profile update` says what it changed, and refuses with a hint when given nothing to change.
- Clearer messages: `incog recover` in words, "closed 1 session", `COMMAND` instead of `SHELL` in the session list, readable tool names, a git identity without an email shown as such.
- Hints that say what to do: an existing profile name, a profile in use, a missing secret reference, `incog close` without a session, an unknown policy, importing a tool that cannot be imported yet.

### Fixed
- Profiles whose `.zshrc` is the distribution's untouched new-user file (Debian and Ubuntu's `newuser.zshrc.recommended`, written by zsh on a profile's first start under early Incog versions) did not get the host theme and plugins added in 0.1.12. That file is now recognised as unedited and replaced by Incog's starter.
- With Powerlevel10k, every new session home downloaded its git helper (`gitstatusd`) before the first prompt, which stalled incognito sessions and new profiles on a slow connection and hung them offline. Sessions now use the copy already in your `~/.cache/gitstatus`, read-only.

## 0.1.12 — 2026-12-07

### Added
- **NixOS:** sessions reach programs in `/nix/store` through `/run/current-system`, `/etc/profiles` and `~/.nix-profile` (linked into the session's home), in every policy. Before, a session on NixOS could not start a shell. Nothing changes on other systems.
- `packaging/nix/package.nix`, a nixpkgs package (with `test.nix` to build it from a checkout).
- The panel icon (`incog tray`) is implemented directly on `zbus` (StatusNotifierItem and dbusmenu) instead of the `ksni` crate, which Debian does not package. Same menu and behaviour; on GNOME it no longer risks registering twice with the AppIndicator extension. It sits behind the default `tray` feature.
- Dependencies moved to the versions distributions carry: `toml` 1, `rusqlite` 0.40, `libseccomp` 0.4, `clap_mangen` 0.3 and `zbus` 6. Building from source now needs Rust 1.89 or newer (was 1.75); release binaries are unaffected.
- `bundled-sqlite` build feature (on by default): SQLite compiled in, as in release builds; without it the system `libsqlite3` is linked, as Debian policy requires.

### Fixed
- Piping a listing into a program that stops reading early (`incog sessions | head -1`, `incog version | head -1`) could crash with "Broken pipe". Commands that only print now end quietly.
- A hardened policy refused to start where a standard system directory is absent ("path does not exist: /lib" on NixOS). Missing system directories are skipped; that only grants less.
- Eleven subcommands (`profile create`, `profile list`, `policy list` and others) had no description in `--help` or their man pages.

### Changed
- **Profiles get your zsh theme and plugins too.** Profiles created without `--copy-shell-config` load your Oh My Zsh theme and plugins (autosuggestions, syntax highlighting, Powerlevel10k) read-only, as incognito sessions do, with their own history kept. A profile's `.zshrc` that is still the unedited starter is updated to do this; an edited one is left alone, and a profile with its own Oh My Zsh install keeps it. The setting is now `[shell] host_theme` (`incognito_theme` still works).

## 0.1.11 — 2026-12-06

### Added
- **APT repository** for Debian 12+, Ubuntu 22.04+ and derivatives (amd64, arm64), signed, at `https://incog-cli.vercel.app/apt`. `apt upgrade` keeps Incog current; setup is in the [install guide](docs/user/install.md). Each published release is added by a workflow (`.github/workflows/apt.yml`, `scripts/build-apt-repo.sh`).
- The `.deb` installs the repository's public key at `/usr/share/keyrings/incog-archive-keyring.gpg`, so upgrades keep it current. The signing key now expires in December 2030.
- **Documentation site:** install, guide, commands, compatibility, troubleshooting, security model, threat model and changelog share one layout, with search (Ctrl/Cmd+K), an outline of each page, Copy markdown, and previous/next links. The command reference turns each `--help` into usage, argument and option tables. Pages are rendered by `scripts/gen-site-docs.py`.

### Changed
- The website's home page and docs share one design system (`site/tokens.css`) and one light/dark theme, which follows the system until you choose and is remembered across pages and tabs.

## 0.1.10 — 2026-12-06

### Added
- **Tables for every listing on a terminal:** `incog sessions`, `profile list`, `profile show`, `policy list`, `inspect`, `doctor`, `profile credential list` and `integrations list`/`profile` draw aligned tables with colour (orange for incognito, blue for profiles, as in the session badge). They fit the terminal width: short columns never wrap, and less important ones (directory, shell, home) are hidden on narrow terminals. Sessions show short IDs and dates such as `today 11:56`. `policy list` says what each policy is for and summarises its files, network and kernel guards. `inspect` describes the session's policy in words instead of printing JSON.
- When the output is piped, the listings keep the one-line-per-item format, so scripts are unaffected. `NO_COLOR` turns colour off; `INCOG_PLAIN=1` forces the plain format.

- **Man pages:** `man incog`, and one page per command (`man incog-profile-create`, `man incog-integrations-import`, ...), in the release tarball, `.deb`, AUR and RPM packages and `install.sh`. `incog --help` points to them and to the website.
- **Website:** a [command reference](https://incog-cli.vercel.app/cli.html) and the [guide](https://incog-cli.vercel.app/docs.html), generated from `docs/user/` by `scripts/gen-site-docs.py` (run by `scripts/gen-cli-docs.sh`).
- `incog integrations import claude --project DIR`: import only that project's conversations and its lines of the prompt history (repeatable). The import now prints what it copies per category (conversations, history, skills, plugins, ...) with sizes, and skips files the profile already has, so running it again copies only what changed.

### Changed
- `incog integrations import claude` no longer copies `sessions/` (markers and keys of Claude processes running on the source), `shell-snapshots/` (a dump of your host shell's functions, aliases and `PATH`, which Incog keeps out of sessions) or `session-env/`. Claude Code recreates them in the profile.
- Incognito zsh sessions load your Oh My Zsh theme and plugins by default (autosuggestions, syntax highlighting, Powerlevel10k), read-only. Your `.zshrc` still stays out, and now so do `~/.oh-my-zsh/custom/*.zsh` files, where exports and tokens often live: the session sees only `custom/plugins` and `custom/themes`. `[shell] incognito_theme = false` gives the plain prompt.

### Fixed
- Building from source failed with `unable to find library -lseccomp` when only the libseccomp runtime library was installed, not `libseccomp-dev`. The build now links against the runtime library directly.
- A session was refused ("implicit mount exposes host identity data") when `HOME` contained `..`. `HOME` is now resolved, through `..` and symlinks, before it is compared with mount paths.

## 0.1.9 — 2026-12-06

### Added
- `scripts/feature-test.sh`: end-to-end check of every feature through the real binary, in an isolated fixture (sessions, profiles, credentials, SSH agent and signing, shells, policies, limits, allow-lists, integrations, launcher). Exits 1 on any failure. 106 checks pass on the release machine, 109 in an Ubuntu 26.04 container.
- Website: a security page (`security.html`) rendering the security model, with the per-policy table colour-coded.
- The seven policy presets are built into the binary, so a lone `incog` (from `cargo install`, or copied without `share/`) works. Files on disk still take precedence.
- `--shell` accepts a bare name (`--shell fish`), looked up on `PATH`.

### Changed
- `incog profile delete` asks before removing a profile's home (logins, history, files). Pass `--yes` in scripts; without a terminal it refuses rather than delete.
- Session options (`--window`, `--profile`, `--policy`, `--max-age` and the rest) belong to bare `incog` and `incog run` (before or after `run`), not every subcommand, so `incog profile create --help` lists only its own options.
- A command that cannot be started exits `127` (not found) or `126` (not executable or not allowed), as in a shell, with a plain `incog: cmd: command not found`.

### Fixed
- Starting Incog from your home directory (a fresh terminal) failed with "implicit mount exposes host identity data". The session now starts in its own home and says why the directory is not shared; any other directory is shared as before.
- `incog doctor` warned "unshare mount probe inconclusive" on Ubuntu 24.04+, where AppArmor blocks plain `unshare` but bubblewrap works. It now checks with bubblewrap.
- `--shell /bad/path` claimed no shell was installed; it now names the path.
- `profile show` and `profile credential` for a missing profile give `E-PROFILE-NOT-FOUND` and exit 6, like `--profile`.
- `incog profile show` shows the profile's git name and email.
- Shell support checked interactively for ksh, mksh and dash (badge and history), alongside bash, zsh and fish.

## 0.1.8 — 2026-12-06

### Added
- `agent-strict` policy preset: like `agent`, but only the hosts Claude Code, Codex, GitHub and the npm, Yarn, PyPI and crates.io registries need, through the `allow_domains` proxy. No DNS or UDP, and no Linux 6.7 requirement.
- **Security model** ([docs/user/security-model.md](docs/user/security-model.md)): what each policy enforces, what can still reach the host, what survives a session, and what happens on a crash, with measured results. The threat model is rewritten to match.
- `scripts/security-audit.py`: runs a probe inside a session for each policy, using your real desktop environment with fake secrets planted, and reports what was reachable (keys, tokens, desktop and agent sockets, host processes, kernel interfaces, network, localhost). It exits with status 1 if a boundary failed.

### Security
- The hardened policies (`project`, `restricted`, `agent`, `agent-strict`) now also block new namespaces created through `clone` and `clone3`. Blocking `unshare` alone left nested user namespaces open, and with them kernel interfaces such as nftables that many privilege escalations use. `clone3` now fails with `ENOSYS`, so C libraries fall back to `clone`, as under Docker. Headless Chrome needs `--no-sandbox` in these policies, as it does in Docker.
- The hardened policies also block `io_uring` and the newer mount system calls (`fsopen`, `fsmount`, `move_mount`, `open_tree` and others).
- Closing the terminal window (`SIGHUP`), `kill`/logout (`SIGTERM`) and Ctrl+C on `incog run -- cmd` now end the session cleanly. Before, Incog itself was killed, so an incognito session's home and record stayed on disk until the next `incog` command. The sandbox is asked to stop and killed after 3 seconds.
- Host allow-list proxy: names matched only by a wildcard (`*.example.com`) may no longer resolve to private-network addresses (`10/8`, `172.16/12`, `192.168/16`, `100.64/10`, `fc00::/7`), so a name under the wildcard cannot be pointed at your LAN. List an internal host's exact name or IP to reach it. `0.0.0.0/8` and NAT64-mapped loopback are refused for all names.
- Host allow-list proxy: at most 256 connections at once per session; more get `503`. Before, every connection took a host thread with no limit. The request parser is now fuzz-tested.

## 0.1.7 — 2026-12-05

### Added
- **Host allow-lists:** `[network] allow_domains = ["github.com", "*.npmjs.org"]` in a restricted policy. The session gets its own network namespace and reaches out only through a filtering proxy Incog runs outside the sandbox: listed hosts on listed ports (80 and 443 by default), no direct TCP, UDP or DNS. Works on any kernel. HTTP clients use it through `HTTPS_PROXY`/`HTTP_PROXY`; git and `ssh` go through it on port 22. Names that resolve to loopback or link-local addresses are refused. Blocked destinations are listed when the session ends.
- **OpenPGP signing in profiles:** `incog profile update work --gpg-agent` forwards the host gpg-agent's restricted extra socket (sign and decrypt; no key export or deletion). The profile's OpenPGP signing key's public half is imported at session start, so signed commits work as they do on the host. Policy key: `[process] allow_gpg_agent`.
- **More shells:** dash, ksh and mksh get the session badge and tab title through `$ENV` (`~/.incog/prompt.sh`); Nushell through `config.nu` (`~/.incog/prompt.nu`), with history kept in the profile or deleted with the temporary home. All of them start interactive, and `incog doctor` lists them.
- **Session colour beyond kitty:** WezTerm, Ghostty, GNOME Terminal and other VTE terminals, Konsole, foot, Alacritty and xterm get the background tinted orange (incognito) or blue (profile) while a session runs, and put back exactly afterwards. Terminals that do not report their background are left alone.

### Fixed
- `ssh` (and git over SSH) failed in every session on systems whose `/etc/ssh/ssh_config.d` holds root-owned files, such as Ubuntu with systemd's `20-systemd-ssh-proxy.conf`: "Bad owner or permissions". Sessions now see user-owned copies of those files.

## 0.1.6 — 2026-12-05

### Fixed
- Sessions started at the same moment could delete each other's temporary home (`bwrap: Can't find source path /tmp/incog-...`): the start-up recovery sweep removed homes whose session was not recorded yet. Sessions are now recorded before their home exists, and the sweep leaves homes younger than two minutes alone.

### Added
- `agent` policy preset for AI coding agents: like `project`, but outgoing TCP only to ports 22, 80 and 443, so the agent cannot reach local services (Linux 6.7+).
- npm/pnpm and Docker CLI adapters: registry logins per profile (`npm_config_userconfig`, `DOCKER_CONFIG`); host `~/.npmrc` and `~/.docker` stay out. `incog integrations inspect TOOL` shows each adapter's versions, paths, authentication, state, cleanup and limits.
- The session banner shows network and storage status next to the policy (`policy agent · network: TCP 22, 80, 443 only · temporary home`).
- `incog sessions` shows `terminating` and `cleaning` while a session ends; `incog inspect` shows start time, cleanup result, the temporary home as an owned resource and the policy snapshot.
- Cleanup is verified: a temporary home that still exists after removal is reported and left for `incog recover`.
- `incog policy validate` with no name checks every policy; `incog policy inspect` with no name shows the default.
- Profiles record `created_at`/`updated_at`; credential references get an id and creation time.
- `scripts/bench.sh` measures start-up, cleanup, memory and concurrent sessions (SRS 16.5).

### Changed
- Session database schema version 2 (new columns and a `session_resources` table); older databases are migrated on first use.

## 0.1.5 — 2026-12-02

### Security
- `deny` rules now hide paths under allow-by-default policies (`private`, `standard`, custom); they were ignored before.
- Incog's data dir, profile homes, locks and runtime files are owner-only (`0700`, database `0600`); existing installs are tightened on the next run.
- Incognito sessions leave no row in the session history once cleaned up.

### Fixed
- Sessions failed to start on Debian 12 (`bwrap: Can't create file at /lib64/ld-linux-x86-64.so.2`): the dynamic linker there is an absolute symlink, which bwrap cannot bind over. Linker paths that are symlinks are no longer bound separately.
- zsh profile sessions kept no history (zsh's `SAVEHIST` defaults to 0) and pointed `HISTFILE` at `.bash_history`. zsh now uses `.zsh_history` with `SAVEHIST=5000`.

### Changed
- Supervisor PID files live in `$XDG_RUNTIME_DIR/incog` (falling back to the data dir); the tray lock and kitty logo use an owner-only runtime dir that refuses symlinks or other owners, instead of a shared `/tmp/incog`.
- Profile environment entries are validated: shell variable names only, and Incog-managed names (`HOME`, `INCOG_*`, `SSH_AUTH_SOCK`, `GIT_CONFIG_GLOBAL`, `HISTFILE`) are rejected. A profile that sets one of these no longer loads until the entry is removed.

### Added
- `incog inspect <session>`, `incog completion <shell>`, `incog profile edit <name>`.
- `--name` to label a session and `--project DIR` to start in a project; `close` and `inspect` take an id, id prefix or name.
- `incog sessions` shows the name and working directory.
- `incog close --all` asks for confirmation (`--yes` to skip; refuses when not interactive).
- Completion scripts in the release tarball, `.deb` and AUR package.
- Credentials from secret managers: `incog profile credential add PROFILE NAME --env VAR -- COMMAND` runs the command at session start and passes the secret only through that session's environment (FR-044, FR-046).
- RPM packaging (`packaging/rpm/incog.spec`, `scripts/build-rpm.sh`).
- Docs: generated CLI reference (`docs/user/cli.md`), shell/distro compatibility, troubleshooting guide, `CONTRIBUTING.md`.
- Config: `[general] cleanup_on_exit`, `[privacy] persist_ephemeral_metadata`, and `[defaults]` (`network = "disabled"` cuts the network for every session).
- `project` policy preset: only system files (read-only) and the project directory (writable), with network.
- Restricted network: `[network] mode = "restricted"` with `allow_tcp_ports` (Landlock, Linux 6.7+; fails closed).
- `[limits]` in policies: `max_processes`, `max_memory_mb`, `max_cpu_percent` (systemd user scope) and `max_open_files`.
- `--preview` shows what a session would be allowed to do without starting it; `policy inspect` prints the same summary.
- Default-deny policies with network get the resolver files (`/etc/resolv.conf`, `/etc/hosts`) explicitly.
- Session expiry: `--max-age` and `--idle-timeout` (and `max_session_age` / `idle_timeout` in config for incognito sessions) close the session and clean up.
- Git signing in profiles: `--git-signing-key`, `--git-signing-format`, `--sign-commits` (SSH signing works through the forwarded agent).
- `incog profile tool add|remove|list`: keep a CLI tool's config inside the profile home via an env var.
- `incog profile env <name>`: the environment a profile session gets, secrets redacted.
- Errors show a diagnostic id (`error[E-...]`), the failed operation and a suggested action.
- `--debug` (debug logging with a disclosure notice) and `INCOG_LOG_FORMAT=json` (structured `session.start` / `session.end` events).
- `incog doctor` lists installed shells and checks restricted-network and resource-limit support.
- Config, profile and policy files carry a format `version`; files from a newer Incog are refused with a clear error. Unknown `[defaults]` keys are errors.

## 0.1.4 — 2026-12-02

### Security
- Sessions get a minimal private `/dev` (`bwrap --dev`) instead of the host's: no host `/dev/shm`, no other terminals' `/dev/pts`, no raw devices. GPU devices (`/dev/dri`, `/dev/nvidia*`) are no longer visible inside sessions.

### Added
- `incog doctor` reports `host_socket_isolation` (Landlock scopes, Linux 6.12+).
- Panel (tray) icon: `incog tray`.
- `SECURITY.md` and GitHub private vulnerability reporting.
- Website (`site/`, GitHub Pages) with a live terminal demo; README "Why Incog?" comparison.

## 0.1.3 — 2026-12-02

Includes 0.1.1 and 0.1.2, which were not published separately.

### Security
- Sandboxes that share the host network could connect to host abstract unix sockets (e.g. kitty remote control) and type into host terminals. Landlock now scopes abstract sockets and signals (Linux 6.12+).
- `incog close` / `recover` now terminate sandboxes (previously no-ops).
- Host `~/.codex` (including `auth.json`) is no longer mounted into sessions; tool mounts are narrow.
- Bare `incog` uses a temporary home; only `--policy standard` exposes the real home.
- Landlock / seccomp fail closed under `restricted`; the TIOCSTI guard cannot be bypassed with high ioctl bits.

### Added
- Session indicator: tab title, prompt badges (zsh, bash, fish), start banner with the Incog mark.
- kitty: logo, tab colour and background tint while a session runs.
- `--window`: new terminal window with the Incog icon in the dock.
- `incog pick` (Ctrl+Alt+I), `incog desktop install`.
- Per-profile SSH agent (`--ssh-agent`); job control in interactive sessions.
- `[shell] incognito_theme`: host Oh My Zsh theme in incognito without the host `.zshrc`.
- Prebuilt x86_64 / aarch64 releases, `.deb`, one-line installer.

### Fixed
- Oh My Zsh / Powerlevel10k in copied-shell profiles only worked in the first session; `~/.p10k.zsh` now shared (no configuration wizard).

## 0.1.0 — 2026-12-01

Initial public beta. Affected by the security issues fixed in 0.1.3.
