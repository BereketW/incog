# Contributing

Thanks for helping. Incog is a security tool, so changes are judged first on whether they keep sessions isolated.

## Build and test

Linux only. You need Rust (see `rust-toolchain.toml`), `bubblewrap` and libseccomp: `libseccomp-dev` (`libseccomp-devel` on Fedora), or just the runtime library `libseccomp2`, which the build links against directly.

```bash
cargo build --bins
cargo test --workspace                                   # unit tests
cargo test --workspace -- --include-ignored --test-threads=1   # + sandbox acceptance tests (needs bwrap)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
./scripts/gen-cli-docs.sh                                # if you changed CLI flags or help text
cargo build --release && ./scripts/bench.sh               # start-up, cleanup, memory (SRS 16.5)
```

The acceptance tests start real sandboxes with fake homes under a temporary directory; they never touch your own profiles.

## Layout

The crates follow `sad.md`: `incog-cli` → `incog-core` (application services) → `incog-domain` (types, no I/O). Infrastructure crates (`incog-sandbox`, `incog-storage`, `incog-policy`, `incog-profile`, `incog-adapters`, ...) are used only by `incog-core`; the CLI reaches them through core's re-exports. The sandbox backend never writes to the session database; it reports through hooks.

## Rules for changes

- **Fail closed.** If a requested restriction cannot be enforced (Landlock, seccomp, restricted network, limits), the session must not start. Best-effort is opt-in per policy.
- **Never widen by default.** New features that expose host resources (sockets, agents, paths) are off by default and never override a default-deny policy.
- **Add a regression test** for every security fix, and check it can fail (run it against the old behaviour or a looser policy).
- **No secrets in output.** Errors and logs go through the redaction helpers.
- **Config is versioned.** Adding keys is fine; changing the meaning of an existing key needs a new format `version`.
- Keep commits focused, with a message that explains why.

## Reporting security issues

Privately, as described in [SECURITY.md](./SECURITY.md); not in public issues.
