# Incog v0.1.5 — Debian 12 fix, deny rules, secrets from password managers

## Install / upgrade

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Also as a `.deb` (below), on the AUR (`incog-bin`), and as an RPM via `scripts/build-rpm.sh 0.1.5`.

## Fixed

- **Debian 12:** sessions failed to start (`bwrap: Can't create file at /lib64/ld-linux-x86-64.so.2`). Now checked on Debian 12, Fedora 41 and Arch.
- **zsh profiles** kept no shell history. They now keep it in the profile's `.zsh_history`.

## Security

- `deny` rules now hide paths under the default `private` policy and other allow-by-default policies; before, they were ignored there.
- Incog's data dir, profile homes and runtime files are owner-only; existing installs are tightened on the next run.
- Incognito sessions leave no entry in `incog sessions --all` once they end.

## New

- **Secrets from your password manager:** `incog profile credential add work github --env GH_TOKEN -- pass show work/github`. The command runs when the session starts; the secret lives only in that session's environment.
- **`project` policy:** system files read-only, your project writable, network on, nothing else.
- **Restricted network:** allow only some TCP ports (`allow_tcp_ports`, Linux 6.7+).
- **Limits:** cap processes, memory, CPU and open files per policy.
- **Session expiry:** `--max-age 2h`, `--idle-timeout 30m`.
- `--name`, `--project DIR`, `--preview`, `incog inspect`, `incog close --all` (asks first).
- Git commit signing per profile, tool config per profile (`incog profile tool`), `incog profile env`.
- Shell completions for bash, zsh and fish (`incog completion`), included in the packages.
- Errors name a diagnostic id and suggest a fix; `--debug` shows what Incog decided.
- Docs: [CLI reference](https://github.com/BereketW/incog/blob/main/docs/user/cli.md), [troubleshooting](https://github.com/BereketW/incog/blob/main/docs/user/troubleshooting.md), [compatibility](https://github.com/BereketW/incog/blob/main/docs/user/compatibility.md).

## Upgrade notes

- A profile whose `environment` sets an Incog-managed name (`HOME`, `INCOG_*`, `SSH_AUTH_SOCK`, `GIT_CONFIG_GLOBAL`, `HISTFILE`) no longer loads; remove that entry with `incog profile edit NAME`.

Full list: [CHANGELOG.md](https://github.com/BereketW/incog/blob/main/CHANGELOG.md).
