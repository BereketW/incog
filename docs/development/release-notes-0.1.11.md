# Incog v0.1.11: install and update with apt

Incog has a signed APT repository. On Debian and Ubuntu, install it once and `apt upgrade` keeps it current.

## Install / upgrade

Debian 12+, Ubuntu 22.04+ and derivatives (amd64, arm64):

```bash
curl -fsSL https://incog-cli.vercel.app/apt/incog-archive-keyring.gpg | sudo tee /usr/share/keyrings/incog-archive-keyring.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/incog-archive-keyring.gpg] https://incog-cli.vercel.app/apt stable main" | sudo tee /etc/apt/sources.list.d/incog.list
sudo apt update && sudo apt install incog
```

Arch: `yay -S incog-bin`. Any distribution:

```bash
curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
```

## New

- **APT repository**, signed with the `Incog packages` key (fingerprint `4C68 1CCD CD9C F470 E11A 5109 70CB 7EAF D052 028A`). Every release is added automatically.
- **The package keeps the repository key current.** It installs the key at `/usr/share/keyrings/incog-archive-keyring.gpg`, so a new expiry date or a new key arrives with `apt upgrade`.
- **Documentation site** at [incog-cli.vercel.app/docs.html](https://incog-cli.vercel.app/docs.html): install, guide, commands, security model and more, with search (Ctrl/Cmd+K) and a command reference built from `--help`.

## Changed

- The website's home page and docs share one design and one light/dark theme.

Full list: [CHANGELOG.md](../../CHANGELOG.md).
