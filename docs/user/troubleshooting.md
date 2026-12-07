# Troubleshooting

Start with `incog doctor`. Every error names a diagnostic id (`error[E-...]`), the operation that failed and a next step; this page expands on the common ones. `incog --debug ...` shows what Incog decided for one run (secrets redacted, nothing saved).

## A session will not start

| Symptom | Cause and fix |
|---|---|
| `E-SANDBOX-UNAVAILABLE`: bubblewrap not installed | Install the `bubblewrap` package (`apt install bubblewrap`, `dnf install bubblewrap`, `pacman -S bubblewrap`). |
| doctor: `bwrap_smoke` fails, "Operation not permitted" / user namespaces | Unprivileged user namespaces are off. Debian-based: `sudo sysctl -w kernel.unprivileged_userns_clone=1`. Ubuntu 24.04+ limits them with AppArmor; the distro's own `bubblewrap` package is allowed, a `bwrap` built into `/usr/local` is not. Use the packaged one. |
| `restricted` fails with a Landlock or seccomp error | `restricted` requires both and refuses to run without them. Check `incog doctor` (Landlock needs Linux 5.13+ and `lsm=...landlock` on the kernel command line). For a softer policy, copy `restricted.toml` and set `landlock = "best_effort"`. |
| A policy with `mode = "restricted"` network fails | Needs Landlock network rules (Linux 6.7+). `incog doctor` shows `restricted_network`. |
| A policy with `[limits]` fails: "needs a systemd user session" | Process, memory and CPU limits use `systemd-run --user --scope`. They do not work over plain `su` or in containers without systemd; `max_open_files` works everywhere. |
| `E-PROFILE-LOCKED` | Another session uses that profile. `incog sessions`, then `incog close <name or id>`. If the other session crashed, `incog recover`. |
| `E-POLICY-AMBIGUOUS`: allow rule inside a denied path | A deny rule may sit inside an allowed path, not the other way round. Remove one of the two rules. |
| "implicit mount exposes host identity data" | You started Incog from a directory that contains your home (for example `/` or `/home`). `cd` into a project, or pass `--project DIR`. |
| `E-POLICY-INVALID` ... "upgrade Incog" | The config, profile or policy file was written for a newer Incog (`version = 2` or higher). Upgrade, or remove the newer keys. |

## Inside a session

| Symptom | Cause and fix |
|---|---|
| No network or DNS | `restricted` has no network by design. `project` and custom default-deny policies get `/etc/resolv.conf` and `/etc/hosts`; if your resolver lives elsewhere, add it as a read rule. `[defaults] network = "disabled"` in `config.toml` turns the network off everywhere. |
| `git push` over SSH asks for a password | The SSH agent is not forwarded by default. `incog profile update work --ssh-agent` (never under default-deny policies), or `allow_ssh_agent = true` in a policy. |
| A tool cannot find its login | Profile sessions have their own home. Log in once inside the profile, or import: `incog integrations import claude --profile work --from host`. |
| Shell theme or plugins missing in a profile or incognito | They load by default; check `[shell] host_theme` is not `false`, and that the profile's `.zshrc` still sources `~/.incog/host-theme.zsh`. Shared: Oh My Zsh, Powerlevel10k, Starship, and the common zsh plugins you source yourself ([guide](guide.md#shell-integration)). Other plugin managers (zinit, antidote) and plugins under `~/.config` are not; run `incog profile import-shell-config NAME` to copy your whole `.zshrc` into a profile. |
| Session closed by itself | `--max-age` / `--idle-timeout`, or `max_session_age` / `idle_timeout` in `config.toml`. Incog prints which one. |
| `ulimit -n` is low, or "Cannot fork" | The policy sets `[limits]`. `incog --policy NAME --preview` shows them. |

## Leftovers and cleanup

- `incog recover` closes sessions whose process is gone and removes their temporary homes. It never removes a home it did not create (ownership marker).
- With `cleanup_on_exit = false`, incognito homes are kept on purpose and `recover` leaves them; delete them yourself when done.
- Incognito sessions do not appear in `incog sessions --all` after they end (unless `persist_ephemeral_metadata = true`).

## Desktop

- **Launcher not visible in the GNOME app grid:** new apps go on the last page; search for "Incog".
- **No panel icon from `incog tray` on GNOME:** enable the AppIndicator extension (on by default on Ubuntu).
- **Window icon is the terminal's, not Incog's:** only kitty, WezTerm, foot and Alacritty can set a per-window app id; see `--window` in the [guide](./guide.md).

## Reporting a problem

Include `incog version`, `incog doctor` and the `error[E-...]` line. Do not include profile files or `--debug` output without reading them first; they are redacted, but they contain paths and names. Security issues: see [SECURITY.md](../../SECURITY.md).
