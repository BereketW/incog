# Incog v0.1.6 — agent policy, per-profile npm and Docker logins, concurrent-start fix

## Install / upgrade

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Also as a `.deb` (below), on the AUR (`incog-bin`), and as an RPM via `scripts/build-rpm.sh 0.1.6`.

## Fixed

- **Sessions started at the same moment** could delete each other's temporary home (`bwrap: Can't find source path /tmp/incog-...`). Sessions are now recorded before their home exists, and the start-up recovery sweep leaves homes younger than two minutes alone.

## New

- **`agent` policy** for AI coding agents: like `project`, but outgoing TCP only to ports 22, 80 and 443, so an agent can push to git and reach the internet but not the databases, dev servers or Docker API on your machine. Linux 6.7+. `incog --profile work --policy agent`.
- **npm/pnpm and Docker logins per profile:** sessions use the profile's own `~/.npmrc` and `~/.docker`; your host ones stay out. `incog integrations inspect TOOL` shows what each adapter changes, where it keeps state and its limits.
- The session banner shows network and storage next to the policy (`policy agent · network: TCP 22, 80, 443 only · temporary home`).
- `incog sessions` shows `terminating` and `cleaning` while a session ends; `incog inspect` shows the start time, the cleanup result and the policy the session ran with.
- **Cleanup is verified:** a temporary home that is still there after removal is reported and left for `incog recover`.
- `incog policy validate` with no name checks every policy; `incog policy inspect` with no name shows the default.
- `scripts/bench.sh` measures start-up, cleanup, memory and concurrent sessions.

## Upgrade notes

- The session database moves to schema version 2 on first use. This is automatic; there is nothing to do.

Full list: [CHANGELOG.md](https://github.com/BereketW/incog/blob/main/CHANGELOG.md).
