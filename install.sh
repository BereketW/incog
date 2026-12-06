#!/bin/sh
# Incog installer: downloads a release build, verifies its checksum, installs it.
#
#   curl -fsSL https://raw.githubusercontent.com/BereketW/incog/main/install.sh | sh
#
# Options (environment variables):
#   INCOG_PREFIX        install prefix (default: ~/.local -> ~/.local/bin/incog)
#   INCOG_VERSION       release tag, e.g. v0.1.11 (default: latest)
#   INCOG_DOWNLOAD_URL  base URL holding the release assets (mirrors / testing)
#
# Nothing outside the prefix is modified; your shell rc files are left alone.
set -eu

REPO="BereketW/incog"
PREFIX="${INCOG_PREFIX:-$HOME/.local}"
VERSION="${INCOG_VERSION:-latest}"

say() { printf 'incog-install: %s\n' "$*"; }
die() { printf 'incog-install: error: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "required command not found: $1"; }

[ "$(uname -s)" = "Linux" ] || die "Incog only supports Linux (uses bubblewrap and Linux namespaces)"
case "$(uname -m)" in
  x86_64 | amd64) arch="x86_64" ;;
  aarch64 | arm64) arch="aarch64" ;;
  *) die "unsupported architecture: $(uname -m) (supported: x86_64, aarch64)" ;;
esac

need curl
need tar
need sha256sum

name="incog-${arch}-unknown-linux-gnu"
if [ -n "${INCOG_DOWNLOAD_URL:-}" ]; then
  base="${INCOG_DOWNLOAD_URL%/}"
elif [ "$VERSION" = "latest" ]; then
  base="https://github.com/${REPO}/releases/latest/download"
else
  base="https://github.com/${REPO}/releases/download/${VERSION}"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM

say "downloading ${name}.tar.gz (${VERSION})"
curl -fsSL "${base}/${name}.tar.gz" -o "${tmp}/${name}.tar.gz" \
  || die "download failed: ${base}/${name}.tar.gz"
curl -fsSL "${base}/${name}.tar.gz.sha256" -o "${tmp}/${name}.tar.gz.sha256" \
  || die "checksum download failed"

(cd "$tmp" && sha256sum -c "${name}.tar.gz.sha256" >/dev/null) \
  || die "checksum mismatch for ${name}.tar.gz; refusing to install"

tar -C "$tmp" -xzf "${tmp}/${name}.tar.gz"
src="${tmp}/${name}"
[ -x "${src}/bin/incog" ] && [ -x "${src}/bin/incog-exec" ] || die "archive is missing binaries"

mkdir -p "${PREFIX}/bin" "${PREFIX}/share/incog" "${PREFIX}/share/doc/incog"
install -m755 "${src}/bin/incog" "${src}/bin/incog-exec" "${PREFIX}/bin/"
# Replace bundled policies/integrations; user overrides live in ~/.config/incog.
# The same share/incog dir holds user data (incog.db, profiles/, runtime/): never touch those.
rm -rf "${PREFIX}/share/incog/policies" "${PREFIX}/share/incog/integrations"
cp -R "${src}/share/incog/policies" "${src}/share/incog/integrations" "${PREFIX}/share/incog/"
cp -R "${src}/share/doc/incog/." "${PREFIX}/share/doc/incog/"
# Shell completions (bash-completion and fish find these under ~/.local/share).
# Man pages under ~/.local/share/man are found by man(1) when ~/.local/bin is in PATH.
for dir in bash-completion/completions zsh/site-functions fish/vendor_completions.d man/man1; do
  if [ -d "${src}/share/${dir}" ]; then
    mkdir -p "${PREFIX}/share/${dir}"
    cp "${src}/share/${dir}/"* "${PREFIX}/share/${dir}/"
  fi
done

say "installed $("${PREFIX}/bin/incog" version | head -1) to ${PREFIX}/bin"

if ! command -v bwrap >/dev/null 2>&1; then
  say "WARNING: bubblewrap (bwrap) is not installed; Incog cannot start sessions without it."
  say "  Debian/Ubuntu: sudo apt install bubblewrap   Fedora: sudo dnf install bubblewrap   Arch: sudo pacman -S bubblewrap"
fi

case ":${PATH}:" in
  *":${PREFIX}/bin:"*) ;;
  *) say "add to your shell rc:  export PATH=\"${PREFIX}/bin:\$PATH\"" ;;
esac

shell_name="$(basename "${SHELL:-sh}")"
case "$shell_name" in
  zsh) rc="${PREFIX}/share/incog/integrations/zsh/incog.zsh" ;;
  bash) rc="${PREFIX}/share/incog/integrations/bash/incog.bash" ;;
  fish) rc="${PREFIX}/share/incog/integrations/fish/incog.fish" ;;
  *) rc="" ;;
esac
if [ -n "$rc" ]; then
  say "optional helpers (incognito, incog-profile, Ctrl+Alt+I menu):  source ${rc}"
fi
say "next: run 'incog doctor'; 'incog desktop install' adds an app launcher entry"
