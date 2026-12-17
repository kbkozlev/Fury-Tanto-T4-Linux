#!/bin/sh
# Build the package repository with a throwaway key, find the app in the data for
# software centers, install an old version with dnf and apt, publish the new version
# and upgrade. openSUSE and Arch Linux have no old version, so they install the new one.
# Needs Podman.
#
#   tests/packaging/repository.sh OLD_PACKAGES_DIR NEW_PACKAGES_DIR
#
# Each directory holds one .rpm and one .deb, and the new one also a .pkg.tar.zst. The
# new version must be higher.
set -eu

[ $# -eq 2 ] || { echo "Usage: $0 OLD_PACKAGES_DIR NEW_PACKAGES_DIR" >&2; exit 2; }
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
old=$(realpath "$1")
new=$(realpath "$2")
new_version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml")
fedora=$(basename "$(ls "$new"/*.rpm)" | sed -n 's/.*\.fc\([0-9]*\)\..*/\1/p')

pod=tanto-repository-test-$$
work=$(mktemp -d)
cleanup() {
    podman pod rm --force --time 0 "$pod" > /dev/null 2>&1 || :
    podman unshare rm -rf "$work"
}
trap cleanup EXIT
mkdir "$work/packages" "$work/www"

# All containers in the pod share the address, so localhost reaches the web server.
podman pod create --name "$pod" > /dev/null
run() {
    podman run --pod "$pod" --security-opt label=disable \
        -v "$root:/source:ro" -v "$work:/work" "$@"
}

run --detach --name "$pod-server" docker.io/library/debian:13 sleep infinity > /dev/null
server() {
    podman exec --env DEBIAN_FRONTEND=noninteractive --env GNUPGHOME=/root/key "$pod-server" sh -euc "$1"
}
server "apt-get update -qq
    apt-get -yqq install --no-install-recommends appstream-compose \
        apt-utils ca-certificates createrepo-c gnupg libarchive-tools librsvg2-common \
        makepkg pacman-package-manager python3-minimal python3 rpm zstd
    mkdir -m 700 /root/key
    gpg --batch --passphrase '' --quick-generate-key 'Repository test' rsa3072 sign never"
podman exec --detach "$pod-server" python3 -m http.server --directory /work/www 8000

publish() {
    cp "$1"/* "$work/packages/"
    server "rm -rf /work/www/* /work/site
        /source/packaging/build-repository.sh /work/packages /work/site http://localhost:8000
        cp -r /work/site/. /work/www/"
}

on() {
    podman exec --env DEBIAN_FRONTEND=noninteractive "$pod-$1" sh -euc "$2"
}
# The first script runs on Fedora, the second on Debian and on Ubuntu.
client() {
    on fedora "$2"
    on debian "$3"
    on ubuntu "$3"
    echo "== $1: passed"
}
run --detach --name "$pod-fedora" "registry.fedoraproject.org/fedora:$fedora" sleep infinity > /dev/null
run --detach --name "$pod-debian" docker.io/library/debian:13 sleep infinity > /dev/null
run --detach --name "$pod-ubuntu" docker.io/library/ubuntu:26.04 sleep infinity > /dev/null
run --detach --name "$pod-opensuse" registry.opensuse.org/opensuse/tumbleweed:latest sleep infinity > /dev/null
run --detach --name "$pod-arch" docker.io/library/archlinux:latest sleep infinity > /dev/null

publish "$old"
# Software centers read this data. The app is not installed yet.
# On Fedora they use PackageKit, which asks for the appstream data by itself. dnf
# does so only with this option.
found="test ! -e /usr/share/metainfo/io.github.kbkozlev.FuryTantoT4.metainfo.xml
    appstreamcli search tanto | tee /tmp/found
    grep -q 'Package: fury-tanto-t4' /tmp/found
    ls -R /var/cache/swcatalog /var/lib/swcatalog 2>/dev/null || :"
client "Find the app before it is installed" "
    dnf -y install 'dnf-command(config-manager)' appstream libdnf5-plugin-appstream
    dnf config-manager addrepo --from-repofile=http://localhost:8000/fury-tanto-t4.repo
    dnf -y --refresh --setopt=optional_metadata_types=appstream makecache
    $found
" "
    apt-get update -qq
    apt-get -yqq install --no-install-recommends appstream apt-config-icons ca-certificates wget
    wget -qO /etc/apt/sources.list.d/fury-tanto-t4.sources http://localhost:8000/fury-tanto-t4.sources
    apt-get update
    $found
"
client "Install from the repository" "
    dnf -y install fury-tanto-t4
    tantoctl --version
    test \"\$(tantoctl --version)\" != 'tantoctl $new_version'
" "
    apt-get -y install --no-install-recommends fury-tanto-t4
    tantoctl --version
    test \"\$(tantoctl --version)\" != 'tantoctl $new_version'
"

publish "$new"
client "Upgrade to $new_version" "
    dnf -y --refresh upgrade fury-tanto-t4
    test \"\$(tantoctl --version)\" = 'tantoctl $new_version'
" "
    apt-get update
    apt-get -y --only-upgrade install fury-tanto-t4
    test \"\$(tantoctl --version)\" = 'tantoctl $new_version'
"

on opensuse "
    zypper --non-interactive addrepo http://localhost:8000/fury-tanto-t4-opensuse.repo
    zypper --non-interactive --gpg-auto-import-keys install --no-recommends fury-tanto-t4
    test \"\$(tantoctl --version)\" = 'tantoctl $new_version'
"
on arch "
    curl -sSO http://localhost:8000/fury-tanto-t4.asc
    pacman-key --init
    pacman-key --populate archlinux
    pacman-key --add fury-tanto-t4.asc
    pacman-key --lsign-key \$(gpg --show-keys --with-colons fury-tanto-t4.asc | sed -n 's/^fpr:*\\([0-9A-F]*\\):/\\1/p')
    printf '\\n[fury-tanto-t4]\\nServer = http://localhost:8000/arch/\$arch\\n' >> /etc/pacman.conf
    pacman -Syu --noconfirm fury-tanto-t4
    test \"\$(tantoctl --version)\" = 'tantoctl $new_version'
"
echo "== Install $new_version on openSUSE and Arch Linux: passed"

# A repository signed with another key must be refused.
server "rm -rf /root/key
    mkdir -m 700 /root/key
    gpg --batch --passphrase '' --quick-generate-key 'Wrong key' rsa3072 sign never"
publish "$new"
client "Refuse another signing key" "
    if dnf -y --refresh --repo=fury-tanto-t4 --setopt=fury-tanto-t4.skip_if_unavailable=0 \\
        --setopt=fury-tanto-t4.gpgkey= reinstall fury-tanto-t4; then exit 1; fi
" "
    if apt-get update -o APT::Update::Error-Mode=any; then exit 1; fi
"
on opensuse "
    if zypper --non-interactive refresh --force fury-tanto-t4; then exit 1; fi
"
on arch "
    if pacman -Syy --noconfirm; then exit 1; fi
"
echo "== Refuse another signing key on openSUSE and Arch Linux: passed"
