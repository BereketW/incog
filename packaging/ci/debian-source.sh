#!/usr/bin/env bash
# Build Incog's Debian source package for an upload to Debian (via
# mentors.debian.net), from the release tag and packaging/debian-official.
#
#   packaging/ci/debian-source.sh                 build unsigned, to check it
#   packaging/ci/debian-source.sh --sign KEYID    build and sign with your key
#   packaging/ci/debian-source.sh --sign KEYID --upload
#                                                  ... and upload to mentors
# Output: target/debian-src/
set -euo pipefail
cd "$(dirname "$0")/../.."
sign="" upload=0
while [ $# -gt 0 ]; do
  case "$1" in
    --sign) sign="$2"; shift 2 ;;
    --upload) upload=1; shift ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

V=$(sed -n '1s/^incog (\(.*\)-[0-9]*) .*/\1/p' packaging/debian-official/debian/changelog)
git rev-parse -q --verify "refs/tags/v$V" >/dev/null || { echo "no tag v$V for the version in debian/changelog" >&2; exit 1; }
out=target/debian-src
rm -rf "$out" && mkdir -p "$out"

# The upstream tarball is exactly the release tag.
git archive --format=tar.gz --prefix="incog-$V/" -o "$out/incog_$V.orig.tar.gz" "v$V"
tar -xzf "$out/incog_$V.orig.tar.gz" -C "$out"
rm -rf "$out/incog-$V/debian"
cp -a packaging/debian-official/debian "$out/incog-$V/debian"

cd "$out/incog-$V"
# -S source only; -d and -nc: no build dependencies or clean needed for that.
if [ -n "$sign" ]; then
  dpkg-buildpackage -S -d -nc --sign-key="$sign"
else
  dpkg-buildpackage -S -d -nc -us -uc
fi
cd ..
ls -l incog_"$V"*

if [ "$upload" = 1 ]; then
  [ -n "$sign" ] || { echo "--upload needs --sign: Debian rejects unsigned uploads" >&2; exit 2; }
  changes=$(ls incog_"$V"-*_source.changes)
  # mentors takes the files named in .changes by HTTPS PUT, .changes last.
  files=$(sed -n '/^Files:/,/^[^ ]/p' "$changes" | awk '/^ /{print $5}')
  for f in $files "$changes"; do
    echo "uploading $f"
    curl --fail --silent --show-error -T "$f" "https://mentors.debian.net/upload/$f"
  done
  echo "uploaded; mentors.debian.net emails you when it has processed the package"
fi
