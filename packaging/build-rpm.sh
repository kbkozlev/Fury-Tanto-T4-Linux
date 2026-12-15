#!/bin/sh
# Build the Fedora package from the last commit into dist/.
# Run on Fedora with the build dependencies from the spec installed.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
spec=packaging/fury-tanto-t4.spec
version=$(sed -n 's/^Version:[[:space:]]*//p' "$spec")
name=Fury-Tanto-T4-Linux-$version
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/SOURCES" dist
git archive --format=tar.gz --prefix="$name/" -o "$work/SOURCES/$name.tar.gz" HEAD
rpmbuild -bb --define "_topdir $work" "$spec"
# The debug packages stay out of dist/.
cp "$work"/RPMS/*/fury-tanto-t4-"$version"-*.rpm dist/

printf "\nPackage ready:\n"
ls "$root"/dist/fury-tanto-t4-"$version"-*.rpm
