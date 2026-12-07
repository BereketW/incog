<p align="center"><img src="assets/incog-128.png" width="96" alt="Incog"></p>

# Incog

**Incognito mode for your terminal, and a sandbox for AI coding agents. Linux, no root, in the terminal you already use.**

<p align="center"><img src="assets/demo.svg" width="860" alt="An incognito shell cannot see ~/.ssh or GITHUB_TOKEN and its home is removed on exit; under the agent-strict policy the SSH key is missing, example.com is refused and api.github.com works."></p>

- `incognito`: a shell with a throwaway home. History, caches, logins and tool state disappear when you exit.
- `incog-profile work`: a shell with the *work* identity: its own git name and email, Claude Code and Codex logins, SSH agent choice and shell setup, kept apart from *personal*.
- `incog --policy agent-strict`: run Claude Code, Codex or another agent where it cannot read your SSH keys or tokens and can reach only the hosts it needs.
- `incog --policy restricted run -- ./script.sh`: run code you don't trust with no network, Landlock and seccomp.

Sessions are [Bubblewrap](https://github.com/containers/bubblewrap) sandboxes, hardened with Landlock and seccomp. No root, no daemon, no containers to build.

**Website:** https://incog.bereketw.me · **Status:** public beta. See the [changelog](CHANGELOG.md) and [security policy](SECURITY.md).

## Why Incog?

Linux already has ways to separate things. Incog is for the gap between them: *quick, per-identity shells for everyday development*.

| You want | Separate Linux user | Firejail | Distrobox / toolbox | Env vars / direnv | **Incog** |
|---|---|---|---|---|---|
| Throwaway shell, gone on exit | manual | partly | no | no | **yes, one command** |
| Separate git / Claude / Codex / SSH identities | yes | manual profiles | per container | fragile | **built in** |
| Your files and project dir available | awkward | yes | yes | yes | **yes** |
| Stays in your terminal, your theme and keys | new login | yes | yes | yes | **yes, with a badge** |
| Untrusted code without network | no | yes | no | no | **`restricted` policy** |
| Root or setuid needed | to create | setuid binary | no | no | **no** |

Where the others are stronger, use them: a **separate user or VM** isolates more completely (Incog shares your kernel and, outside `restricted`, your network). **Firejail** has hundreds of ready-made profiles for desktop apps; Incog is for terminals. **Distrobox** gives you another distro's userland.

What each policy enforces, what can still reach your host, what survives a session and what happens on a crash: [security model](docs/user/security-model.md), with an audit you can run yourself (`scripts/security-audit.py`). What Incog does not protect against: [threat model](docs/user/threat-model.md).

## Quick start

**Requirements:** Linux (x86_64 or aarch64, glibc 2.35+) and [Bubblewrap](https://github.com/containers/bubblewrap) (`sudo apt install bubblewrap`).

Debian and Ubuntu, from the signed APT repository (`apt upgrade` keeps it current):

```bash
curl -fsSL https://incog.bereketw.me/apt/incog-archive-keyring.gpg | sudo tee /usr/share/keyrings/incog-archive-keyring.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/incog-archive-keyring.gpg] https://incog.bereketw.me/apt stable main" | sudo tee /etc/apt/sources.list.d/incog.list
sudo apt update && sudo apt install incog
```

Arch: `yay -S incog-bin`. Any other distribution:

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

The script installs `incog` and `incog-exec` to `~/.local/bin` after verifying the release checksum. It does not edit your shell rc. Optionally add the shell helpers (`incognito`, `incog-profile`):

```bash
source ~/.local/share/incog/integrations/zsh/incog.zsh   # or bash/incog.bash, fish/incog.fish

incog doctor
incog desktop install        # optional: "Incog" in your app launcher, one entry per profile
incognito                    # ephemeral session at current directory
# Ctrl+Alt+I                 # menu: incognito, profiles, restricted, new profile
incog profile create work
incog-profile work
```

Prefer to read the installer first, or build from source? See [docs/user/install.md](docs/user/install.md) and [docs/user/guide.md](docs/user/guide.md). Release: [docs/development/release-0.1.0.md](docs/development/release-0.1.0.md).

## Documentation

| Doc | Purpose |
|-----|---------|
| [User guide](docs/user/guide.md) | Day-to-day usage |
| [CLI reference](docs/user/cli.md) | Every command and flag |
| [Troubleshooting](docs/user/troubleshooting.md) | Errors and fixes |
| [Compatibility](docs/user/compatibility.md) | Shells, distributions, terminals |
| [Contributing](CONTRIBUTING.md) | Build, test, rules for changes |
| [Install](docs/user/install.md) | `cargo install`, PATH, shell setup |
| [Compatibility](docs/user/compatibility.md) | Distros, kernel, namespaces |
| [Security model](docs/user/security-model.md) | What each policy enforces, what reaches the host, what survives, crashes |
| [Threat model](docs/user/threat-model.md) | What Incog does and does not protect |
| [Progress](docs/development/progress.md) | Milestones and tests |
| [SRS](srs.md) / [SAD](sad.md) | Requirements and architecture |

## Policies

Bundled presets in `policies/`: `private` (default), `standard`, `restricted`, `ephemeral`. Override in `~/.config/incog/policies/`.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution you submit for inclusion in Incog shall be dual licensed as above, without any additional terms or conditions.