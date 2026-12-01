# Incog

Linux CLI for **Bubblewrap**-backed shell and command isolation: ephemeral **incognito** sessions, named **profiles**, and TOML **policies**.

**Status:** 0.1.0 pre-release (Milestones 1–6 MVP complete).

Bare `incog` uses a temporary home. `--policy standard` explicitly opts into your real home; `restricted` requires working Landlock and seccomp.

## Quick start

**Requirements:** Linux, [Bubblewrap](https://github.com/containers/bubblewrap) (`bwrap`), Rust 1.75+ (to build).

```bash
git clone https://github.com/BereketW/incog && cd incog
cargo build --release --bins
export PATH="$PWD/target/release:$PATH"
export INCOG_EXEC="$PWD/target/release/incog-exec"

# Shell helpers (zsh example)
source integrations/zsh/incog.zsh

incog doctor
incognito                    # ephemeral session at current directory
incog profile create work
incog-profile work
```

See [docs/user/install.md](docs/user/install.md) and [docs/user/guide.md](docs/user/guide.md). Release: [docs/development/release-0.1.0.md](docs/development/release-0.1.0.md).

## Documentation

| Doc | Purpose |
|-----|---------|
| [User guide](docs/user/guide.md) | Day-to-day usage |
| [Install](docs/user/install.md) | `cargo install`, PATH, shell setup |
| [Compatibility](docs/user/compatibility.md) | Distros, kernel, namespaces |
| [Threat model](docs/user/threat-model.md) | What Incog does and does not protect |
| [Progress](docs/development/progress.md) | Milestones and tests |
| [SRS](srs.md) / [SAD](sad.md) | Requirements and architecture |

## Policies

Bundled presets in `policies/`: `private` (default), `standard`, `restricted`, `ephemeral`. Override in `~/.config/incog/policies/`.

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution you submit for inclusion in Incog shall be dual licensed as above, without any additional terms or conditions.