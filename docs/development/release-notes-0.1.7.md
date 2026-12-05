# Incog v0.1.7 — host allow-lists, OpenPGP signing, ssh fix

## Install / upgrade

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Also as a `.deb` (below), on the AUR (`incog-bin`), and as an RPM via `scripts/build-rpm.sh 0.1.7`.

## Fixed

- **ssh in sessions:** on Ubuntu (and anywhere `/etc/ssh/ssh_config.d` holds root-owned files), `ssh` and git over SSH failed in every session with "Bad owner or permissions". Sessions now see user-owned copies of those files.

## New

- **Host allow-lists:** let a session reach only the hosts you list.

  ```toml
  [network]
  mode = "restricted"
  allow_domains = ["api.anthropic.com", "github.com", "*.github.com", "*.githubusercontent.com", "registry.npmjs.org"]
  allow_tcp_ports = [443, 22]
  ```

  The session gets its own network namespace; its only way out is a filtering proxy Incog runs outside the sandbox. No direct TCP, no UDP, no DNS, and it works on any kernel. curl, git, npm, pip, cargo, Go, Claude Code and Codex find the proxy through `HTTPS_PROXY`; git and `ssh` use it on port 22. Names that resolve to this machine or to cloud metadata addresses are refused. When the session ends, Incog lists what it blocked.
- **OpenPGP commit signing in profiles:** `incog profile update work --gpg-agent --git-signing-key KEYID --sign-commits`. Uses the host gpg-agent's restricted socket: the session can sign, but cannot export or delete keys.
- **More shells:** dash (`/bin/sh` on Debian and Ubuntu), ksh and mksh now show the session badge and tab title; Nushell gets a `config.nu` that does the same (not yet run on Nushell itself).
- **Session colour in more terminals:** WezTerm, Ghostty, GNOME Terminal, Konsole, foot and Alacritty get the background tinted orange (incognito) or blue (profile) while a session runs, put back exactly when it ends.

Full list: [CHANGELOG.md](https://github.com/BereketW/incog/blob/main/CHANGELOG.md).
