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
- **Repeated click** sends left clicks for as long as you hold the button, about 13
  per second.
- **Temporary DPI**, under DPI, changes the pointer speed while you hold the button,
  for example to aim slowly. Choose 50 to 10,000 DPI with the slider or the field
  below the button. Profiles from the Windows app use 150 DPI.
- At least one button must be set to **Left click**. To move it, assign it to
  another button first.
- Unsupported imported actions are kept in the local profile but cannot be sent to
  the mouse yet. A button set to one stops the whole button block from being
  applied; the other settings still are.

## Macros

- Create macros in the **Macro manager**, in three ways that you can switch between
  at any time:
  - **Steps** is a list. Choose a key or a click and add it, then change, move or
    delete single steps. For Shift+A, move the press of Shift above A.
  - **Record** listens while you press keys, and while you click in its area. Delays
    are kept as recorded, set to one value, or raised to a minimum. When you stop,
    the recording replaces the current steps, and you can change them.
    Only the app's own window is recorded: programs cannot read keys from other
    windows on Wayland. Shortcuts that your desktop uses itself are not recorded.
  - **Code** shows the same macro as text, to type, paste or copy. See
    [Macro code](#macro-code).
- Set a button to **Macro**, then choose the macro and how often it runs: a number
  of times, until any mouse button is pressed, or while you hold the button.
- The mouse stores its own copy and plays it without the app. When you change a
  macro that a button uses, the app sends it again.
- A macro has up to 46 steps, with delays in steps of 10 ms. Several very long
  delays can make it too long for the mouse; the macro manager says so. The mouse
  plays macros about 4% faster than set. Every pressed key must also be released.
- **Export .macro…** saves the selected macro as a file for the Windows app, and
  **Import .macro…** opens one. The Windows app shows at most 20 characters of the
  name. How often a macro runs belongs to the button, so it is not part of the file.

### Macro code

Use this format to write a macro with a script or an AI assistant, and paste the
result. Each line is one step with three parts, separated by spaces:

```text
press 0xE1 30
press 0x04 50
release 0x04 50
release 0xE1 30
```

This types a capital A. The parts are:

1. `press` or `release`.
2. The key as a hex code that starts with `0x`.
3. The time to wait after this step in milliseconds, 0–65535.

Comments and other text are not allowed. Empty lines are ignored. Key codes are HID
usages, named after the US keyboard layout:

| Keys | Codes |
| --- | --- |
| A–Z | `0x04`–`0x1D` |
| 1–9, 0 | `0x1E`–`0x26`, `0x27` |
| Enter, Esc, Backspace, Tab, Space | `0x28`, `0x29`, `0x2A`, `0x2B`, `0x2C` |
| `-` `=` `[` `]` `\` | `0x2D`, `0x2E`, `0x2F`, `0x30`, `0x31` |
| `;` `'` `` ` `` `,` `.` `/` | `0x33`, `0x34`, `0x35`, `0x36`, `0x37`, `0x38` |
| Caps Lock, F1–F12 | `0x39`, `0x3A`–`0x45` |
| Print Screen, Scroll Lock, Pause | `0x46`, `0x47`, `0x48` |
| Insert, Home, Page Up, Delete, End, Page Down | `0x49`–`0x4E` |
| Right, Left, Down, Up | `0x4F`, `0x50`, `0x51`, `0x52` |
| Num Lock; keypad `/` `*` `-` `+` Enter | `0x53`; `0x54`–`0x58` |
| Keypad 1–9, 0, `.` | `0x59`–`0x61`, `0x62`, `0x63` |
| Menu, F13–F24 | `0x65`, `0x68`–`0x73` |
| Left Ctrl, Shift, Alt, Meta | `0xE0`, `0xE1`, `0xE2`, `0xE3` |
| Right Ctrl, Shift, Alt, Meta | `0xE4`, `0xE5`, `0xE6`, `0xE7` |
| Left, right, middle click | `0xF1`, `0xF2`, `0xF3` |
| Mouse back, forward | `0xF4`, `0xF5` |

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
- If no mouse button is set to Cycle, Increase or Decrease DPI, each stage has an
  **Apply** button that switches the mouse to it. This does not change the profile.

## Applying changes

- Every change is applied to the mouse automatically after a short pause, and
  only the edited settings block is sent. Slider drags are grouped into a
  single write, and typed values are applied when the field is committed.
- Loading a profile, including the built-in **Main**, applies all of its
  settings and shows a message with the result. Choose the current profile
  again to reapply it. No settings are written when the app starts, so the mouse
  keeps its settings until you edit something or choose a profile.
- If no writable mouse is connected or a transfer fails, the footer shows
  **Not applied**. Use **Apply now**, or make another edit, to send
  the waiting settings.
- Each report replaces a complete block. Unset fields use the built-in Main
  write templates, not retained device values. Writes wait for a matching
  device receipt and pause 500 ms between blocks. The receiver
  sometimes loses a report or its receipt. The app then reads the block back, and
  sends it again if it is not stored, up to five times in all. After that, or when a transfer fails, the queue stops until you
  retry. Over the cable and the receiver, each block is also read back from the mouse
  and compared. If it differs, it is sent again. Over Bluetooth,
  the app relies on the receipt alone.
- A mouse that has not been used for the sleep time and the hibernation time
  together turns its radio off. Over the receiver the app then says that the mouse
  is not answering. Over Bluetooth the mouse disconnects. Move it to wake it, and
  the app sends the waiting settings by itself. Over the cable it stays awake.
- Over the cable and the receiver, the app reads the settings stored in the mouse when
  it connects and shows them. If they match Main or a saved profile, it shows that one;
  otherwise they appear as **Mouse settings**. Nothing is sent to the mouse for this,
  and changes that you have not saved or sent yet are never replaced. The refresh
  button reads them again.
- The mouse cannot be read over Bluetooth. The app shows the settings there that it last
  read from or saved to the mouse, as **Last known settings** or as the profile they
  match. It does not know about changes made with `tantoctl`, Windows or another
  computer: connect the cable or the receiver once after those. Settings that it never
  read or saved appear as in Main.
- Macros are read with their steps and the first
  20 letters of their name. Macros saved to the mouse by version 1.5 or older have no
  name there and are named after their button.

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
- **Export for Windows…** in the profile menu saves the current settings as a `.pro`
  file for the Windows app. Keep saving your profiles as JSON as well, because `.pro`
  cannot hold everything: the temporary DPI is always 150 there, only macros that a
  button uses are included, and their names are cut after 20 characters. The app says
  when one of these applies.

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
  waiting are sent to the new connection only after you choose **Apply now**. When
  the same Bluetooth mouse comes back, they are sent by themselves.
- The **battery level**, and whether the mouse is charging, are shown next to the
  selected mouse on every connection. The mouse reports them every few seconds.
- Pointer speed, acceleration and scrolling are set in your desktop, not in the mouse.
  **Open mouse settings…** under **Pointer** opens that page on KDE Plasma and GNOME.
- The mouse ignores a different lift-off distance, so the app has no setting for it. A value from an imported profile stays in the file but is never sent, and `tantoctl` prints a warning.

## Command line

For scripting, run `tantoctl --help` or use dry-run commands without hardware:

```sh
tantoctl profile main main.json
tantoctl profile preview main.json
tantoctl profile import windows.pro imported.json
tantoctl profile export main.json windows.pro
tantoctl polling 500 --dry-run
tantoctl dpi-stage 3 main.json --dry-run
```

Use the configuration node printed by `tantoctl info` for an explicit hardware
operation. The profile preview shows the complete four-report layout; a
limited receiver uses the subset described above:

```sh
tantoctl watch-dpi --device /dev/hidrawN 30
tantoctl profile read mouse.json --device /dev/hidrawN
tantoctl polling 500 --device /dev/hidrawN --apply
tantoctl profile apply main.json --device /dev/hidrawN --apply
tantoctl dpi-stage 3 main.json --device /dev/hidrawN --apply
```

The last command switches the mouse to a DPI stage. The mouse takes a stage only
together with all DPI settings, so give the profile that is on the mouse.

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
