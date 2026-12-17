# Fury Tanto T4 Linux

Configure the **Fury Tanto T4 Wireless** mouse on Linux, over USB, the 2.4 GHz
receiver or Bluetooth. Includes a desktop app and a command-line tool, `tantoctl`.

![Fury Tanto T4 app with a simulated mouse, showing button assignments, a macro, the battery level, DPI stages and polling rate](docs/screenshot.png)

The button action menu, with all settings open:

![Fury Tanto T4 app with the Shortcuts menu and the power, sensor and pointer sections open](docs/screenshot-menus.png)

The macro manager, where macros are built from steps, recorded or pasted as code:

![Macro manager with the eight steps of a macro that copies and switches windows](docs/screenshot-macros.png)

## Features

- Seven DPI stages from 50 to 12,000 DPI, with the mouse's current stage shown live
- Battery level and charging state, over USB, the 2.4 GHz receiver and Bluetooth
- Shows the settings and macros stored in the mouse, over USB and the receiver
- Button assignments: clicks, repeated click, temporary DPI, scrolling, media keys,
  ready-made and custom shortcuts
- Macros that the mouse stores and plays itself
- Polling rate, sleep, hibernation, debounce, angle snapping and jitter control
- Opens the mouse settings of KDE and GNOME for pointer speed and acceleration
- Profiles, with import and export of the Windows app's `.pro` and `.macro` files
- Changes are applied to the mouse as you make them, with undo and redo

The goal is to match Fury's Windows app and then go further where the mouse allows
it. Over Bluetooth the mouse always runs at about 133 Hz, so the polling rate can only
be set over USB or the receiver. See the
[issues](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/issues) for what is planned.

## Install

Packages are available for Fedora 45, Debian 13, Ubuntu 26.04 LTS, openSUSE Tumbleweed
and Arch Linux, on 64-bit Intel and AMD computers. Ubuntu 24.04 LTS is too old. Add the
[package repository](https://kbkozlev.github.io/Fury-Tanto-T4-Linux/) to get new
versions with your normal system updates:

```sh
# Fedora 45
sudo dnf config-manager addrepo --from-repofile=https://kbkozlev.github.io/Fury-Tanto-T4-Linux/fury-tanto-t4.repo
sudo dnf install fury-tanto-t4

# Debian 13 and Ubuntu 26.04
sudo wget -O /etc/apt/sources.list.d/fury-tanto-t4.sources https://kbkozlev.github.io/Fury-Tanto-T4-Linux/fury-tanto-t4.sources
sudo apt update
sudo apt install fury-tanto-t4

# openSUSE Tumbleweed
sudo zypper addrepo https://kbkozlev.github.io/Fury-Tanto-T4-Linux/fury-tanto-t4-opensuse.repo
sudo zypper install fury-tanto-t4
```

On Arch Linux, the repository page has the commands to add the repository and its
signing key.

If an older version is installed already, update it with
`sudo dnf upgrade --refresh fury-tanto-t4`. `dnf reinstall` keeps the old version. On
Debian and Ubuntu, the commands above update it.

`dnf` and `zypper` ask you to accept the signing key the first time. Its
fingerprint is shown on the repository page.

To install one version without the repository, download a package from [GitHub Releases](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/releases/latest).
Then, in the download folder:

```sh
# Fedora 45
sudo dnf install ./fury-tanto-t4-*.x86_64.rpm

# Debian 13 and Ubuntu 26.04
sudo apt install ./fury-tanto-t4_*_amd64.deb

# openSUSE Tumbleweed: the Fedora package, which zypper reports as unsigned
sudo zypper install ./fury-tanto-t4-*.x86_64.rpm

# Arch Linux
sudo pacman -U ./fury-tanto-t4-*-x86_64.pkg.tar.zst
```

Reconnect the mouse or its 2.4 GHz receiver after installation so udev applies
the new access rule. Open **Fury Tanto T4** from the applications menu; do not run
the app with sudo. The packages also install `tantoctl`.

## More

- [User guide](docs/user-guide.md)
- [Troubleshooting](docs/user-guide.md#troubleshooting), and how to report a problem
- [Command line](docs/tantoctl.md): every `tantoctl` command, scripts and the profile format
- [Contributing](CONTRIBUTING.md), including how to build from source
- [Mouse protocol](docs/protocol.md)
- [Releasing](docs/releasing.md)

This is not an official Fury product.

## License

Fury Tanto T4 Linux is free software: you can redistribute it and/or modify it under
the terms of the [GNU General Public License](LICENSE), version 3 or (at your option)
any later version. It comes without any warranty. Versions up to 1.5.0 were published
under the MIT license.
