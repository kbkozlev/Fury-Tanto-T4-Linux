#!/bin/sh
# Install a package on a clean system, check that it works, and remove it again.
# Run as root in a Fedora or Debian container:
#
#   tests/packaging/install.sh dist/fury-tanto-t4-1.2.0-1.fc45.x86_64.rpm
set -eu

[ $# -eq 1 ] || { echo "Usage: $0 PACKAGE" >&2; exit 2; }
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml")
package=$(realpath "$1")

case $package in
    *.rpm) dnf -y install "$package" ;;
    *.deb) apt-get -y install --no-install-recommends "$package" ;;
    *) echo "Unknown package type: $package" >&2; exit 2 ;;
esac

set -x
test "$(tantoctl --version)" = "tantoctl $version"
test "$(tanto-gui --version)" = "tanto-gui $version"
tantoctl profile main /tmp/tanto-main.json
tantoctl profile preview /tmp/tanto-main.json > /dev/null
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software tanto-gui --smoke-test
# The app must run with later Qt versions too. See packaging/qt-tools/qmlcachegen.
if grep -aq PRIVATE_API /usr/bin/tanto-gui; then exit 1; fi
test -f /usr/lib/udev/rules.d/71-tanto-t4.rules
# Containers often leave out manuals, so ask the package itself.
case $package in
    *.rpm) rpm -ql fury-tanto-t4 ;;
    *.deb) dpkg -L fury-tanto-t4 ;;
esac | grep -x '/usr/share/man/man1/tantoctl\.1\.gz'
test -f /usr/share/applications/io.github.kbkozlev.FuryTantoT4.desktop
test -f /usr/share/metainfo/io.github.kbkozlev.FuryTantoT4.metainfo.xml

case $package in
    *.rpm) dnf -y remove fury-tanto-t4 ;;
    *.deb) apt-get -y purge fury-tanto-t4 ;;
esac
test ! -e /usr/bin/tanto-gui
test ! -e /usr/lib/udev/rules.d/71-tanto-t4.rules
