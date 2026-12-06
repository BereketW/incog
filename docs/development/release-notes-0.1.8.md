# Incog v0.1.8: security release

This release closes the gaps found in a full security audit of every policy, and documents exactly what Incog enforces. Upgrading is recommended for everyone who runs untrusted code or AI agents in Incog.

## Install / upgrade

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Also as a `.deb` (below), on the AUR (`incog-bin`), and as an RPM via `scripts/build-rpm.sh 0.1.8`.

## Security fixes

- **Nested namespaces blocked in the hardened policies** (`project`, `restricted`, `agent`, `agent-strict`). `unshare` was blocked, but `clone` with namespace flags and `clone3` still created nested user namespaces, which give access to kernel interfaces such as nftables behind many privilege escalations. Both are refused now; `clone3` fails with `ENOSYS` so C libraries fall back to `clone`, as under Docker. `io_uring` and the newer mount system calls are blocked as well.
- **Incognito sessions are cleaned up when the terminal closes.** Closing the window (`SIGHUP`), `kill` or logout (`SIGTERM`) used to kill Incog itself, so the session's temporary home and record stayed on disk until the next `incog` command. Now the sandbox is stopped (killed after 3 seconds) and everything is deleted at once. Ctrl+C on `incog run -- cmd` behaves the same.
- **Allow-list proxy hardening.** A name matched only by a wildcard (`*.example.com`) can no longer resolve to a private network (`10/8`, `172.16/12`, `192.168/16`, `100.64/10`, `fc00::/7`), so nobody who controls a name under the wildcard can point it at your LAN; list an internal host's exact name or IP to reach it. `0.0.0.0/8` and NAT64 loopback are refused for every name. A session can hold at most 256 proxy connections at once. The request parser is fuzz-tested.

## New

- **Security model:** [docs/user/security-model.md](../user/security-model.md) states what each policy isolates, what can still reach your host, what survives a session and what happens on a crash, with measured results. The threat model is rewritten.
- **`scripts/security-audit.py`:** runs a probe in one session per policy, with your real desktop environment and fake secrets planted in it, and reports what was reachable. It exits with status 1 if a boundary failed. On the release machine all 75 checks held in all five policies.
- **`agent-strict` policy:** like `agent`, but the session can reach only the hosts Claude Code, Codex, GitHub and the npm, Yarn, PyPI and crates.io registries need, through the allow-list proxy. No DNS, no UDP, any kernel.

  ```bash
  incog --policy agent-strict
  ```

## Compatibility note

Programs that build their own sandbox from user namespaces must run without it in the hardened policies, as in Docker: start Chrome, Chromium and Electron apps with `--no-sandbox`, and pass `args: ['--no-sandbox']` to Puppeteer. Playwright works unchanged.

Full list: [CHANGELOG.md](../../CHANGELOG.md).
