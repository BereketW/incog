# Security model

This page states exactly what an Incog session can and cannot do, so you can decide what to run in it. Every claim in the policy table is checked by [`scripts/security-audit.py`](../../scripts/security-audit.py), which you can run on your own machine (see [Check it yourself](#check-it-yourself)), and by the sandbox acceptance tests in `crates/incog-core/tests/`.

Short version: in the hardened policies (`project`, `restricted`, `agent`, `agent-strict`) code cannot read your home, your keys or tokens, talk to your desktop, agents or Docker, see or signal your processes, or reach the kernel interfaces most escalations use. It **can** change the project directory you started it in, and what it writes there is the main way anything gets back to your host. Incog is a strong boundary for a single Linux user; it is not a VM, and it shares the host kernel.

## 1. What is isolated

Each session runs in a Bubblewrap sandbox with its own user, mount, PID and IPC namespaces. On top of that:

| Layer | What it does | Policies |
|---|---|---|
| Mount namespace | The session sees only what the policy mounts. Your home is replaced by a temporary home (or a profile home). System directories are read-only. `/tmp`, `/dev/shm` and `/dev` are private to the session. | all |
| Environment | The host environment is cleared. Tokens (`*_TOKEN`, `AWS_*`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, ...), desktop handles (`DISPLAY`, `WAYLAND_DISPLAY`, `DBUS_SESSION_BUS_ADDRESS`) and agent sockets (`SSH_AUTH_SOCK`) do not pass in. | all |
| PID namespace | Host processes are invisible and cannot be signalled or traced. | all |
| Socket scoping | Host abstract unix sockets (X11's `@/tmp/.X11-unix/X0`, for one) and signals to processes outside the session are blocked with Landlock scoping. Needs Linux 6.12+; `incog doctor` reports it as `host_socket_isolation`. | all |
| No new privileges | setuid binaries (`sudo`, `su`) cannot raise privileges. | all |
| Terminal guard | The session cannot push keystrokes into your terminal (`TIOCSTI`, `TIOCLINUX` blocked). | all |
| Landlock (filesystem) | A second, kernel-enforced allow-list of paths, applied inside the sandbox. Fails closed. | `project`, `restricted`, `agent`, `agent-strict` |
| seccomp | Blocks mounting, new namespaces (`unshare`, `setns`, `clone` with namespace flags, `clone3`), `ptrace`, `bpf`, `perf_event_open`, `userfaultfd`, `io_uring`, kernel keyrings, module loading and `kexec`. Fails closed. | `project`, `restricted`, `agent`, `agent-strict` |
| Network | Off, limited to TCP ports, or limited to named hosts through a filtering proxy. See the table below. | per policy |

### What each policy enforces

Results of `scripts/security-audit.py` on Linux 7.0 (Ubuntu), run under a real GNOME desktop with the D-Bus, Wayland, X11, Docker, ssh-agent and gpg-agent sockets present and fake secrets planted in the environment. "blocked" means the session tried and failed.

| Check | `private` | `project` | `restricted` | `agent` | `agent-strict` |
|---|---|---|---|---|---|
| Host home, SSH and GPG keys, shell history, cloud and registry tokens, Claude/Codex logins, browser profiles | blocked | blocked | blocked | blocked | blocked |
| Writes reaching host `/tmp`, `/dev/shm`, home, `/usr` | blocked | blocked | blocked | blocked | blocked |
| D-Bus, Wayland, X11 (file and abstract), Docker, Podman, ssh-agent, gpg-agent, Secret Service, systemd, audio sockets | blocked | blocked | blocked | blocked | blocked |
| Secrets and desktop handles in the environment | blocked | blocked | blocked | blocked | blocked |
| See or signal host processes; `/dev/kmsg`, `/proc/kcore`, hardware device nodes | blocked | blocked | blocked | blocked | blocked |
| `sudo`, keystroke injection into your terminal, raw sockets | blocked | blocked | blocked | blocked | blocked |
| New namespaces, `mount`, `bpf`, `io_uring`, kernel keyrings | **open** | blocked | blocked | blocked | blocked |
| DNS, outgoing TCP 443 to any host | open | open | blocked | open | only listed hosts, via proxy |
| Outgoing TCP to other ports (e.g. 8443) | open | open | blocked | blocked | blocked |
| UDP | open | open | blocked | **open** | blocked |
| Services on your machine's localhost | **open** | **open** | blocked | blocked except ports 22/80/443 | blocked |
| Project directory | writable | writable | writable | writable | writable |

What the policies are for:

- **`private`** (the default for bare `incog`): a clean, throwaway home for your own work. It hides your files, secrets and desktop, but has no seccomp filter and shares your network. **Not for untrusted code.**
- **`project`**: only system files and the project. Hardened. Network as on the host, including localhost.
- **`restricted`**: like `project`, with no network at all. The choice for code you do not trust and that needs no network.
- **`agent`**: like `project`, outgoing TCP only to ports 22, 80 and 443 (Linux 6.7+). Ports only: any host, and UDP and DNS are not filtered.
- **`agent-strict`**: like `project`, and the only way out is Incog's proxy to the hosts Claude Code, Codex, GitHub and the main package registries need. No DNS, no UDP, no direct TCP. The choice for AI agents.
- **`standard`**: your real home. No isolation of your files; not covered here.

## 2. What can still reach the host

These are the paths out that remain by design. Know them before you run untrusted code.

1. **The project directory.** It is mounted writable, and it is the main channel back to your host. Code in the session can edit files you or your tools later run *outside* Incog: `.git/hooks/*`, `.git/config` (`core.hooksPath`, `core.fsmonitor`, aliases), `.husky/`, `package.json` scripts, `Makefile`, `.envrc`, `.vscode/tasks.json`, CI files. Before running anything from the project on the host after an untrusted session, review the changes, including inside `.git/`: `git status --ignored`, `git diff`, `ls .git/hooks`, `git config --local --list`. Use a disposable clone (`--project DIR`) when you can.
2. **Allowed network destinations.** An allow-list limits *where* traffic goes, not *what* it carries. With `agent-strict`, a session can push to any GitHub repository its credentials allow, and publish to npm or PyPI if it has a token. Shared front ends (CDNs) can also carry traffic to other sites behind an allowed name ("domain fronting"). Give agents narrowly scoped tokens.
3. **localhost under `private` and `project`.** They share your network namespace, so a session can connect to dev servers, databases, Ollama, Jupyter, a browser's remote-debugging port, and anything else listening on 127.0.0.1 or ::1. Under `agent`, only local ports 22, 80 and 443. `restricted` and `agent-strict` have their own loopback, with nothing of yours on it.
4. **DNS and UDP under `agent`.** Landlock filters TCP only, so data can leave through DNS queries or UDP. Use `agent-strict` if that matters.
5. **Forwarded agents, when you enable them.** A profile with `--ssh-agent` lets the session *use* your SSH keys (log in, sign) while it runs, without being able to copy them. `--gpg-agent` forwards GnuPG's restricted socket: the session can sign but not export keys. Off by default, and never under `restricted`.
6. **Your terminal.** The session writes to your real terminal. It cannot inject keystrokes, but it can send escape sequences: set the title, write to the clipboard where your terminal allows OSC 52, or trigger bugs in the terminal emulator. Use a terminal that asks before clipboard writes.
7. **Profile homes.** A profile's home persists by design: a session can leave files there that the next session in that profile reads (an rc file, a tool config). Keep untrusted work out of profiles you rely on, or use incognito sessions.
8. **The kernel.** Every session shares the host kernel. seccomp and Landlock shrink what it exposes, but a kernel bug can still break out. For hostile code where that matters, use a VM.
9. **Resources.** Without `[limits]`, a session can use as much CPU, memory and disk as your user can. Set limits in the policy for code that might misbehave.

## 3. What survives after exit

| Data | Incognito session | Profile session |
|---|---|---|
| Home directory, shell history, tool logins and caches | Deleted when the session ends, and the deletion is verified | Kept in the profile |
| Session record (`incog sessions`) | None: removed with the home | Kept: type, policy, times, name, working directory. Never commands, output or environment |
| Changes in the project directory | **Kept** (it is your directory) | **Kept** |
| Files in the session's `/tmp` and `/dev/shm` | Gone (private tmpfs) | Gone (private tmpfs) |
| Terminal scrollback, clipboard | Up to your terminal | Up to your terminal |
| Swap, filesystem journal, SSD blocks of deleted files | Outside Incog's control | — |

The temporary home is created under `$TMPDIR`, or `/tmp` if that is unset. Deleting it removes the files but does not overwrite the disk blocks. If `/tmp` is on disk rather than a RAM-backed tmpfs, use full-disk encryption, or point `TMPDIR` at a tmpfs, so that what an incognito session wrote does not linger on the drive.

## 4. What happens when a session crashes

| How the session ends | Sandbox processes | Temporary home and record |
|---|---|---|
| The shell or command exits | End with it | Deleted at once |
| Ctrl+C on `incog run -- cmd` | The command gets the signal and ends | Deleted at once |
| The terminal window is closed (`SIGHUP`) | Asked to stop, killed after 3 seconds | Deleted at once |
| `kill`, logout, shutdown (`SIGTERM`) | Asked to stop, killed after 3 seconds | Deleted at once |
| `incog close`, `--max-age`, `--idle-timeout` | Stopped | Deleted at once |
| Incog itself killed with `kill -9` or crashes | Killed with it (`--die-with-parent`) | Left on disk until the next `incog`, `incog run`, `incog sessions`, `incog close`, `incog recover` or `incog doctor`, which deletes it |
| Power loss or kernel panic | Gone | Same as above; and if `/tmp` is a tmpfs, gone at boot |

No crash leaves sandbox processes running. `incog recover` cleans up on demand and prints what it removed.

## 5. Choosing a policy for untrusted code

- **AI coding agents** (Claude Code, Codex): `agent-strict`. Start in a clone of the project, give the agent scoped tokens through a profile, and review the diff (including `.git/`) before running the project's scripts on your host.
- **A downloaded script, a dependency you are evaluating, a build you do not trust**: `restricted` if it needs no network; `agent-strict` with a custom `allow_domains` list if it does.
- **Your own work, kept separate from your main identity**: `private`, or a profile.
- **Malware analysis, or code you expect to attack the kernel**: a VM. Incog is not built for that.

## Check it yourself

```bash
scripts/security-audit.py                    # private, project, restricted, agent, agent-strict
scripts/security-audit.py restricted         # one policy
INCOG=target/debug/incog scripts/security-audit.py
```

The audit starts one incognito session per policy with your real environment, plus fake secrets added to it, and runs [`security-probe.py`](../../scripts/security-probe.py) inside. That probe tries to read your keys and tokens, connect to your desktop and agent sockets, see your processes, use the kernel interfaces listed above, and reach the network and your localhost. It reports only whether each attempt worked, never file contents. It exits with status 1 if anything that must be blocked was reachable, and lists what is open by design.

`incog doctor` shows which kernel features are active on your machine. On kernels older than 6.12, socket scoping is unavailable; on kernels older than 6.7, `agent` will not start.

Found a way past any of this? Please report it privately: see [SECURITY.md](../../SECURITY.md).
