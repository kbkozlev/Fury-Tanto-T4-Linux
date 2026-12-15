#!/bin/sh
# Build the Debian package from the last commit into dist/.
# Run on Debian with the build dependencies from debian/control installed.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/source" dist
git archive HEAD | tar -x -C "$work/source"
(cd "$work/source" && dpkg-buildpackage -us -uc -b)
# The debug packages stay out of dist/.
cp "$work"/fury-tanto-t4_*.deb dist/

printf "\nPackage ready:\n"
ls "$root"/dist/fury-tanto-t4_*.deb
