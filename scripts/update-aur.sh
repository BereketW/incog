#!/usr/bin/env bash
# Render packaging/aur/PKGBUILD (and .SRCINFO if makepkg exists) for a published release.
#   ./scripts/update-aur.sh 0.1.11
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ver="${1:?usage: update-aur.sh VERSION}"
base="https://github.com/BereketW/incog/releases/download/v${ver}"
sum() { curl -fsSL "${base}/incog-$1-unknown-linux-gnu.tar.gz.sha256" | awk '{print $1}'; }
x86="$(sum x86_64)"; arm="$(sum aarch64)"
noreply="$(grep -o '<[^>]*noreply[^>]*>' "$ROOT/debian/control" | tr -d '<>')"
sed -e "s/@VERSION@/${ver}/" -e "s/@SHA_X86_64@/${x86}/" -e "s/@SHA_AARCH64@/${arm}/" \
    -e "s/@NOREPLY@/${noreply}/" "$ROOT/packaging/aur/PKGBUILD.in" > "$ROOT/packaging/aur/PKGBUILD"
if command -v makepkg >/dev/null; then (cd "$ROOT/packaging/aur" && makepkg --printsrcinfo > .SRCINFO); fi
echo "packaging/aur/PKGBUILD for ${ver}"
