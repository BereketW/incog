# Compatibility matrix

Last reviewed: December 2026 · Incog 0.1.0

## Runtime requirements

| Requirement | Notes |
|-------------|--------|
| OS | Linux (glibc); x86_64 tested |
| Bubblewrap | **Required** — `bwrap` on `PATH` |
| User namespaces | Required for unprivileged `bwrap`; check `incog doctor` |
| `incog-exec` | Sibling of `incog` on `PATH` or `INCOG_EXEC` |

## Distributions (expected)

| Distro | Bwrap | User NS | Notes |
|--------|-------|---------|--------|
| Ubuntu 22.04+ | apt `bubblewrap` | usually yes | systemd-resolved: DNS bind under `/run/systemd/resolve` |
| Debian 12+ | apt | usually yes | Same DNS note |
| Fedora 39+ | dnf | yes | |
| Arch | pacman | yes | |

CI runs on **ubuntu-latest** with `apt install bubblewrap`.

## Optional kernel features

| Feature | Used when | If missing |
|---------|-----------|------------|
| Landlock | `restricted` policy (`landlock = "required"`) | Session rejected; best-effort custom policies warn |
| seccomp | `restricted` (`seccomp = "required"`) | Session rejected; best-effort custom policies warn |
| Network namespace | `network.mode = disabled` | Enforced via `bwrap --unshare-net` |

Run `incog doctor` for Landlock ABI and seccomp probes.

## Sandboxed acceptance tests

Integration tests in `crates/incog-core/tests/acceptance_*.rs` are `#[ignore]` by default. On CI and capable hosts:

```bash
cargo test -p incog-core --test acceptance_m1_m3 -- --include-ignored --test-threads=1
```

Hosts without user namespaces: unit tests pass; acceptance tests skip or fail smoke.

## Not supported

- macOS / Windows (no Bubblewrap)
- Running only `incog-exec` by hand for daily use
- `sudo incog` (breaks PATH and helpers)