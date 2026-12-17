#!/bin/sh
set -eu

if [ "$#" -ne 2 ] || [ -z "$2" ]; then
    printf 'Usage: %s <release-binary-directory> <package-staging-directory>\n' "$0" >&2
    exit 2
fi

source_dir=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
binaries=$1
stage=$2
app_id=io.github.kbkozlev.FuryTantoT4

install -Dm0755 "$binaries/tanto-gui" "$stage/usr/bin/tanto-gui"
install -Dm0755 "$binaries/tantoctl" "$stage/usr/bin/tantoctl"
install -Dm0644 "$source_dir/docs/tantoctl.1" "$stage/usr/share/man/man1/tantoctl.1"
install -Dm0644 "$source_dir/crates/tanto-gui/desktop/$app_id.desktop" \
    "$stage/usr/share/applications/$app_id.desktop"
install -Dm0644 "$source_dir/crates/tanto-gui/desktop/$app_id.metainfo.xml" \
    "$stage/usr/share/metainfo/$app_id.metainfo.xml"
install -Dm0644 "$source_dir/crates/tanto-gui/assets/$app_id.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/$app_id.svg"
install -Dm0644 "$source_dir/packaging/71-tanto-t4.rules" \
    "$stage/usr/lib/udev/rules.d/71-tanto-t4.rules"
