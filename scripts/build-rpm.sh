#!/usr/bin/env bash
# Build an RPM from a published release (or a local dist/ tarball):
#   ./scripts/build-rpm.sh 0.1.13
#   INCOG_TARBALL=dist/incog-x86_64-unknown-linux-gnu.tar.gz ./scripts/build-rpm.sh 0.1.13
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ver="${1:?usage: build-rpm.sh VERSION}"
arch="$(uname -m)"
top="$(mktemp -d)"
trap 'rm -rf "$top"' EXIT
mkdir -p "$top/SOURCES" "$top/SPECS"
tarball="incog-${arch}-unknown-linux-gnu.tar.gz"
if [ -n "${INCOG_TARBALL:-}" ]; then
  cp "$INCOG_TARBALL" "$top/SOURCES/$tarball"
else
  base="https://github.com/BereketW/incog/releases/download/v${ver}"
  curl -fsSL "$base/$tarball" -o "$top/SOURCES/$tarball"
  want="$(curl -fsSL "$base/$tarball.sha256" | awk '{print $1}')"
  echo "$want  $top/SOURCES/$tarball" | sha256sum -c - >/dev/null
fi
rpmbuild -bb --define "_topdir $top" --define "incog_version $ver" "$ROOT/packaging/rpm/incog.spec" >/dev/null
mkdir -p "$ROOT/dist"
cp "$top"/RPMS/*/incog-*.rpm "$ROOT/dist/"
ls "$ROOT"/dist/incog-*.rpm
