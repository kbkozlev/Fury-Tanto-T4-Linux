# Tanto Rust

A Linux userspace driver and Qt 6 workbench for the **Fury Tanto T4 Wireless**.
The regular Linux HID driver still handles pointer input.

| Cargo package | Role |
| --- | --- |
| [tanto-driver](crates/tanto-driver) | Profile model, transport-independent packet encoding, Linux hidraw/BlueZ backend and `tantoctl`. No Qt dependency. |
| [tanto-gui](crates/tanto-gui) | Qt Quick desktop app with a Rust controller. Uses the driver's public API; no USB or Bluetooth implementation of its own. |

## Build and run

The driver needs Cargo and Rust 1.85+ and builds independently of the desktop
app. The full desktop build needs Qt 6.5+ (including the Qt Quick Controls and
Dialogs QML modules), a C++17 compiler and `qmake` for the CXX-Qt bridge. On
Fedora the relevant packages are `cargo`, `gcc-c++`, `qt6-qtbase-devel`, and
`qt6-qtdeclarative-devel`. If another Qt version is first on PATH, set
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

## Manage a mouse

- Edit eight DPI stages, polling, button assignments, sleep, hibernation,
  debounce, jitter control and angle snapping. **Save profile** writes only a
  local file. **Reset to Main** changes only the editor.
- Open the existing Tanto Linux JSON format or import Windows v1.1 `.pro`
  and `.macro` files. Macros, lift-off distance and unsupported imported
  actions can be kept in the local profile but cannot be sent to the mouse.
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

The DPI watcher listens for a stage number, not a stored DPI value. If your
desktop session cannot open the wired node, grant local access through a udev
rule scoped to USB `1d57:3005`, interface `02`. For example, on a desktop using
systemd-logind:

```udev
ACTION=="add", SUBSYSTEM=="hidraw", ENV{ID_USB_INTERFACE_NUM}=="02", ENV{ID_VENDOR_ID}=="1d57", ENV{ID_MODEL_ID}=="3005", TAG+="uaccess"
```

Place the rule before the system's seat ACL rule (for example
`/etc/udev/rules.d/71-tanto-t4.rules`), reload rules and reconnect. If those
properties are not populated on your distribution, inspect them with
`udevadm info --query=property --name=/dev/hidrawN` before adapting the rule.
The GUI is not intended to run as root.

## Verification

The Rust reports were compared offline against the existing Python encoder.
The protocol tests distinguish Feature Report acceptance from readback or a
measured settings change. Earlier hardware evidence supports wired polling,
wired button remapping and active-stage notifications. This Rust port does
not add new physical hardware confirmation.
