#!/usr/bin/env bash
# Add .deb packages to Incog's APT repository and re-sign it.
#   APT_KEY_ID=70CB7EAFD052028A scripts/build-apt-repo.sh REPO_DIR incog_*.deb
# REPO_DIR is a checkout of github.com/BereketW/incog-apt (served by GitHub
# Pages). Older versions stay in the pool; apt installs the newest.
set -euo pipefail
repo="${1:?usage: build-apt-repo.sh REPO_DIR DEB...}"; shift
[ "$#" -gt 0 ] || { echo "no .deb files given" >&2; exit 2; }
key="${APT_KEY_ID:?set APT_KEY_ID to the signing key}"
here="$(cd "$(dirname "$0")/.." && pwd)"

mkdir -p "$repo/pool/main/i/incog"
for deb in "$@"; do
  dpkg-deb --field "$deb" Package | grep -qx incog || { echo "$deb is not an incog package" >&2; exit 1; }
  cp -f "$deb" "$repo/pool/main/i/incog/"
done

cd "$repo"
for arch in amd64 arm64; do
  dir="dists/stable/main/binary-$arch"
  mkdir -p "$dir"
  apt-ftparchive --arch "$arch" packages pool > "$dir/Packages"
  gzip -9nkf "$dir/Packages"
done
apt-ftparchive \
  -o APT::FTPArchive::Release::Origin=Incog \
  -o APT::FTPArchive::Release::Label=Incog \
  -o APT::FTPArchive::Release::Suite=stable \
  -o APT::FTPArchive::Release::Codename=stable \
  -o "APT::FTPArchive::Release::Architectures=amd64 arm64" \
  -o APT::FTPArchive::Release::Components=main \
  -o "APT::FTPArchive::Release::Description=Incog: incognito mode for your terminal" \
  release dists/stable > dists/stable/Release.new
mv dists/stable/Release.new dists/stable/Release
gpg --batch --yes --local-user "$key" --armor --detach-sign -o dists/stable/Release.gpg dists/stable/Release
gpg --batch --yes --local-user "$key" --clearsign -o dists/stable/InRelease dists/stable/Release

gpg --export "$key" > incog-archive-keyring.gpg
gpg --armor --export "$key" > incog-archive-keyring.asc
touch .nojekyll
cp "$here/packaging/apt/README.md" README.md
cp "$here/packaging/apt/index.html" index.html
echo "repository: $(ls pool/main/i/incog | wc -l) package(s); newest: $(ls pool/main/i/incog | sort -V | tail -2 | tr '\n' ' ')"
