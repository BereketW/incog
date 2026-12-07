#!/usr/bin/env bash
# Build Incog as Debian would, in a debian:sid container, from Debian's own
# crates only (offline), then lint and install it. Run from the repository root:
#   docker run --rm -v "$PWD:/src:ro" debian:sid bash /src/packaging/ci/debian-unstable.sh
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
echo 'Acquire::Retries "5";' > /etc/apt/apt.conf.d/80retries
apt-get update -qq
apt-get install -y -qq --no-install-recommends devscripts equivs lintian dh-cargo rsync ca-certificates >/dev/null
V=$(sed -n 's/^version = "\(.*\)"/\1/p' /src/Cargo.toml | head -1)
mkdir -p /build
rsync -a --exclude target --exclude .git --exclude site --exclude debian --exclude .cargo /src/ "/build/incog-$V/"
(cd /build && tar czf "incog_$V.orig.tar.gz" "incog-$V")
cp -a /src/packaging/debian-official/debian "/build/incog-$V/debian"
sed -i "1s/(.*-1)/($V-1)/" "/build/incog-$V/debian/changelog"
cd "/build/incog-$V"

echo "::group::Build dependencies from Debian"
if ! apt-get build-dep -y --no-install-recommends ./ >/tmp/bd.log 2>&1; then
  tail -15 /tmp/bd.log
  echo "::endgroup::"
  echo "== Build-Depends that Debian unstable cannot satisfy:"
  # One line per dependency: what we ask for, and what Debian has.
  sed -n '/^Build-Depends:/,/^[A-Z][A-Za-z-]*:/p' debian/control | sed '1s/^Build-Depends://; $d' | tr ',' '\n' \
    | sed 's/^ *//; s/ *$//' | grep -v '^$' | while read -r dep; do
      pkg=$(echo "$dep" | sed 's/ .*//; s/:native$//')
      want=$(echo "$dep" | grep -o '(.*)' || true)
      have=$(apt-cache policy "$pkg" 2>/dev/null | awk '/Candidate:/{print $2}')
      if [ -z "$have" ] || [ "$have" = "(none)" ]; then
        prov=$(apt-cache showpkg "$pkg" 2>/dev/null | sed -n '/^Reverse Provides:/,$p' | sed 1d | head -3 | tr '\n' ';')
        if [ -n "$prov" ]; then echo "  virtual  $pkg $want  provided by: $prov"; else echo "  MISSING  $pkg $want"; fi
      else
        ver=$(echo "$want" | sed 's/[()>= ]//g')
        if [ -n "$ver" ] && ! dpkg --compare-versions "$have" ge "$ver"; then echo "  TOO OLD  $pkg $want  Debian has $have"; fi
      fi
    done
  exit 1
fi
echo "::endgroup::"

echo "::group::dpkg-buildpackage (offline, Debian crates only)"
dpkg-buildpackage -us -uc 2>&1 | tee /tmp/build.log
echo "::endgroup::"
grep -E "^test result" /tmp/build.log | awk '{p+=$4; f+=$6} END {print "tests during the package build: passed=" p " failed=" f; exit (f > 0)}'

echo "::group::lintian"
lintian -I --pedantic --no-tag-display-limit /build/incog_*.changes | tee /tmp/lintian.txt || true
echo "::endgroup::"
if grep -q "^E:" /tmp/lintian.txt; then echo "lintian errors:"; grep "^E:" /tmp/lintian.txt; exit 1; fi

apt-get install -y -qq "/build/incog_${V}-1_$(dpkg --print-architecture).deb" >/dev/null
incog version | head -1
incog policy validate
ldd /usr/bin/incog | grep -q libsqlite3 && echo "links the system libsqlite3"
test "$(ls /usr/share/man/man1 | grep -c '^incog')" -gt 30 && echo "man pages installed"
