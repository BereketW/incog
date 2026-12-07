# Install Incog

## System packages

| Platform | Bubblewrap |
|----------|------------|
| Debian / Ubuntu | `sudo apt install bubblewrap` |
| Fedora | `sudo dnf install bubblewrap` |
| Arch | `sudo pacman -S bubblewrap` |

Unprivileged user namespaces must be enabled (default on most desktop distros). Run `incog doctor` to verify.

## Debian and Ubuntu: APT repository (recommended)

Signed packages for Debian 12+, Ubuntu 22.04+ and derivatives, amd64 and arm64. `apt upgrade` installs new releases.

```bash
curl -fsSL https://incog-cli.vercel.app/apt/incog-archive-keyring.gpg | sudo tee /usr/share/keyrings/incog-archive-keyring.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/incog-archive-keyring.gpg] https://incog-cli.vercel.app/apt stable main" | sudo tee /etc/apt/sources.list.d/incog.list
sudo apt update && sudo apt install incog
```

This also installs Bubblewrap, shell completions and man pages. The signing key is `Incog packages`, fingerprint `4C68 1CCD CD9C F470 E11A  5109 70CB 7EAF D052 028A`. The `incog` package keeps that key file up to date (a new expiry date or a new key arrive with `apt upgrade`). To remove the repository: `sudo rm /etc/apt/sources.list.d/incog.list`.

## Arch Linux

`incog-bin` on the AUR, e.g. `yay -S incog-bin`.

## Any distribution: prebuilt release

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

Or download and read it first:

```bash
curl -fsSLO https://raw.githubusercontent.com/BereketW/incog/main/install.sh
less install.sh
sh install.sh
```

The installer downloads `incog-<arch>-unknown-linux-gnu.tar.gz` from the latest GitHub release, checks its SHA-256, and installs into `~/.local`:

| Path | Contents |
|------|----------|
| `~/.local/bin/incog`, `incog-exec` | Binaries (libseccomp linked in; only glibc + `bwrap` needed) |
| `~/.local/share/incog/policies/` | Bundled policies |
| `~/.local/share/incog/integrations/` | Shell helpers |

Options: `INCOG_PREFIX=/opt/incog` (install elsewhere), `INCOG_VERSION=v0.1.12` (pin a version). `INCOG_EXEC` is not needed: `incog` finds `incog-exec` next to itself.

A `.deb` is attached to each release as well: `sudo apt install ./incog_0.1.12-1_amd64.deb`.

To uninstall (keeps your profiles and session database in `~/.local/share/incog`):

```bash
rm ~/.local/bin/incog ~/.local/bin/incog-exec
rm -r ~/.local/share/incog/policies ~/.local/share/incog/integrations ~/.local/share/doc/incog
```

## Build from source

```bash
git clone https://github.com/BereketW/incog && cd incog
sudo apt install libseccomp-dev   # build dependency
cargo build --release --bins
install -m755 target/release/incog target/release/incog-exec ~/.local/bin/
```

Add to `~/.zshrc` or `~/.bashrc`:

```bash
export PATH="$HOME/.local/bin:$PATH"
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
sudo apt install ../incog_0.1.12-1_$(dpkg --print-architecture).deb
```

Requires `bubblewrap` (pulled in as a dependency).

## Verify

```bash
incog doctor          # exit 3 if critical checks fail
incog version
incog integrations list
```