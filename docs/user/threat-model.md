# Threat model

Incog runs code in a sandbox on your own Linux account, so that it cannot reach your files, credentials, desktop or other processes, and so that incognito work leaves nothing behind. This page says whom it defends against. [security-model.md](./security-model.md) says what each policy enforces, what still reaches the host, what survives a session and what happens on a crash, with results you can reproduce.

## What Incog defends against

- **Untrusted code you run on purpose**: an AI coding agent, a script from the internet, a dependency's install hook, a build you have not read. In the hardened policies it cannot read your home or keys, use your desktop, agents or Docker, see your processes, or reach the kernel interfaces most escalations start from. `restricted` and `agent-strict` also confine its network.
- **Accidental mixing of identities**: the wrong git identity, token or cloud account in the wrong project. Profiles keep each identity's home, logins and tool configs apart.
- **Leftovers**: incognito sessions leave no home directory, shell history or session record behind, including when the terminal is closed or the session is killed.

## What it does not defend against

- **Kernel exploits.** Sessions share the host kernel. seccomp and Landlock remove much of the attack surface, not all of it. Use a VM for code you expect to attack the kernel.
- **Root on the host**, or anyone who already controls your user account.
- **Data the session is allowed to send.** A network allow-list limits destinations, not content.
- **Changes you carry out of the project directory.** Files written there, including git hooks and build scripts, run with your full privileges if you later run them on the host. Review them first.
- **Your terminal, clipboard, swap and disk.** Scrollback, clipboard writes, swapped-out memory and the disk blocks of deleted files are outside Incog.
- **The `private` policy as a security boundary for hostile code.** It has no seccomp filter and shares your network, localhost included. It is for keeping your own work clean.
- **`--policy standard`**, which shares your real home on purpose.

## Trust boundaries

| Trusted | Untrusted |
|---|---|
| The host kernel, `bwrap`, and the Incog binaries you installed | Everything that runs inside a session |
| The policy and profile you choose | The project directory's contents after a session has written to it |
| Your terminal emulator | Hosts reached through an allow-list |

## Assumptions

- Linux with user namespaces, Bubblewrap, and Landlock (5.13+). `agent` needs 6.7+ for TCP port rules; abstract-socket and signal scoping need 6.12+. `incog doctor` shows what your kernel enforces.
- The hardened policies fail closed: if Landlock or seccomp cannot be applied, the session does not start.

Report anything that gets past a policy privately; see [SECURITY.md](../../SECURITY.md).
