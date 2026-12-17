Name:           fury-tanto-t4
Version:        1.8.0
Release:        1%{?dist}
Summary:        Linux configuration utility for the Fury Tanto T4 Wireless mouse
License:        GPL-3.0-or-later
URL:            https://github.com/kbkozlev/Fury-Tanto-T4-Linux
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz#/Fury-Tanto-T4-Linux-%{version}.tar.gz

BuildRequires:  cargo >= 1.85
BuildRequires:  rust >= 1.85
BuildRequires:  gcc-c++
BuildRequires:  qt6-qtbase-devel >= 6.5
BuildRequires:  qt6-qtdeclarative-devel >= 6.5
BuildRequires:  qt6-qtsvg
BuildRequires:  desktop-file-utils
BuildRequires:  appstream
# The package is for Fedora and openSUSE, which name some packages differently.
Requires:       (qt6-qtdeclarative or qt6-declarative-imports)
Requires:       (qt6-qtsvg or libQt6Svg6)
Recommends:     (qt6-qtwayland or qt6-wayland)
Requires:       /usr/bin/gio
Requires:       xdg-desktop-portal
# Shows the dialogs on desktops without a portal of their own.
Recommends:     xdg-desktop-portal-gtk
Requires:       (systemd-udev or udev)

%description
Qt 6 workbench and command-line utility for profiles, DPI, polling, button
assignments, and power settings on the Fury Tanto T4 Wireless. Full profile
writes are available over wired USB and 2.4 GHz receivers with the matching
report layout. Bluetooth supports all settings except the polling rate.

%prep
%autosetup -n Fury-Tanto-T4-Linux-%{version}

%build
export QMAKE="$PWD/packaging/qt-tools/qmake"
cargo build --locked --release --workspace

%install
packaging/install-files.sh target/release %{buildroot}

%check
export QMAKE="$PWD/packaging/qt-tools/qmake"
cargo test --locked --workspace
desktop-file-validate %{buildroot}%{_datadir}/applications/io.github.kbkozlev.FuryTantoT4.desktop
appstreamcli validate --no-net %{buildroot}%{_metainfodir}/io.github.kbkozlev.FuryTantoT4.metainfo.xml
QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software XDG_DATA_HOME="$PWD/target/smoke-data" \
    %{buildroot}%{_bindir}/tanto-gui --smoke-test

%posttrans
udevadm control --reload-rules >/dev/null 2>&1 || :

%postun
if [ "$1" -eq 0 ]; then
    udevadm control --reload-rules >/dev/null 2>&1 || :
fi

%files
%license LICENSE
%doc README.md docs/user-guide.md docs/tantoctl.md
%{_bindir}/tanto-gui
%{_bindir}/tantoctl
%{_mandir}/man1/tantoctl.1*
%{_datadir}/applications/io.github.kbkozlev.FuryTantoT4.desktop
%{_metainfodir}/io.github.kbkozlev.FuryTantoT4.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/io.github.kbkozlev.FuryTantoT4.svg
%{_prefix}/lib/udev/rules.d/71-tanto-t4.rules

%changelog
* Thu Dec 17 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.8.0-1
- Packages for Ubuntu 26.04 LTS, openSUSE Tumbleweed and Arch Linux.
- Show the app in software centers before it is installed, once the package repository is added.
- Keep the file dialog in front of the app.
- Do not list a file exported for Windows as a second profile.
- Do not hold back updates of Qt on Fedora.

* Thu Dec 17 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.7.0-1
- Undo and redo changes, with buttons or Ctrl+Z and Ctrl+Shift+Z.
- Save with Ctrl+S and open a profile with Ctrl+O.
- Ask before the first change over Bluetooth, where the settings of the mouse cannot be read.
- Say when there is no access to the mouse, and how to get it.
- Use the file dialogs of the desktop instead of those of KDE.
- Suggest the name of the profile or macro when exporting it.
- Keep the window still when messages and the battery level appear.
- Explain wrong numbers and files in tantoctl, and do not crash when its output is cut off.
- Simpler user guide with troubleshooting, a guide and a manual page for tantoctl, and complete protocol notes.
- Describe the app in software centers.

* Thu Dec 17 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.6.0-1
- Show the settings and macros stored in the mouse, over USB and the receiver.
- Warn that settings cannot be read over Bluetooth.
- Save settings reliably while the mouse is moving.
- Export profiles as files for the Windows app.
- Open the mouse settings of KDE and GNOME from the app.
- Make all messages short.
- Change the license to the GNU GPL, version 3 or later.

* Thu Dec 17 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.5.0-1
- Add repeated click, which sends left clicks while a button is held.
- Add temporary DPI, which changes the pointer speed while a button is held.
- Export macros as files for the Windows app.
- Fix macro names and the polling rate when importing files of the Windows app.

* Wed Dec 16 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.4.0-1
- Fix the DPI button, which ignored the action chosen for it.
- Switch the DPI stage in the app when no button does it, or with tantoctl.
- Say when the mouse is asleep, send the settings when it wakes up and confirm them.
- Open the run dialog with Alt+F2, which works on Linux desktops.
- Explain the hibernation time in its tooltip.

* Wed Dec 16 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.3.0-1
- Play macros from the mouse on all three connections.
- Create macros as a list of steps, by recording them or as code.
- Show the battery level and whether the mouse is charging.
- Notice when the cable, receiver or Bluetooth connection changes.
- Rename profiles in the app.
- Show the app version in an About window.
- Send settings again when the mouse does not confirm them.

* Tue Dec 15 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.2.0-1
- Configure DPI, power and buttons over Bluetooth.
- Apply changes and loaded profiles to the mouse automatically.
- Add keyboard shortcuts for buttons and group the button actions.
- Always keep a left click on one of the buttons.
- Keep the mouse on its current DPI stage when DPI settings change.
- Remove the lift-off distance control, which the mouse does not support.

* Fri Dec 11 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.1.0-1
- Redesign the workbench and add 2.4 GHz receiver configuration.

* Fri Dec 11 2026 Tanto Linux contributors <4295152+kbkozlev@users.noreply.github.com> - 1.0.0-1
- First packaged release.
