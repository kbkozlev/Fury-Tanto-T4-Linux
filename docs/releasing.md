# Releasing

## Build the packages

The [Fedora spec](../packaging/fury-tanto-t4.spec), [Debian rules](../debian/rules) and
[Arch recipe](../packaging/arch/PKGBUILD) build the same GUI, CLI, desktop launcher, page for software centers and udev rule. The
[Packages workflow](../.github/workflows/packages.yml) builds, tests and installs
the packages when a version tag is pushed. It can also be started manually from
the Actions tab, which builds the packages without creating a release.

There is no separate package for two distributions, but the workflow tests them:

- Ubuntu 26.04 uses the Debian package.
- openSUSE Tumbleweed uses the Fedora package. Its requirements name the packages of both.

This works because the app uses no private functions of Qt, which change with every Qt
version. [qt-tools](../packaging/qt-tools) takes care of that during the build.

To build locally, install the build dependencies first. The scripts package the
last commit, not uncommitted changes, and write to `dist/`:

```sh
# Fedora 45
sudo dnf install rpm-build 'dnf-command(builddep)'
sudo dnf builddep packaging/fury-tanto-t4.spec
packaging/build-rpm.sh

# Debian 13
sudo apt build-dep ./
packaging/build-deb.sh

# Arch Linux, as a normal user, with the packages named in packaging/arch/PKGBUILD
packaging/build-arch.sh
```

## Release a version

1. Write a short list of the changes users will notice, one per line, and set the
   version everywhere:

   ```sh
   packaging/set-version.sh 1.3.0 <<'EOF'
   Show the battery level over USB.
   Rename profiles in the app.
   EOF
   ```

2. Retake the screenshots in `docs/` if the window changed. Software centers show them
   too, from `master`, so keep their names.
3. Commit, open a pull request and merge it.
4. Push the tag from `master`, such as `v1.3.0`. The workflow creates a draft
   release with the packages and their checksums. Review it and publish it on
   GitHub. That also updates the package repository.

## Package repository

The [Package repository workflow](../.github/workflows/package-repository.yml)
collects the packages of all published releases, signs them and publishes repositories
for APT, DNF, Zypper and pacman on GitHub Pages. Publishing a release starts it. It can also be
run by hand from the Actions tab. Pre-releases and drafts are left out.

The repositories also describe the app for Discover and GNOME Software, so it can
be found there before it is installed. The text and pictures come from the
[metainfo file](../crates/tanto-gui/desktop/io.github.kbkozlev.FuryTantoT4.metainfo.xml).

It needs this setup once:

1. In the repository settings, open **Pages** and set the source to **GitHub
   Actions**.
2. Create a signing key that is used for nothing else:

   ```sh
   (umask 077; export GNUPGHOME=$(mktemp -d)
    gpg --batch --passphrase '' --quick-generate-key "Fury Tanto T4 packages" rsa4096 sign never
    gpg --armor --export-secret-keys > ~/fury-tanto-t4-signing-key.asc)
   ```

3. Under **Secrets and variables → Actions**, add the content of that file as a
   repository secret named `PACKAGE_SIGNING_KEY`.
4. Keep the file in a safe place, such as a password manager, and delete the
   copy. It has no password. Users must add the repository again if the key is
   ever replaced.
5. Run the workflow once by hand.

[build-repository.sh](../packaging/build-repository.sh) builds the same site locally.
