# User guide

Button assignments and macros are on the left, and the profile selector is in
the top bar. Click a numbered control on the mouse diagram to open its
assignment menu. The right-hand panels hold DPI, polling rate, power, and sensor
controls.

The **ⓘ** button in the top bar shows the version of the app, with links to this
guide and for reporting a problem.

## Buttons and shortcuts

- Button actions are grouped into submenus: Main functions, Scroll wheel, DPI,
  Shortcuts, Media, Browser and Applications. A check mark shows the current
  action and its submenu. A button that a profile leaves unset shows the Main
  action it uses.
- Buttons can send ready-made shortcuts such as **Copy (Ctrl+C)**, or a
  **Custom shortcut** with any of Ctrl, Shift, Alt and Meta plus one key. What a
  shortcut does depends on your desktop. They have not all been tried on a mouse yet.
- At least one button must be set to **Left click**. To move it, assign it to
  another button first.
- Unsupported imported actions are kept in the local profile but cannot be sent to
  the mouse yet. A button set to one stops the whole button block from being
  applied; the other settings still are.

## Macros

- Create macros in the **Macro manager**. Each line is one step: `press` or
  `release`, a key code and the delay after it in milliseconds. `press 0x04 50`
  presses A and waits 50 ms. Key codes are HID usages; `0xf1` to `0xf5` are the
  left, right, middle, back and forward mouse buttons.
- Set a button to **Macro**, then choose the macro and how often it runs: a number
  of times, until any mouse button is pressed, or while you hold the button.
- The mouse stores its own copy and plays it without the app. When you change a
  macro that a button uses, the app sends it again.
- The mouse takes up to 50 steps per macro and delays in steps of 10 ms. It plays
  them about 4% faster than set. Every pressed key must also be released.

## DPI

- Use the checkbox above each DPI slider to include or skip that stage when
  cycling DPI. Disabling a stage keeps its DPI value. If you disable the active
  stage, the first enabled stage takes over. At least one configured stage must
  be enabled to write a DPI configuration to the mouse.
- Press the mouse's DPI button to see the last stage it reported. The light green outline shows that stage; the darker green
  outline shows the field being edited. A notification does not read the DPI
  value or change the local profile's startup stage.
- Editing DPI settings keeps the mouse on the stage it is using. If the app does
  not know that stage yet, the mouse switches to the stage you edit. Loading a
  profile switches to the profile's startup stage.

## Applying changes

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
- Each report replaces a complete block. Unset fields use the built-in Main
  write templates, not retained device values. Writes wait for a matching
  device receipt and pause 500 ms between blocks. A failed transfer or a
  missing receipt stops the queue until you retry. A receipt is not a
  settings readback.
- The app cannot read the settings stored in the mouse.

## Profiles

- **Save profile**, next to the profile selector, writes only a local file.
- The profile menu remembers files opened or saved in the app. It also holds
  **Open / import…** and **Add folder…**. Use **Add folder…** to list existing
  Tanto profiles at once without copying them. The default save directory is `$XDG_DATA_HOME/tanto-t4/profiles`
  (normally `~/.local/share/tanto-t4/profiles`).
- Use the pencil icon to rename a profile. Its file is renamed too and stays in the
  same folder. An existing file is never replaced, and nothing is sent to the mouse.
  The app always shows names with a capital first letter, whatever the file is called.
- Use the trash icon to remove a profile from the list without changing its
  file, or to move the file to the desktop Trash. Opening a hidden profile
  again puts it back in the list. Removing the profile in use asks for
  confirmation and then applies Main. The built-in Main preset cannot be
  removed.
- Open the existing Tanto Linux JSON format or import Windows v1.1 `.pro`
  and `.macro` files. Older profiles with an eighth stage keep stages 1–7.
  If the removed stage was active, the first enabled stage is selected, or
  the selection is cleared if none are enabled.

## Connections

- Wired USB and the **2.4 GHz receiver** use the same report layouts for DPI
  (including angle snapping and jitter), power (including debounce), polling
  and buttons. A receiver that does not advertise the expected power report
  still writes DPI, polling and buttons, using Main's sensor settings.
- **Bluetooth** takes the same DPI, power and button reports, through BlueZ. The
  mouse must be paired and connected. The polling rate
  cannot be changed over Bluetooth: the mouse always sends about 133 updates per
  second there, whatever the setting. That control is turned off; use the cable or
  the receiver for higher rates. The live DPI stage is shown for a connected mouse.
- The app notices by itself when you connect or disconnect the cable, the receiver
  or a paired Bluetooth mouse, and selects the cable first. Changes that were still
  waiting are sent to the new connection only after you choose **Apply now**.
- The **battery level**, and whether the mouse is charging, are shown next to the
  selected mouse on every connection. The mouse reports them every few seconds.
- Fury's specification says that the lift-off distance cannot be adjusted, so
  the app has no setting for it. A value from an imported profile stays in the file but is never sent, and `tantoctl` prints a warning.

## Command line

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
[udev rule](../packaging/71-tanto-t4.rules) under `/etc/udev/rules.d/`, reload
udev's rules, and reconnect the mouse or receiver. The rule grants the active
seat access only to interface `02` of USB devices `1d57:3005` and `1d57:3006`.

## What has been tested on a mouse

- **USB and 2.4 GHz receiver:** 800, 1600 and 3200 DPI, polling at 500 and
  1000 Hz, and the side buttons. Part of this comes from the
  [libratbag driver proposal](https://github.com/libratbag/libratbag/pull/1897).
- **Bluetooth:** DPI, power and button settings, and the live DPI stage.

The remaining checks are [open issues](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/issues?q=is%3Aissue+label%3Atesting).
