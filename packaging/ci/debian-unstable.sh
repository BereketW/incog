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
mk-build-deps -i -r -t "apt-get -y -qq --no-install-recommends" debian/control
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
