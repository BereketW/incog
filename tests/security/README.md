# Security regression tests

Sandbox acceptance tests live next to other integration tests:

```bash
cargo build --bins
cargo test -p incog-core --test acceptance_m1_m3 -- --include-ignored --test-threads=1
cargo test -p incog-core --test acceptance_m5 -- --include-ignored --test-threads=1
cargo test -p incog-core --test acceptance_regressions -- --include-ignored --test-threads=1
```

Unit tests for environment filtering: `cargo test -p incog-sandbox env_filter`.
Hardening subprocess tests: `cargo test -p incog-sandbox harden::tests`. These test actual syscall denial and required versus best-effort Landlock behavior without restricting the parent test process.
