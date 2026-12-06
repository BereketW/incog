#!/usr/bin/env bash
# Build release binaries and package them as dist/incog-<target>.tar.gz (+ .sha256).
#
# Used by .github/workflows/release.yml and runnable locally:
#   ./scripts/package-release.sh
#
# libseccomp is linked statically so the binaries only need glibc and `bwrap`
# on the target machine. Build on the oldest glibc you want to support.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

arch="$(uname -m)"
case "$arch" in
  x86_64 | aarch64) ;;
  *) echo "unsupported architecture: $arch" >&2; exit 1 ;;
esac
target="${arch}-unknown-linux-gnu"
multiarch="$(gcc -dumpmachine 2>/dev/null || echo "${arch}-linux-gnu")"

export LIBSECCOMP_LINK_TYPE=static
export LIBSECCOMP_LIB_PATH="${LIBSECCOMP_LIB_PATH:-/usr/lib/${multiarch}}"
if [ ! -f "${LIBSECCOMP_LIB_PATH}/libseccomp.a" ]; then
  echo "missing ${LIBSECCOMP_LIB_PATH}/libseccomp.a (install libseccomp-dev)" >&2
  exit 1
fi

cargo build --release --locked --bins

name="incog-${target}"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
pkg="${stage}/${name}"

install -d "${pkg}/bin" "${pkg}/share/incog" "${pkg}/share/doc/incog"
install -m755 target/release/incog target/release/incog-exec "${pkg}/bin/"
cp -R policies "${pkg}/share/incog/policies"
cp -R integrations "${pkg}/share/incog/integrations"
install -m644 README.md LICENSE-APACHE LICENSE-MIT "${pkg}/share/doc/incog/"
install -m644 docs/user/*.md "${pkg}/share/doc/incog/"
install -d "${pkg}/share/bash-completion/completions" "${pkg}/share/zsh/site-functions" \
  "${pkg}/share/fish/vendor_completions.d"
target/release/incog completion bash > "${pkg}/share/bash-completion/completions/incog"
target/release/incog completion zsh > "${pkg}/share/zsh/site-functions/_incog"
target/release/incog completion fish > "${pkg}/share/fish/vendor_completions.d/incog.fish"
# Man pages: incog(1) and one per subcommand (incog-profile-create(1), ...).
target/release/incog man "${pkg}/share/man/man1" >/dev/null
gzip -9n "${pkg}/share/man/man1/"*.1

# Fail the release if seccomp is still dynamically linked.
if ldd "${pkg}/bin/incog-exec" | grep -q libseccomp; then
  echo "incog-exec still links libseccomp dynamically" >&2
  exit 1
fi

mkdir -p dist
tar -C "$stage" -czf "dist/${name}.tar.gz" "$name"
(cd dist && sha256sum "${name}.tar.gz" > "${name}.tar.gz.sha256")
echo "dist/${name}.tar.gz"
