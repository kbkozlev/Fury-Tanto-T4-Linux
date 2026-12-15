# Tanto Rust

A Linux userspace driver and Qt 6 workbench for the **Fury Tanto T4 Wireless**.
The regular Linux HID driver still handles pointer input.

![Fury Tanto T4 app in demo mode, showing button assignments, the mouse, DPI stages and polling rate](docs/screenshot.png)

The button action menu, with the power and sensor settings open:

![Fury Tanto T4 app with the Shortcuts menu, Power management and Sensor & debounce sections open](docs/screenshot-menus.png)

| Cargo package | Role |
| --- | --- |
| [tanto-driver](crates/tanto-driver) | Profile model, transport-independent packet encoding, Linux hidraw/BlueZ backend and `tantoctl`. No Qt dependency. |
| [tanto-gui](crates/tanto-gui) | Qt Quick desktop app with a Rust controller. Uses the driver's public API; no USB or Bluetooth implementation of its own. |

## Install

Packages are available for Fedora 45 (x86-64) and Debian 13 (amd64). Add the
[package repository](https://kbkozlev.github.io/Fury-Tanto-T4-Linux/) to get new
versions with your normal system updates:

```sh
# Fedora 45
sudo dnf config-manager addrepo --from-repofile=https://kbkozlev.github.io/Fury-Tanto-T4-Linux/fury-tanto-t4.repo
sudo dnf install fury-tanto-t4

# Debian 13
sudo wget -O /etc/apt/sources.list.d/fury-tanto-t4.sources https://kbkozlev.github.io/Fury-Tanto-T4-Linux/fury-tanto-t4.sources
sudo apt update
sudo apt install fury-tanto-t4
```

On Fedora, `dnf` asks you to accept the signing key the first time. Its
fingerprint is shown on the repository page.

To install one version without the repository, download a package from [GitHub Releases](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/releases/latest).
For v1.2.0:

```sh
# Fedora 45
sudo dnf install ./fury-tanto-t4-1.2.0-1.fc45.x86_64.rpm

# Debian 13
sudo apt install ./fury-tanto-t4_1.2.0_amd64.deb
```

Reconnect the mouse or its 2.4 GHz receiver after installation so udev applies
the new access rule. Open **Fury Tanto T4** from the applications menu; do not run
the app with sudo. The packages also install `tantoctl`.

## Build and run

The driver needs Cargo and Rust 1.85+ and builds independently of the desktop
app. The full desktop build needs Qt 6.5+ (including the Qt Quick Controls
and Layouts QML modules), a C++17 compiler and `qmake` for the CXX-Qt bridge. On
Fedora the relevant packages are `cargo`, `gcc-c++`, `qt6-qtbase-devel`,
`qt6-qtdeclarative-devel`, and the `qt6-qtsvg` runtime for the mouse diagram.
The desktop app uses `kdialog` with the KDE Plasma Qt platform theme for
its file pickers and `gio` (Fedora's `glib2` package) to move files to Trash.
If another Qt version is first on PATH, set
`QMAKE=/path/to/qt6/bin/qmake`.

```sh
cargo build --locked -p tanto-driver
cargo test --locked -p tanto-driver
cargo run --locked -p tanto-driver --bin tantoctl -- info

cargo build --locked -p tanto-gui
cargo run --locked -p tanto-gui -- --mock
cargo run --locked -p tanto-gui
```

For GUI work with the Linux hardware backend compiled out, run
`cargo run --locked -p tanto-gui --no-default-features -- --mock`. For protocol
and profile work without Qt or Linux hardware code, run
`cargo test --locked -p tanto-driver --no-default-features`.

To test that the QML workbench loads on a headless machine:

```sh
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
  cargo run --locked -p tanto-gui -- --smoke-test
```

For desktop integration, install the [launcher](crates/tanto-gui/desktop/io.github.kbkozlev.FuryTantoT4.desktop)
in your XDG data directory under `applications/`, and the [icon](crates/tanto-gui/assets/io.github.kbkozlev.FuryTantoT4.svg)
under `icons/hicolor/scalable/apps/`. The launcher uses `tanto-gui` on your
PATH; set its `Exec` to the release binary's absolute path for a local build.

### Packages

The [Fedora spec](packaging/fury-tanto-t4.spec) and [Debian rules](debian/rules)
build the same GUI, CLI, desktop launcher, and udev rule. The
[Packages workflow](.github/workflows/packages.yml) builds, tests and installs
both packages when a version tag is pushed. It can also be started manually from
the Actions tab, which builds the packages without creating a release.

To build locally, install the build dependencies first. Both scripts package the
last commit, not uncommitted changes, and write to `dist/`:

```sh
# Fedora 45
sudo dnf install rpm-build 'dnf-command(builddep)'
sudo dnf builddep packaging/fury-tanto-t4.spec
packaging/build-rpm.sh

# Debian 13
sudo apt build-dep ./
packaging/build-deb.sh
```

To release a version:

1. Set the new version in `Cargo.toml`, `Cargo.lock` (run `cargo check`), the
   spec and `debian/changelog`, and update the install commands above.
2. Run `packaging/check-version.sh`, then commit and merge to `master`.
3. Push a matching tag, such as `v1.2.0`. The workflow creates a draft release
   with both packages and their checksums. Review it and publish it on GitHub.

### Package repository

The [Package repository workflow](.github/workflows/package-repository.yml)
collects the packages of all published releases, signs them and publishes APT and
DNF repositories on GitHub Pages. Publishing a release starts it. It can also be
run by hand from the Actions tab. Pre-releases and drafts are left out.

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

[build-repository.sh](packaging/build-repository.sh) builds the same site locally.

## Manage a mouse

Button assignments and macros are on the left, and the profile selector is in
the top bar. Click a numbered control on the mouse diagram to open its
assignment menu. The right-hand panels hold DPI, polling rate, power, and sensor
controls.

- Button actions are grouped into submenus: Main functions, Scroll wheel, DPI,
  Shortcuts, Media, Browser and Applications. A check mark shows the current
  action and its submenu. A button that a profile leaves unset shows the Main
  action it uses.
- Buttons can send ready-made shortcuts such as **Copy (Ctrl+C)**, or a
  **Custom shortcut** with any of Ctrl, Shift, Alt and Meta plus one key. What a
  shortcut does depends on your desktop. The packets come from the Windows app
  and have not been verified on physical hardware yet.
- At least one button must be set to **Left click**. To move it, assign it to
  another button first.
- Use the checkbox above each DPI slider to include or skip that stage when
  cycling DPI. Disabling a stage keeps its DPI value. If you disable the active
  stage, the first enabled stage takes over. At least one configured stage must
  be enabled to write a DPI configuration to the mouse.
- Press the mouse's DPI button to see the last stage reported by the selected
  USB device. The light green outline shows that stage; the darker green
  outline shows the field being edited. A notification does not read the DPI
  value or change the local profile's startup stage.
- Editing DPI settings keeps the mouse on the stage it is using. If the app does
  not know that stage yet, the mouse switches to the stage you edit. Loading a
  profile switches to the profile's startup stage.
- Every change is applied to the mouse automatically after a short pause, and
  only the edited settings block is sent. Slider drags are grouped into a
  single write, and typed values are applied when the field is committed.
- Loading a profile, including the built-in **Main**, applies all of its
  settings and shows a message with the result. Choose the current profile
  again to reapply it. Nothing is written when the app starts, so the mouse
  keeps its settings until you edit something or choose a profile.
- If no writable mouse is connected or a transfer fails, the footer shows
  **Not applied to mouse**. Use **Apply now**, or make another edit, to send
  the waiting settings.
- **Save profile**, next to the profile selector, writes only a local file.
- The profile menu remembers files opened or saved in the app. It also holds
  **Open / import…** and **Add folder…**. Use **Add folder…** to list existing
  Tanto profiles at once without copying them. The default save directory is `$XDG_DATA_HOME/tanto-t4/profiles`
  (normally `~/.local/share/tanto-t4/profiles`).
- Use the trash icon to remove a profile from the list without changing its
  file, or to move the file to the desktop Trash. Opening a hidden profile
  again puts it back in the list. Removing the profile in use asks for
  confirmation and then applies Main. The built-in Main preset cannot be
  removed.
- Open the existing Tanto Linux JSON format or import Windows v1.1 `.pro`
  and `.macro` files. Older profiles with an eighth stage keep stages 1–7.
  If the removed stage was active, the first enabled stage is selected, or
  the selection is cleared if none are enabled.
- Macros and unsupported imported actions are kept in the
  local profile but cannot be sent to the mouse. The app does not play macros
  on the computer either. A button set to a macro or an unsupported action
  stops the whole button block from being applied; the other settings still
  are.
- The mouse has no adjustable lift-off distance. A value from an imported
  profile stays in the file but is never sent, and `tantoctl` prints a warning.
- Wired USB and the **2.4 GHz receiver** use the same report layouts for DPI
  (including angle snapping and jitter), power (including debounce), polling
  and buttons. A receiver that does not advertise the expected power report
  still writes DPI, polling and buttons, using Main's sensor settings.
- Each report replaces a complete block. Unset fields use the built-in Main
  write templates, not retained device values. Writes wait for a matching
  device receipt and pause 500 ms between blocks. A failed transfer or a
  missing receipt stops the queue until you retry. A receipt is not a
  settings readback.
- **Bluetooth** takes the same DPI, power and button reports, through BlueZ. The
  mouse must be paired and connected. The polling rate cannot be changed over
  Bluetooth, so that control is turned off; use the cable or the receiver. The
  live DPI stage and the battery level are shown for a connected mouse.
- There is no stored-settings readback in any mode.

For scripting, run `tantoctl --help` or use dry-run commands without hardware:

```sh
tantoctl profile main main.json
tantoctl profile preview main.json
tantoctl profile import windows.pro imported.json
tantoctl polling 500 --dry-run
```

Use the configuration node printed by `tantoctl info` for an explicit hardware
operation. The profile preview shows the complete four-report layout; a
limited receiver uses the subset described above:

```sh
tantoctl watch-dpi --device /dev/hidrawN 30
tantoctl polling 500 --device /dev/hidrawN --apply
tantoctl profile apply main.json --device /dev/hidrawN --apply
```

For a mouse connected over Bluetooth, use `--device bluetooth` instead of a node.

The DPI watcher listens for a stage number, not a stored DPI value. The event
format was confirmed on wired USB; the receiver listener recognizes the same
format if the receiver emits it. If you built from source and cannot open a
configuration node, install the
[udev rule](packaging/71-tanto-t4.rules) under `/etc/udev/rules.d/`, reload
udev's rules, and reconnect the mouse or receiver. The rule grants the active
seat access only to interface `02` of USB devices `1d57:3005` and `1d57:3006`.

## Verification

The Rust reports were compared offline against the existing Python encoder.
The protocol tests distinguish Feature Report acceptance from readback or a
measured settings change. Earlier hardware evidence supports wired polling,
wired button remapping and active-stage notifications. The
[libratbag driver proposal](https://github.com/libratbag/libratbag/pull/1897)
reports hardware testing of DPI, polling and button writes on wired and 2.4 GHz
USB. The complete receiver write is based on the matching HID report sizes
and Fury's Windows app using the same settings buffers for both modes.
Power, debounce, and sensor changes over the receiver have not been verified
on physical hardware in the Rust driver.

Over Bluetooth, DPI, power and button changes were tried on a physical mouse with
the desktop app and worked. Live DPI stage messages were received too.
