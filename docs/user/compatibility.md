# Compatibility

What Incog does for each shell and where that has been checked. "Checked" means a session was started in a pseudo-terminal and the behaviour below observed; "expected" means the code path exists but has not been run on that combination.

## Shells

| | bash | zsh | fish | dash, ksh, mksh | Nushell | other |
|---|---|---|---|---|---|---|
| Incognito: no history written | checked (`HISTFILE=/dev/null`, `HISTSIZE=0`) | checked (`SAVEHIST=0`) | checked (`fish_history=""`) | checked: dash keeps none; ksh, mksh: `HISTFILE=/dev/null` | history stays in the temporary home, deleted with it (expected) | depends on the shell |
| Profile: history kept in the profile home | checked (`.bash_history`) | checked (`.zsh_history`) | checked (`~/.local/share/fish/fish_history`) | checked: ksh, mksh `.ksh_history`; dash keeps none | `~/.config/nushell` (expected) | n/a |
| Profile rc template | `.bashrc` | `.zshrc` | `config.fish` | none (`$ENV` file below) | `config.nu`, `env.nu` | none; runs as given |
| `import-shell-config` (copy host rc) | yes | yes, incl. Oh My Zsh / Powerlevel10k | yes | no | no | no |
| Session indicator in the prompt | yes | yes | yes | checked on dash, ksh, mksh (`$ENV` → `~/.incog/prompt.sh`) | expected (`~/.incog/prompt.nu`) | `INCOG_*` variables only |
| `Ctrl+Alt+I` picker helper | yes | yes | yes | no | no | no |

`incog doctor` lists which of these shells are installed. Any other executable works with `--shell` or `incog run`; it gets the `INCOG_*` variables but no prompt badge. Nushell support has not been run yet: it was written against Nushell's documented config and prompt hooks.

## Distributions

"Checked": sessions start under `private`, `standard`, `project` and `restricted`, and `incog doctor` reports no failures (containers have no systemd user session, so `[limits]` was not checked there).

Release binaries are built on Ubuntu 22.04 (glibc 2.35, libseccomp linked statically) and need `bubblewrap` and unprivileged user namespaces.

| | Package | Checked | Notes |
|---|---|---|---|
| Ubuntu 22.04+, Debian 12+ | `.deb`, `install.sh` | Ubuntu (host), Debian 12 (container) | Ubuntu 24.04+: use the distro `bubblewrap` (AppArmor allows it) |
| Fedora, RHEL 9 clones | RPM (`scripts/build-rpm.sh`), `install.sh` | Fedora 41 (container) | |
| Arch Linux | AUR `incog-bin`, `install.sh` | Arch (container) | |

Landlock needs Linux 5.13+ (6.7+ for restricted network). `incog doctor` reports what the running kernel supports.

## Terminals

Sessions run in any terminal. `--window` opens a new window with the Incog icon in kitty, WezTerm, foot and Alacritty, and falls back to GNOME Terminal, Konsole or `x-terminal-emulator` with the terminal's own icon.

While an interactive session runs, its terminal shows it:

| | Tab title | Prompt badge | Window styling |
|---|---|---|---|
| kitty (remote control on) | yes | yes | logo watermark, coloured tab, tinted background |
| WezTerm, Ghostty, GNOME Terminal and other VTE terminals, Konsole, foot, Alacritty, xterm | yes | yes | tinted background (orange incognito, blue profile), put back when the session ends |
| Inside tmux or screen, Linux console | yes | yes | none |

The tint asks the terminal for its background first (OSC 11), followed by a request every terminal answers, so terminals that do not report their background are left unchanged and no reply reaches the shell. Checked against a simulated terminal; expected in the terminals listed, which all document OSC 11 and OSC 111. `INCOG_NO_INDICATOR=1` turns all of it off.

## Runtime requirements

| Requirement | Notes |
|---|---|
| OS | Linux (glibc); x86_64 and aarch64 release builds |
| Bubblewrap | Required, `bwrap` on `PATH` |
| User namespaces | Required for unprivileged `bwrap`; check `incog doctor` |
| `incog-exec` | Next to `incog` on `PATH`, or set `INCOG_EXEC` |

## Optional kernel features

| Feature | Used when | If missing |
|---|---|---|
| Landlock | `restricted` policy (`landlock = "required"`) | Session rejected; best-effort custom policies warn |
| Landlock network (ABI 4, Linux 6.7+) | `[network] mode = "restricted"` with `allow_tcp_ports` only | Session rejected (`allow_domains` does not need it) |
| seccomp | `restricted` (`seccomp = "required"`) | Session rejected; best-effort custom policies warn |
| systemd user session | `[limits]` processes, memory, CPU | Session rejected (`max_open_files` works without it) |

## Programs that build their own sandbox

The hardened policies (`project`, `restricted`, `agent`, `agent-strict`) block new namespaces, so programs that create their own sandbox with user namespaces must run without it, as they must inside Docker. Incog's sandbox is in place around them.

| Program | Inside a hardened policy |
|---|---|
| Chrome, Chromium, Electron apps | Start with `--no-sandbox` (checked: Chrome aborts without it, renders with it) |
| Playwright | Works as is: it launches Chromium without its sandbox by default |
| Puppeteer | `puppeteer.launch({ args: ['--no-sandbox'] })` |
| `bwrap`, Flatpak, `podman`/rootless containers, `unshare` | Not available; run them outside the session |
| Node (libuv) and other programs that try `io_uring` first | Work: libuv falls back to its thread pool when `io_uring` is refused (checked: npm install under `agent-strict`) |

## Not supported

- macOS and Windows (no Bubblewrap).
- Running `incog-exec` by hand for daily use.
- `sudo incog` (breaks `PATH` and helpers).

## Performance

Measured with `scripts/bench.sh` (release build, 13th Gen Intel(R) Core(TM) i7-13700H, 20 threads, Linux 7.0.0-43-generic, 2026-12-02). NFR-001 asks for a basic session to start within 500 ms.

| Measurement | Result |
|---|---|
| `incog run -- true`, start to exit incl. cleanup: `private` | median 73 ms, p90 86 ms |
| same, `project` | median 84 ms, p90 100 ms |
| same, `restricted` (Landlock + seccomp) | median 89 ms, p90 105 ms |
| bare `bwrap … true` for comparison | median 45 ms |
| removing a temporary home with 2000 files | median 65 ms |
| memory of one session's `incog` supervisor | about 8.5 MB RSS |
| 12 concurrent sessions | all start; each supervisor about 8.5 MB |

Shell start-up (`.zshrc`, Oh My Zsh) comes on top and is not Incog's.
