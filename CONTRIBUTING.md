# Contributing

## Goal

This project should do everything Fury's Windows app does, and then more. Reaching
the same functions comes first. After that, new functions for Linux are welcome
wherever the mouse allows them.

That the Windows app does not do something is not a reason to leave it out. Only a
limit of the mouse is, and it should be tested on one.

## Work on an issue

1. Pick an [issue](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/issues), or open
   one first for something new. `needs-mouse` and `needs-windows` show what else
   you need.
2. Work on a branch and add a test for every new feature. The [test guide](tests/README.md)
   explains where it goes.
3. Open a pull request with `Closes #number` in its description. **All tests** must
   pass before it can be merged.

Contributions are published under the license of the project, the GNU General Public
License, version 3 or later.

Before sending anything new to the mouse, read the [protocol notes](docs/protocol.md).
A test compares their tables and examples with the driver, so change both together.

## Code

| Folder | Content |
| --- | --- |
| [crates/tanto-driver](crates/tanto-driver) | Profiles, packet encoding, USB and Bluetooth access, and `tantoctl`. Does not use Qt. |
| [crates/tanto-gui](crates/tanto-gui) | The Qt Quick app with a Rust controller. Reaches the mouse only through the driver. |
| [packaging](packaging), [debian](debian) | Packages for all distributions, see [Releasing](docs/releasing.md) |
| [tests](tests) | Window and package tests |

## Build and run

The driver needs Cargo and Rust 1.85+ and builds independently of the desktop
app. The full desktop build needs Qt 6.5+ (including the Qt Quick Controls
and Layouts QML modules), a C++17 compiler and `qmake` for the CXX-Qt bridge. On
Fedora the relevant packages are `cargo`, `gcc-c++`, `qt6-qtbase-devel`,
`qt6-qtdeclarative-devel`, and the `qt6-qtsvg` runtime for the mouse diagram.
The desktop app uses the XDG desktop portal for its file dialogs, so it shows the one
of your desktop, and `gio` (Fedora's `glib2` package) to move files to Trash.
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
