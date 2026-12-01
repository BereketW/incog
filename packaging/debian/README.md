# Debian packaging

Build a binary package from the repo root:

```bash
sudo apt install debhelper cargo rustc
./scripts/build-deb.sh
sudo apt install ../incog_$(dpkg-parsechangelog -S Version)_$(dpkg --print-architecture).deb
```

The package installs `incog`, `incog-exec`, bundled policies under `/usr/share/incog/policies`, and shell integration files under `/usr/share/incog/integrations`.

Release checklist: [docs/development/release-0.1.0.md](../docs/development/release-0.1.0.md).