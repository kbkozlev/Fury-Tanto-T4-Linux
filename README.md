# Tanto Rust

A Linux userspace driver and Qt 6 workbench for the **Fury Tanto T4 Wireless**.
The regular Linux HID driver still handles pointer input.

| Cargo package | Role |
| --- | --- |
| [tanto-driver](crates/tanto-driver) | Profile model, transport-independent packet encoding, Linux hidraw/BlueZ backend and `tantoctl`. No Qt dependency. |
| [tanto-gui](crates/tanto-gui) | Qt Quick desktop app with a Rust controller. Uses the driver's public API; no USB or Bluetooth implementation of its own. |

## Install a release

Download a package from [GitHub Releases](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/releases/latest).
The v1.0.0 builds target Fedora 45 (x86-64) and Debian 13 (amd64):

```sh
# Fedora 45
sudo dnf install ./fury-tanto-t4-1.0.0-1.fc45.x86_64.rpm

# Debian 13
sudo apt install ./fury-tanto-t4_1.0.0_amd64.deb
```

Reconnect the mouse by cable after installation so udev applies the new
access rule. Open **Fury Tanto T4** from the applications menu; do not run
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

The [Fedora spec](packaging/fury-tanto-t4.spec) and [Debian rules](debian/rules)
build the same GUI, CLI, desktop launcher, and udev rule. For Debian 13,
install the build dependencies in [debian/control](debian/control) and run
`dpkg-buildpackage -us -uc -b` in the repository. For Fedora, place the
release source archive (named `Fury-Tanto-T4-Linux-1.0.0.tar.gz`) in
`rpmbuild/SOURCES` under your home directory and run
`rpmbuild -bb packaging/fury-tanto-t4.spec` with the spec's build dependencies.

## Manage a mouse

Button assignments, macros, and profiles are on the left. Click a numbered
control on the mouse diagram to open its assignment menu. The right-hand
panels hold DPI sliders, polling rate, power, and sensor controls.

- Edit seven DPI stages, polling, button assignments, sleep, hibernation,
  debounce, jitter control and angle snapping. **Save profile** writes only a
  local file. Selecting the built-in **Main** profile changes only the editor.
- The **Profiles** list remembers files opened or saved in the app. Use
  **Add folder…** to list existing Tanto profiles at once without copying
  them. The default save directory is `$XDG_DATA_HOME/tanto-t4/profiles`
  (normally `~/.local/share/tanto-t4/profiles`).
- Use the trash icon to remove a profile from the list without changing its
  file, or to move the file to the desktop Trash. Opening a hidden profile
  again puts it back in the list. The built-in Main preset cannot be removed.
- Open the existing Tanto Linux JSON format or import Windows v1.1 `.pro`
  and `.macro` files. Older profiles with an eighth stage keep stages 1–7.
  If the removed stage was active, the first enabled stage is selected, or
  the selection is cleared if none are enabled. Macros, lift-off distance
  and unsupported imported actions can be kept in the local profile but
  cannot be sent to the mouse.
  To apply an imported profile, clear the local-only settings or replace
  unsupported assignments.
- **Save to mouse** requires a matching wired USB interface and an explicit
  confirmation. It writes DPI, power, polling and buttons in that order. Unset
  fields use the built-in Main write templates, not retained device values.
  A failed transfer stops the operation and can leave a partial update.
- The receiver and paired Bluetooth devices are shown for discovery only.
  Bluetooth battery is shown only when BlueZ supplies it for a connected mouse.
  BlueZ discovery uses `busctl` when available. There is no stored-settings
  readback in any mode.

For scripting, run `tantoctl --help` or use dry-run commands without hardware:

```sh
tantoctl profile main main.json
tantoctl profile preview main.json
tantoctl profile import windows.pro imported.json
tantoctl polling 500 --dry-run
```

Use the configuration node printed by `tantoctl info` for an explicit hardware
operation:

```sh
tantoctl watch-dpi --device /dev/hidrawN 30
tantoctl polling 500 --device /dev/hidrawN --apply
tantoctl profile apply main.json --device /dev/hidrawN --apply
```

The DPI watcher listens for a stage number, not a stored DPI value. If you
built from source and cannot open the wired node, install the
[udev rule](packaging/71-tanto-t4.rules) under `/etc/udev/rules.d/`, reload
udev's rules, and reconnect the mouse. The rule grants the active seat
access to USB `1d57:3005` interface `02` only. It does not grant access
to the receiver or the other mouse interfaces.

## Verification

The Rust reports were compared offline against the existing Python encoder.
The protocol tests distinguish Feature Report acceptance from readback or a
measured settings change. Earlier hardware evidence supports wired polling,
wired button remapping and active-stage notifications. This Rust port does
not add new physical hardware confirmation.
