#!/usr/bin/env bash
# Build a binary .deb from debian/ (native package).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

need() {
  command -v "$1" >/dev/null || {
    echo "missing: $1 (try: sudo apt install debhelper cargo rustc)" >&2
    exit 1
  }
}
need dpkg-buildpackage
need cargo

chmod +x debian/rules
export DEB_BUILD_OPTIONS=nocheck
# Extra args go to dpkg-buildpackage, e.g. -d when Rust comes from rustup, not apt.
dpkg-buildpackage -b -us -uc "$@"

echo
echo "Built:"
ls -1 "${ROOT}/.."/*.deb 2>/dev/null || ls -1 "${ROOT}"/*.deb 2>/dev/null || true
echo "Install: sudo apt install ../incog_$(dpkg-parsechangelog -S Version)_$(dpkg --print-architecture).deb"