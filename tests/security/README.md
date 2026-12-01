# Security regression tests

Sandbox acceptance tests live next to other integration tests:

```bash
cargo build --bins
cargo test -p incog-core --test acceptance_m1_m3 -- --include-ignored --test-threads=1
cargo test -p incog-core --test acceptance_m5 -- --include-ignored --test-threads=1
```

Unit tests for environment filtering: `cargo test -p incog-sandbox env_filter`.