# Security policy

Incog is a sandboxing tool, so isolation bugs matter. Thank you for reporting them privately.

## Reporting a vulnerability

Use **[GitHub private vulnerability reporting](https://github.com/BereketW/incog/security/advisories/new)**. Please do not open a public issue for security problems.

Include, if you can:

- Incog version (`incog version`), distro, kernel (`uname -r`), and `incog doctor` output
- The policy and command used, and what the sandbox could reach that it should not
- A minimal reproduction

You should get a first response within 7 days. Fixes ship as a new release with a note in the release notes; reporters are credited unless they prefer not to be.

## Supported versions

Only the latest release receives security fixes. Upgrade with:

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

## Scope

In scope: anything that lets code inside an Incog session read, write or control what the active policy should deny. For example, host files outside its mounts, host credentials, host processes, host terminals, or other sessions.

What each policy is meant to enforce is in the [security model](docs/user/security-model.md); `scripts/security-audit.py` checks it on your machine and is a good starting point for a report.

Out of scope (see the [threat model](docs/user/threat-model.md)): kernel exploits, attacks needing root on the host, terminal scrollback and swap, and code you run with `--policy standard` (which deliberately shares your home).

Some protections depend on the kernel; `incog doctor` shows which are active (for example `host_socket_isolation` needs Linux 6.12+).
