#!/bin/sh
# Build the Arch Linux package from the last commit into dist/.
# Run on Arch Linux as a normal user with base-devel and the packages named in
# packaging/arch/PKGBUILD installed.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
version=$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)
name=Fury-Tanto-T4-Linux-$version
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p dist
# makepkg downloads the source only if this file is missing.
git archive --format=tar.gz --prefix="$name/" -o "$work/$name.tar.gz" HEAD
cp packaging/arch/PKGBUILD "$work/"
(cd "$work" && PKGDEST=$work/out makepkg --noconfirm)
cp "$work"/out/fury-tanto-t4-*.pkg.tar.zst dist/

printf "\nPackage ready:\n"
ls "$root"/dist/fury-tanto-t4-*.pkg.tar.zst
