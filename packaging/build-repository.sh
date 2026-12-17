#!/bin/sh
# Build signed package repositories for APT, DNF, Zypper and pacman from finished packages.
#
#   packaging/build-repository.sh PACKAGES_DIR SITE_DIR BASE_URL
#
# Run on Debian 13 with appstream-compose, apt-utils, createrepo-c, gnupg,
# libarchive-tools, librsvg2-common, makepkg, pacman-package-manager, rpm and zstd
# installed, and with exactly one secret key in the GnuPG keyring. SITE_DIR must not
# exist yet. Needs the internet for the screenshots.
set -eu

if [ $# -ne 3 ]; then
    sed -n '2,9s/^# \{0,1\}//p' "$0" >&2
    exit 2
fi
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
packages=$(CDPATH='' cd -- "$1" && pwd)
url=${3%/}
name=fury-tanto-t4
suite=trixie

keys=$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "sec" { want = 1 } $1 == "fpr" && want { print $10; want = 0 }')
if [ "$(printf '%s\n' "$keys" | grep -c .)" -ne 1 ]; then
    echo "Expected exactly one secret key in the GnuPG keyring." >&2
    exit 1
fi
key=$keys

mkdir "$2"
site=$(CDPATH='' cd -- "$2" && pwd)
gpg --batch --armor --export "$key" > "$site/$name.asc"

# What software centers show about the app before it is installed. The result needs the
# names of the package and of this repository.
app_id=io.github.kbkozlev.FuryTantoT4
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
share=$work/tree/usr/share
install -Dm644 -t "$share/metainfo" "$root/crates/tanto-gui/desktop/$app_id.metainfo.xml"
install -Dm644 -t "$share/applications" "$root/crates/tanto-gui/desktop/$app_id.desktop"
install -Dm644 -t "$share/icons/hicolor/scalable/apps" "$root/crates/tanto-gui/assets/$app_id.svg"
appstreamcli compose --origin="$name" --print-report=full \
    --result-root="$work" --data-dir="$work/data" --icons-dir="$work/icons" \
    --media-dir="$site/media" --media-baseurl="$url/media" "$work/tree"
gzip -dc "$work/data/$name.xml.gz" |
    sed -e "s|<components |&origin=\"$name\" |" -e "s|</id>|&<pkgname>$name</pkgname>|" \
    > "$work/appstream.xml"
grep -q "<pkgname>$name</pkgname>" "$work/appstream.xml"

# APT. Debian and Ubuntu share the package, so both use the same suite.
pool=deb/pool/main
index=deb/dists/$suite/main/binary-amd64
dep11=$site/deb/dists/$suite/main/dep11
mkdir -p "$site/$pool" "$site/$index" "$dep11"
cp "$packages"/"$name"_*_amd64.deb "$site/$pool/"
appstreamcli convert "$work/appstream.xml" "$dep11/Components-amd64.yml"
for size in "$work"/icons/*; do
    tar -cf "$dep11/icons-${size##*/}.tar" -C "$size" .
done
gzip -9nk "$dep11"/*
(
    cd "$site/deb"
    apt-ftparchive packages pool > "dists/$suite/main/binary-amd64/Packages"
    gzip -9nk "dists/$suite/main/binary-amd64/Packages"
    cd "dists/$suite"
    # Write outside the tree first, so that Release does not list itself.
    release=$(mktemp)
    apt-ftparchive \
        -o "APT::FTPArchive::Release::Origin=$name" \
        -o "APT::FTPArchive::Release::Label=Fury Tanto T4" \
        -o "APT::FTPArchive::Release::Suite=$suite" \
        -o "APT::FTPArchive::Release::Codename=$suite" \
        -o "APT::FTPArchive::Release::Architectures=amd64" \
        -o "APT::FTPArchive::Release::Components=main" \
        release . > "$release"
    install -m 644 "$release" Release
    rm "$release"
    gpg --batch --local-user "$key" --clearsign -o InRelease Release
    gpg --batch --local-user "$key" --armor --detach-sign -o Release.gpg Release
)
{
    cat <<EOF
Types: deb
URIs: $url/deb
Suites: $suite
Components: main
Architectures: amd64
Signed-By:
EOF
    # An embedded key needs a leading space, and a dot on empty lines.
    sed 's/^$/./; s/^/ /' "$site/$name.asc"
} > "$site/$name.sources"

# DNF: one repository for each Fedora release found in the package names.
for package in "$packages"/"$name"-*.x86_64.rpm; do
    file=${package##*/}
    fedora=$(printf '%s\n' "$file" | sed -n 's/.*\.fc\([0-9][0-9]*\)\.x86_64\.rpm$/\1/p')
    if [ -z "$fedora" ]; then
        echo "Cannot read the Fedora release from $file." >&2
        exit 1
    fi
    mkdir -p "$site/rpm/fedora/$fedora/x86_64"
    cp "$package" "$site/rpm/fedora/$fedora/x86_64/"
done
# openSUSE uses the package of the newest Fedora release.
newest=$(cd "$packages" && printf '%s\n' "$name"-*.x86_64.rpm | sort -V | tail -n 1)
mkdir -p "$site/rpm/opensuse/tumbleweed/x86_64"
cp "$packages/$newest" "$site/rpm/opensuse/tumbleweed/x86_64/"
tar -cf "$work/icons.tar" -C "$work/icons" .
for repository in "$site"/rpm/fedora/*/x86_64 "$site"/rpm/opensuse/tumbleweed/x86_64; do
    rpmsign --define "_gpg_name $key" --addsign "$repository"/*.rpm
    createrepo_c --quiet "$repository"
    modifyrepo_c --mdtype=appstream "$work/appstream.xml" "$repository/repodata"
    modifyrepo_c --mdtype=appstream-icons "$work/icons.tar" "$repository/repodata"
    gpg --batch --local-user "$key" --armor --detach-sign "$repository/repodata/repomd.xml"
done
# skip_if_unavailable: a new Fedora release has no packages here at first.
cat > "$site/$name.repo" <<EOF
[$name]
name=Fury Tanto T4
baseurl=$url/rpm/fedora/\$releasever/\$basearch
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=$url/$name.asc
skip_if_unavailable=1
EOF
cat > "$site/$name-opensuse.repo" <<EOF
[$name]
name=Fury Tanto T4
baseurl=$url/rpm/opensuse/tumbleweed/x86_64
enabled=1
autorefresh=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=$url/$name.asc
EOF

# pacman. Versions up to 1.7.0 have no Arch package.
arch=$site/arch/x86_64
mkdir -p "$arch"
for package in "$packages"/"$name"-*-x86_64.pkg.tar.zst; do
    [ -e "$package" ] || continue
    cp "$package" "$arch/"
    package=$arch/${package##*/}
    gpg --batch --local-user "$key" --detach-sign "$package"
    repo-add --quiet --sign --key "$key" "$arch/$name.db.tar.gz" "$package"
done

fingerprint=$(printf '%s' "$key" | sed 's/..../& /g; s/ $//')
cat > "$site/index.html" <<EOF
<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>Fury Tanto T4 packages</title>
<style>
body { max-width: 46rem; margin: 2rem auto; padding: 0 1rem; font: 1rem/1.5 sans-serif; color-scheme: light dark }
pre { overflow-x: auto; padding: .75rem; border: 1px solid #8888 }
</style>
<h1>Fury Tanto T4 packages</h1>
<p>Package repository for <a href="https://github.com/kbkozlev/Fury-Tanto-T4-Linux">Fury Tanto T4 Linux</a>.</p>
<h2>Fedora</h2>
<pre>sudo dnf config-manager addrepo --from-repofile=$url/$name.repo
sudo dnf install $name</pre>
<h2>Debian 13 and Ubuntu 26.04</h2>
<pre>sudo wget -O /etc/apt/sources.list.d/$name.sources $url/$name.sources
sudo apt update
sudo apt install $name</pre>
<h2>openSUSE Tumbleweed</h2>
<pre>sudo zypper addrepo $url/$name-opensuse.repo
sudo zypper install $name</pre>
<h2>Arch Linux</h2>
<pre>curl -O $url/$name.asc
sudo pacman-key --add $name.asc
sudo pacman-key --lsign-key $key
printf '\n[$name]\nServer = $url/arch/\$arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu $name</pre>
<p>Signing key fingerprint: <code>$fingerprint</code></p>
</html>
EOF

printf 'Repository ready in %s\n' "$site"
