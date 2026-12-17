# tantoctl

`tantoctl` configures the Fury Tanto T4 Wireless from a terminal or a script. It is
installed with the app, but does not need it, and the app does not have to be open.

**Contents**

- [First steps](#first-steps)
- [Find the mouse](#find-the-mouse)
- [Commands](#commands)
- [What works on each connection](#what-works-on-each-connection)
- [Recipes](#recipes)
- [Profile files](#profile-files)
- [Errors](#errors)

## First steps

```sh
tantoctl info                                              # find the mouse
tantoctl profile read mouse.json --device /dev/hidraw3     # save its settings
tantoctl profile preview mouse.json                        # check a profile
tantoctl profile apply mouse.json --device /dev/hidraw3 --apply   # send it
```

Nothing is sent to the mouse unless you add `--apply`. Without it, the commands that
change the mouse end with an error. With `--dry-run` instead, `polling` and `dpi-stage` only
print the bytes they would send. For `profile apply`, use `profile preview` for that.

## Find the mouse

```text
$ tantoctl info
Wired USB · USB port 1-2 · /dev/hidraw3
Bluetooth · paired, disconnected
```

Each line is one connection. Give it to the other commands with `--device`:

- **USB cable and 2.4 GHz receiver:** the `/dev/hidraw…` name from the list, here
  `--device /dev/hidraw3`. Linux gives every keyboard, mouse and similar device such a
  name. The number can change when you reconnect the mouse or restart the computer, so a
  script should look it up each time. See [Recipes](#recipes).
- **Bluetooth:** always `--device bluetooth`. The mouse must be paired and connected.

`no access, reconnect it` means that this user may not open the mouse
[yet](#no-access-to-the-mouse). `discovery only` means that the mouse was found but cannot be configured. Reconnect it.

## Commands

| Command | Changes the mouse | Needs the mouse |
| --- | --- | --- |
| [`info`](#info) | No | No |
| [`watch-dpi`](#watch-dpi) | No | Yes |
| [`profile main`](#profile-main) | No | No |
| [`profile import`](#profile-import) | No | No |
| [`profile export`](#profile-export) | No | No |
| [`profile preview`](#profile-preview) | No | No |
| [`profile read`](#profile-read) | No | Yes |
| [`profile apply`](#profile-apply) | **Yes** | Yes |
| [`polling`](#polling) | **Yes**, with `--apply` | With `--apply` |
| [`dpi-stage`](#dpi-stage) | **Yes**, with `--apply` | With `--apply` |

Give the arguments in the order shown here. `tantoctl --help` lists the commands, and
`tantoctl --version` prints the version.

Commands that write a file replace an existing one without asking. Where a command reads a
`FILE.json`, it also takes a `.pro` file of the Windows app.

### info

```text
tantoctl info
```

Lists the mice. Over Bluetooth it also shows the battery level. If there is none, it
prints `No mouse found.`

### watch-dpi

```text
tantoctl watch-dpi --device DEVICE [SECONDS]
```

Prints the number of the DPI stage each time you change it with the mouse, for example with
the DPI button. It stops after 30 seconds, or after the number of seconds that you give. The
mouse does not report the stage in use, or a change made by the computer, such as with
`dpi-stage`.

```text
$ tantoctl watch-dpi --device /dev/hidraw3 60
Active DPI stage: 3
Active DPI stage: 4
```

### profile main

```text
tantoctl profile main [FILE.json]
```

Prints the built-in profile *Main*, or saves it. This is a good start for a profile of your
own.

```console
$ tantoctl profile main main.json
```

### profile import

```text
tantoctl profile import FILE.pro FILE.json
```

Converts a profile of Fury's Windows app v1.1, with its macros.

### profile export

```text
tantoctl profile export FILE.json FILE.pro
```

Converts a profile for the Windows app. That app cannot hold everything. The command
says what was left out or changed: unused macros, long macro names and temporary DPI values
other than 150.

```console
$ tantoctl profile export main.json main.pro
$ tantoctl profile import main.pro copy.json
```

### profile preview

```text
tantoctl profile preview FILE.json
```

Checks a profile and prints the bytes of each settings block, without a mouse. Their
meaning is explained in the [protocol notes](protocol.md#5-the-reports). Each macro that a
button uses adds a line.

```console
$ tantoctl profile preview main.json
DPI      04 38 01 00 01 7F 00 00 12 25 38 4B 70 A9 8D 00 …
Power    05 0F 01 00 03 A8 00 00 FF 01 04 01 AF
Polling  06 09 01 01 FE 00 00 00 00
Buttons  08 3B 01 02 00 00 03 00 00 04 00 00 0D 00 00 3C …
```

The long lines are cut here.

### profile read

```text
tantoctl profile read FILE.json --device DEVICE
```

Saves the settings of the mouse as a profile, with the macros that its buttons play. This
works over the cable and the receiver, but not over Bluetooth.

```text
$ tantoctl profile read mouse.json --device /dev/hidraw3
Saved to mouse.json.
```

The mouse keeps only the first 20 letters of a macro name.

### profile apply

```text
tantoctl profile apply FILE.json --device DEVICE --apply
```

Sends all settings of the profile, which takes a few seconds, and switches to its startup
DPI stage. Every block must be confirmed by the mouse. Values that the profile leaves out
become those of Main, not those that are on the mouse.

```text
$ tantoctl profile apply main.json --device /dev/hidraw3 --apply
Saved to the mouse.
```

Over Bluetooth, the polling rate is left out and the command says so.

### polling

```text
tantoctl polling RATE --device DEVICE --apply
tantoctl polling RATE --dry-run
```

Sets how often the mouse reports movement. `RATE` is 125, 250, 500 or 1000, in Hz. The
other settings stay as they are. Not possible over Bluetooth, where the mouse always uses
about 133 Hz.

```console
$ tantoctl polling 500 --dry-run
Polling  06 09 01 02 FD 00 00 00 00
```

### dpi-stage

```text
tantoctl dpi-stage STAGE FILE.json --device DEVICE --apply
tantoctl dpi-stage STAGE FILE.json --dry-run
```

Switches the mouse to DPI stage 1 to 7. The stage must be enabled in the profile. The mouse
takes a stage only together with all DPI settings, so the DPI settings of `FILE.json` are
sent as well. Give the profile that is on the mouse if only the stage should change.

```console
$ tantoctl dpi-stage 3 main.json --dry-run
DPI      04 38 01 00 01 7F 00 00 12 25 38 4B 70 A9 8D 00 …
```

## What works on each connection

| Command | USB cable | 2.4 GHz receiver | Bluetooth |
| --- | --- | --- | --- |
| `info` | Yes | Yes | Yes, with the battery level |
| `watch-dpi` | Yes | Yes | Yes |
| `profile read` | Yes | Yes | No |
| `profile apply` | Yes | Yes | All but the polling rate |
| `polling` | Yes | Yes | No |
| `dpi-stage` | Yes | Yes | Yes |

Some receivers may offer fewer settings. `tantoctl info` then shows
`DPI, polling and buttons only`. Such a receiver takes no sleep, hibernation and debounce
times and no macros, uses the angle snapping and jitter settings of Main, and cannot be
read.

If the mouse hibernates, commands fail until you move it.

## Recipes

### Use the mouse in a script

This takes the first cable or receiver in the list, and Bluetooth if there is none. A
command that fails ends with exit code 1.

```sh
#!/bin/sh
device=$(tantoctl info | grep -o '/dev/hidraw[0-9]*' | head -n 1)
device=${device:-bluetooth}
if tantoctl profile apply "$HOME/mouse/work.json" --device "$device" --apply; then
    echo "The work profile is on the mouse."
fi
```

### Back up the settings of the mouse

Over the cable or the receiver:

```sh
device=$(tantoctl info | grep -o '/dev/hidraw[0-9]*' | head -n 1)
tantoctl profile read "mouse-$(date +%F).json" --device "$device"
```

To restore them, use `profile apply` with the file.

### Switch the DPI stage with a keyboard shortcut

Save this as `~/.local/bin/mouse-stage` and make it executable with
`chmod +x ~/.local/bin/mouse-stage`. It reads the DPI settings first, so it never changes
them:

```sh
#!/bin/sh
# Usage: mouse-stage STAGE
set -e
device=$(tantoctl info | grep -o '/dev/hidraw[0-9]*' | head -n 1)
folder=$(mktemp -d)
trap 'rm -r "$folder"' EXIT
tantoctl profile read "$folder/mouse.json" --device "$device"
tantoctl dpi-stage "$1" "$folder/mouse.json" --device "$device" --apply
```

Then add a shortcut for the command `/home/YOUR-NAME/.local/bin/mouse-stage 1` in the
keyboard settings of your desktop, where it is called a custom shortcut or a command.

Over Bluetooth, the mouse cannot be read. Save its profile once as a file and use that:

```sh
tantoctl dpi-stage 1 "$HOME/mouse/work.json" --device bluetooth --apply
```

### Write a macro by hand

Add it to `macros`, set the button to action 17 and name the macro in `macro_bindings`. The
[example below](#example) does this. The app can also record macros.

## Profile files

Profiles are JSON files, the same ones that the app uses. You can write them in any text
editor. Check them with `tantoctl profile preview`.

### Example

This profile has three DPI stages. The wheel button sends Ctrl+W, the forward side button
plays a macro that types *hi*, and the back side button slows the pointer down while it is
held:

```json
{
  "format": "tanto-linux/profile-v1",
  "stages": [
    { "dpi": 800, "enabled": true },
    { "dpi": 1600, "enabled": true },
    { "dpi": 3200, "enabled": true },
    { "dpi": null, "enabled": false },
    { "dpi": null, "enabled": false },
    { "dpi": null, "enabled": false },
    { "dpi": null, "enabled": false }
  ],
  "active_stage": 2,
  "other_actions": [1, 2, 16, 6],
  "forward_action": 17,
  "back_action": 22,
  "shortcuts": [null, null, { "modifiers": 1, "key": 26 }, null, null, null],
  "temporary_dpi": [null, null, null, null, null, 400],
  "macros": [
    {
      "name": "Say hi",
      "events": [
        { "code": 11, "pressed": true, "delay_ms": 20 },
        { "code": 11, "pressed": false, "delay_ms": 20 },
        { "code": 12, "pressed": true, "delay_ms": 20 },
        { "code": 12, "pressed": false, "delay_ms": 20 }
      ]
    }
  ],
  "macro_bindings": [null, null, null, null, "Say hi", null],
  "macro_repeats": [
    { "times": 1 }, { "times": 1 }, { "times": 1 },
    { "times": 1 }, { "times": 1 }, { "times": 1 }
  ],
  "polling_hz": 1000,
  "advanced": {
    "sleep_seconds": 300,
    "hibernation_minutes": 10,
    "debounce_ms": 8,
    "ripple_control": true,
    "angle_snapping": false
  }
}
```

### Fields

Only `format` and `stages` are required. A field that is missing or `null` uses the value of
Main. Unknown fields are ignored.

| Field | Value | Main |
| --- | --- | --- |
| `format` | Always `"tanto-linux/profile-v1"` | |
| `stages` | Exactly seven DPI stages | |
| `stages[].dpi` | 50–10,000 in steps of 50, 10,100–12,000 in steps of 100, or `null` | 800, 1600, 2400, 3200, 4800, 7200, 12,000 |
| `stages[].enabled` | Whether the DPI button uses the stage. At least one must be on | `true` |
| `active_stage` | The stage to start with, 1–7. It must be enabled | 2 |
| `other_actions` | [Actions](#actions) of the left, right, wheel and DPI button | `[1, 2, 3, 6]` |
| `forward_action` | Action of the forward side button | 0 |
| `back_action` | Action of the back side button | 0 |
| `shortcuts` | For each button with action 16, the keys it sends | |
| `shortcuts[].modifiers` | The sum of 1 for Ctrl, 2 for Shift, 4 for Alt and 8 for Meta | |
| `shortcuts[].key` | A [key](#keys), or 0 for the modifiers alone | |
| `temporary_dpi` | For each button with action 22, 50–10,000 DPI in steps of 50 | 150 |
| `macros` | The macros of the profile | `[]` |
| `macros[].name` | 1–80 characters, different for each macro | |
| `macros[].events` | Up to 46 steps | |
| `macros[].events[].code` | A [key](#keys) | |
| `macros[].events[].pressed` | `true` to press the key, `false` to release it. Release every key | |
| `macros[].events[].delay_ms` | Time to wait after the step, 0–65535 milliseconds. The mouse uses steps of 10 | |
| `macro_bindings` | For each button with action 17, the name of its macro | |
| `macro_repeats` | For each button: `{ "times": 1 }` with 1–255, `"until_pressed"` to repeat until any mouse button is pressed, or `"while_held"` | `{ "times": 1 }` |
| `polling_hz` | 125, 250, 500 or 1000 | 1000 |
| `advanced.sleep_seconds` | 30–1800 in steps of 30 | 30 |
| `advanced.hibernation_minutes` | 1–60. Counts from the start of sleep | 10 |
| `advanced.debounce_ms` | 4–50 in steps of 2 | 8 |
| `advanced.ripple_control` | Jitter control, `true` or `false` | `true` |
| `advanced.angle_snapping` | `true` or `false` | `false` |
| `advanced.lift_off_mm` | Kept from Windows profiles and never sent: the mouse ignores it | |

`shortcuts`, `temporary_dpi`, `macro_bindings` and `macro_repeats` always have six values, one
for each button: left, right, wheel, DPI, forward, back. Use `null` where a button has another
action.

### Actions

At least one button must have action 1, Left click.

| Number | Action | Number | Action |
| --- | --- | --- | --- |
| 0 | Disabled | 40 | Select all (Ctrl+A) |
| 1 | Left click | 41 | Print (Ctrl+P) |
| 2 | Right click | 42 | Close window (Alt+F4) |
| 3 | Middle click | 43 | Switch window (Alt+Tab) |
| 4 | Forward | 44 | Show desktop (Meta+D) |
| 5 | Back | 45 | Run dialog (Alt+F2) |
| 6 | Cycle DPI | 46 | Lock screen (Meta+L) |
| 7 | Increase DPI | 50 | Screenshot (Meta+Shift+S) |
| 8 | Decrease DPI | 64 | Open media player |
| 9 | Double click | 65 | Play / pause |
| 10 | Repeated click | 66 | Stop media |
| 11 | Scroll up | 67 | Previous track |
| 12 | Scroll down | 68 | Next track |
| 13 | Wheel tilt left | 69 | Volume up |
| 14 | Wheel tilt right | 70 | Volume down |
| 16 | Custom shortcut, from `shortcuts` | 71 | Mute |
| 17 | Macro, from `macro_bindings` | 80 | Browser home |
| 22 | Temporary DPI, from `temporary_dpi` | 81 | Browser bookmarks (Ctrl+Shift+O) |
| 32 | Cut (Ctrl+X) | 82 | Browser forward |
| 33 | Copy (Ctrl+C) | 83 | Browser back |
| 34 | Paste (Ctrl+V) | 84 | Stop page load |
| 35 | Open (Ctrl+O) | 85 | Refresh browser |
| 36 | Save (Ctrl+S) | 86 | Browser search |
| 37 | Find (Ctrl+F) | 87 | Open email |
| 38 | Redo (Ctrl+Y) | 88 | Open calculator |
| 39 | Undo (Ctrl+Z) | 89 | Open file manager |

### Keys

JSON has only decimal numbers. The [list of keys](protocol.md#103-keys) is in hexadecimal. To
convert a code such as `1a`, for W:

```console
$ printf '%d\n' 0x1a
26
```

## Errors

| Exit code | Meaning |
| --- | --- |
| 0 | The command worked. After `--apply`, the mouse confirmed the settings |
| 1 | It failed. The reason is printed to standard error |

| Message | What to do |
| --- | --- |
| `Invalid arguments.` | Compare the command with the [list](#commands). Is `--apply` or `--dry-run` missing? |
| `This mouse was not found.` | Run `tantoctl info`. The `/dev/hidraw…` number may have changed |
| `No mouse is connected over Bluetooth.` | Move the mouse to wake it, or connect it in the Bluetooth settings |
| `The mouse is not answering.` | Move the mouse to wake it, or switch it on |
| `The mouse cannot be read over Bluetooth.` | Use the cable or the receiver |
| `Polling cannot be set on this connection.` | Use the cable or the receiver |
| `Another program is using the mouse.` | Wait a moment, as the app may be sending settings |
| `The mouse did not confirm it.` | Try again. Over the receiver, a transfer can get lost |
| `No access to the mouse.` | See below |

A message about a file starts with its name:

```console
$ tantoctl profile preview missing.json
missing.json: No such file or directory (os error 2)
$ tantoctl polling 300 --dry-run
The polling rate must be 125, 250, 500 or 1000, not 300.
```

If a transfer fails in the middle of `profile apply`, the blocks before it are saved and the
message says so. Run the command again.

### No access to the mouse

The packages install a rule that gives access to the person who is logged in. Reconnect the
mouse or the receiver after the installation. Do not use `sudo`.

If you built `tantoctl` yourself, copy the
[udev rule](../packaging/71-tanto-t4.rules) to `/etc/udev/rules.d/`, run
`sudo udevadm control --reload-rules`, and reconnect the mouse. The rule opens only the
interface of the mouse that takes settings. Bluetooth needs no rule.
