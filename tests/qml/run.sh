#!/bin/sh
# Test the app window with a fake mouse. Needs only Qt, not a build of the app.
#
#   tests/qml/run.sh             all tests
#   tests/qml/run.sh tst_dpi     one file
#   tests/qml/run.sh tst_dpi Dpi::test_typed_value_is_sent
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
gui=$here/../../crates/tanto-gui
for runner in "${QMLTESTRUNNER:-}" qmltestrunner-qt6 /usr/lib/qt6/bin/qmltestrunner qmltestrunner; do
    [ -n "$runner" ] && command -v "$runner" >/dev/null && break
    runner=
done
if [ -z "$runner" ]; then
    echo "Install qmltestrunner: qt6-qtdeclarative-devel on Fedora, qt6-declarative-dev-tools and qml6-module-qttest on Debian." >&2
    exit 1
fi
input=$here${1:+/${1%.qml}.qml}
[ $# -eq 0 ] || shift

# The app's own QML files, with support/Editor.qml in place of the Rust controller.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
module=$work/Tanto/Workbench
mkdir -p "$module"
cp -r "$gui/qml" "$gui/assets" "$here/support/." "$module/"
{
    echo 'module Tanto.Workbench'
    echo 'Editor 1.0 Editor.qml'
    for file in "$gui"/qml/*.qml; do
        name=$(basename "$file" .qml)
        ! grep -q '^pragma Singleton' "$file" || printf 'singleton '
        echo "$name 1.0 qml/$name.qml"
    done
} > "$module/qmldir"

QML_XHR_ALLOW_FILE_READ=1 QT_QUICK_CONTROLS_STYLE=Fusion \
    QT_QPA_PLATFORM=${QT_QPA_PLATFORM:-offscreen} QT_QUICK_BACKEND=${QT_QUICK_BACKEND:-software} \
    "$runner" -import "$work" -input "$input" "$@"
