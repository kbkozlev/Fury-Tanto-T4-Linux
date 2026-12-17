#!/bin/sh
# Check packaging/set-version.sh on a copy of the source.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$root"
cp -r --parents Cargo.toml Cargo.lock debian packaging crates/tanto-gui/desktop "$work"
cd "$work"

printf 'First change.\nUp to 100%% more.\nCut & paste <b>.\n' | packaging/set-version.sh 98.7.6
packaging/check-version.sh v98.7.6
test "$(grep -c '^version = "98.7.6"' Cargo.lock)" -eq 2
test "$(grep -c '98\.7\.6' Cargo.toml)" -eq 1
head -n 4 debian/changelog | grep -qx '  \* Up to 100% more\.'
grep -A 3 '^%changelog' packaging/fury-tanto-t4.spec | grep -qx -- '- Up to 100%% more\.'
grep -qx 'pkgver=98\.7\.6' packaging/arch/PKGBUILD
page=crates/tanto-gui/desktop/io.github.kbkozlev.FuryTantoT4.metainfo.xml
grep -qx '          <li>Cut &amp; paste &lt;b&gt;\.</li>' "$page"
test "$(grep -c '<release ' "$page")" -eq "$(grep -c '^fury-tanto-t4 (' debian/changelog)"
appstreamcli validate --no-net "$page"

# A release that the page does not list yet is noticed.
cp "$page" saved
sed -i 's/<release version="98\.7\.6"/<release version="98.7.5"/' "$page"
if packaging/check-version.sh; then exit 1; fi
mv saved "$page"

# Refuse a repeated version, a malformed one and an empty list of changes.
if echo Again. | packaging/set-version.sh 98.7.6; then exit 1; fi
if echo Change. | packaging/set-version.sh 1.3; then exit 1; fi
if packaging/set-version.sh 98.7.7 < /dev/null; then exit 1; fi
packaging/check-version.sh v98.7.6
echo 'set-version: passed'
