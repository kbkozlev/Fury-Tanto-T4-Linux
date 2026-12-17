#!/bin/sh
# Check that Cargo, the Fedora spec, the Debian changelog and the page for software
# centers agree on the version.
# With an argument such as v1.2.0, the release tag must match too.
set -eu

cd "$(dirname -- "$0")/.."
cargo=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
rpm=$(sed -n 's/^Version:[[:space:]]*//p' packaging/fury-tanto-t4.spec)
deb=$(sed -n '1s/.*(\(.*\)).*/\1/p' debian/changelog)
page=$(sed -n '/<release /{s/.* version="\([^"]*\)".*/\1/p;q}' crates/tanto-gui/desktop/*.metainfo.xml)
tag=${1:-v$cargo}

printf 'Cargo %s, Fedora %s, Debian %s, software centers %s, tag %s\n' \
    "$cargo" "$rpm" "$deb" "$page" "$tag"
if [ -z "$cargo" ] || [ "$rpm" != "$cargo" ] || [ "$deb" != "$cargo" ] ||
    [ "$page" != "$cargo" ] || [ "$tag" != "v$cargo" ]; then
    echo 'The versions do not match.' >&2
    exit 1
fi
