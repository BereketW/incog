# Install Incog

## System packages

| Platform | Bubblewrap |
|----------|------------|
| Debian / Ubuntu | `sudo apt install bubblewrap` |
| Fedora | `sudo dnf install bubblewrap` |
| Arch | `sudo pacman -S bubblewrap` |

Unprivileged user namespaces must be enabled (default on most desktop distros). Run `incog doctor` to verify.

## Build from source (recommended for development)

```bash
cd incog
cargo build --release --bins
install -m755 target/release/incog target/release/incog-exec ~/.local/bin/
export INCOG_EXEC="$HOME/.local/bin/incog-exec"
```

Add to `~/.zshrc` or `~/.bashrc`:

```bash
export PATH="$HOME/.local/bin:$PATH"
export INCOG_EXEC="$HOME/.local/bin/incog-exec"
source /path/to/incog/integrations/zsh/incog.zsh   # or bash/fish
```

## `cargo install`

Both binaries must be on `PATH`:

```bash
cargo install --path crates/incog-cli --force
cargo install --path crates/incog-sandbox --bin incog-exec --force
export INCOG_EXEC="$HOME/.cargo/bin/incog-exec"
```

## Configuration layout

| Path | Purpose |
|------|---------|
| `~/.config/incog/profiles/*.toml` | Profile definitions |
| `~/.local/share/incog/profiles/<name>/` | Profile homes |
| `~/.local/share/incog/incog.db` | Session metadata |
| `~/.config/incog/policies/` | Custom policies (optional) |

Copy `config.toml.example` to `~/.config/incog/config.toml` when you add global defaults.

## Debian package (from source tree)

```bash
./scripts/build-deb.sh
sudo apt install ../incog_0.1.0-1_$(dpkg --print-architecture).deb
```

Requires `bubblewrap` (pulled in as a dependency).

## Verify

```bash
incog doctor          # exit 3 if critical checks fail
incog version
incog integrations list
```