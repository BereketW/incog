# Release checklist — v0.1.0

Use this for the first public beta tag. Adjust version strings when bumping.

## Pre-flight

```bash
cd /path/to/incog
rustup toolchain install stable
sudo apt install bubblewrap debhelper cargo rustc   # Debian/Ubuntu

cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --release --bins
./target/release/incog doctor
./scripts/install-release.sh PREFIX=/tmp/incog-install-test
```

Optional (host with user namespaces):

```bash
cargo test -p incog-core --test acceptance_m1_m3 -- --include-ignored --test-threads=1
# … acceptance_m4, m5, crosscutting, integrations
```

## Version alignment

Confirm these read **0.1.0**:

- `Cargo.toml` → `[workspace.package] version`
- `debian/changelog` (first entry)
- `docs/development/progress.md` (pre-release note)

## Git tag (when using git)

```bash
git init   # skip if already a repo
git add -A
git commit -m "Release v0.1.0 — public beta (milestones 1–6)"
git tag -a v0.1.0 -m "Incog 0.1.0 — bubblewrap sessions, profiles, policies"
git push origin main
git push origin v0.1.0
```

## GitHub release (optional)

```bash
gh release create v0.1.0 \
  --title "v0.1.0 — Public beta" \
  --notes-file docs/development/release-notes-0.1.0.md
```

Attach assets if you build them locally:

```bash
./scripts/build-deb.sh
# upload ../incog_0.1.0-1_amd64.deb to the release
```

## Binary install (no .deb)

```bash
./scripts/install-release.sh
# or
cargo install --path crates/incog-cli --force
cargo install --path crates/incog-sandbox --bin incog-exec --force
```

## Post-release

- [ ] Smoke test on a clean Ubuntu VM: `apt install bubblewrap`, install `.deb` or script, `incognito`, `incog-profile test`
- [ ] Update default branch CI badge in README (optional)
- [ ] File follow-ups: formal signed `.deb` repo, FR-093 plugins, clippy `-D warnings`