#!/bin/sh
# Set the version in Cargo, the Fedora spec, the Debian changelog, the Arch recipe and the
# page for software centers. The changes are read from standard input, one per line:
#
#   packaging/set-version.sh 1.3.0 < changes.txt
set -eu

version=${1:-}
if [ $# -ne 1 ] || ! printf '%s\n' "$version" | grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+'; then
    sed -n '2,5s/^# \{0,1\}//p' "$0" >&2
    exit 2
fi
cd "$(dirname -- "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

grep -v '^[[:space:]]*$' > "$work/changes" || { echo 'Give at least one change.' >&2; exit 1; }
if grep -q "^fury-tanto-t4 ($version) " debian/changelog; then
    echo "Version $version is already in the changelog." >&2
    exit 1
fi
maintainer=$(sed -n 's/^Maintainer: //p' debian/control)

sed -i "s/^version = \".*\"/version = \"$version\"/" Cargo.toml
sed -i "/^name = \"tanto-/{n;s/^version = \".*\"/version = \"$version\"/}" Cargo.lock

spec=packaging/fury-tanto-t4.spec
{
    printf '* %s %s - %s-1\n' "$(LC_ALL=C date '+%a %b %d %Y')" "$maintainer" "$version"
    # A percent sign starts a macro in a spec.
    sed 's/%/%%/g; s/^/- /' "$work/changes"
    echo
} > "$work/spec"
sed -i -e "s/^\(Version:[[:space:]]*\).*/\1$version/" -e 's/^\(Release:[[:space:]]*\)[0-9]*/\11/' \
    -e "/^%changelog/r $work/spec" "$spec"
sed -i -e "s/^pkgver=.*/pkgver=$version/" -e 's/^pkgrel=.*/pkgrel=1/' packaging/arch/PKGBUILD

{
    printf 'fury-tanto-t4 (%s) trixie; urgency=medium\n\n' "$version"
    sed 's/^/  * /' "$work/changes"
    printf '\n -- %s  %s\n\n' "$maintainer" "$(LC_ALL=C date -R)"
    cat debian/changelog
} > "$work/changelog"
cat "$work/changelog" > debian/changelog

{
    printf '    <release version="%s" date="%s">\n' "$version" "$(date +%F)"
    printf '      <url type="details">%s/releases/tag/v%s</url>\n' \
        https://github.com/kbkozlev/Fury-Tanto-T4-Linux "$version"
    printf '      <description>\n        <ul>\n'
    sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g; s|.*|          <li>&</li>|' "$work/changes"
    printf '        </ul>\n      </description>\n    </release>\n'
} > "$work/release"
sed -i "/^  <releases>/r $work/release" crates/tanto-gui/desktop/*.metainfo.xml

packaging/check-version.sh
