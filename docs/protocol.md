# Mouse protocol

How the Fury Tanto T4 Wireless is configured. Each fact is marked by its source:

- **Tested**: seen on a physical mouse.
- **App**: read from Fury's Windows app v1.1, not confirmed on a mouse.

Try every **App** packet on a mouse before releasing a feature that sends it.

The Windows app was studied without running it, from the
[official installer](https://fury-zone.com/product/download-file/2865/Drivers)
(SHA-256 `d56a8609d92f1e9ffe8f5301443b0d5e6aa97b6698b876ca6c7a2e6c4a12c10f`).

> **Never write to the Bluetooth service
> `f000ffc0-0451-4000-b000-000000000000`.** Its UUID belongs to TI's firmware
> update service.

## Connections

| Mode | ID | Settings are written to |
| --- | --- | --- |
| USB cable | `1d57:3005` | Feature Reports on interface 2 |
| 2.4 GHz receiver | `1d57:3006` | Feature Reports on interface 2 |
| Bluetooth | `045e:0040` | GATT characteristic `0xfee3` |

No way to read the stored settings back has been found yet.

## Settings reports

Each report replaces a whole block of settings. The first byte is the report ID
and the second is the length. All except polling end with a checksum: the sum of
the bytes from byte 3 up to the checksum, as a big-endian 16-bit number.

| ID | Length | Content |
| --- | --- | --- |
| `0x04` | 52 | DPI stages, current stage, angle snapping, jitter control |
| `0x05` | 13 | Sleep, hibernation, debounce |
| `0x06` | 9 | Polling rate |
| `0x08` | 59 | Button assignments |
| `0x09` | 131 | One macro (**App**) |

The encoder is in [protocol.rs](../crates/tanto-driver/src/protocol.rs) and the
tables of DPI and action codes are in
[templates.rs](../crates/tanto-driver/src/templates.rs).

### DPI, `0x04`

| Byte | Content |
| --- | --- |
| 3 | Angle snapping, 0 or 1 |
| 4 | Jitter control, 0 or 1 |
| 5 | Enabled stages, bit 0 is stage 1 |
| 8–14 | DPI code of stages 1–7 |
| 16–22 | 1 for a stage above 10,000 DPI, otherwise 0 |
| 24 | Stage to switch to, 1–7 |

A DPI write always switches the mouse to the stage in byte 24 (**tested**). The
app shows a lift-off setting but never sends it, and Fury's specification says
that the distance cannot be changed. Byte 49 is always 1 in the app.

### Power, `0x05`

| Byte | Content |
| --- | --- |
| 4–5 | Hibernation in minutes: high four bits of the number in the high half of byte 4, low four bits in the high half of byte 5 |
| 9 | Sleep, in units of 30 seconds |
| 10 | Debounce, in units of 2 ms |

### Polling, `0x06`

`06 09 01 n ~n 00 00 00 00`, where `n` is 1, 2, 4 or 8 for 1000, 500, 250 or
125 Hz and `~n` is `n` with all bits inverted.

### Buttons, `0x08`

Three bytes for each slot, starting at byte 3: a code and two parameters. The
mouse has six buttons, in slots 0–3, 6 and 7. The other slots keep their defaults.

| Action | Bytes | Source |
| --- | --- | --- |
| Keyboard shortcut | `11 modifiers key` | App |
| Macro | `12 00 slot+1`, with the macro sent in report `0x09` | App |
| Repeated click ("fire button") | `08 00 00` | App |
| Temporary DPI ("sniper button") | `10 00 03` | App |

Modifiers are the sum of 1 Ctrl, 2 Shift, 4 Alt and 8 Meta. The key is a HID
usage code. The remaining actions are in the `ACTIONS` table.

### Macros, `0x09`

The mouse stores and plays macros itself. One report is sent for each button that
runs a macro. All of this section comes from the app.

| Byte | Content |
| --- | --- |
| 0–1 | `09 83` |
| 2 | Slot + 1 |
| 3 | Repeat mode |
| 4–6 | The same byte three times, meaning unknown |
| 7 | Repeat count, at least 1 |
| 28 | Number of events |
| 29… | For each event: a delay byte, then the key code |
| 129–130 | Checksum |

The delay is in units of 10 ms, and the delay byte also says whether the key is
pressed (`0x01`) or released (`0x81`). Delays above 1270 ms are split into extra
events with key code `0x03`.

The app sends a macro as three Feature Reports of 64 bytes: `09 40 slot+1 part`
and then 60 bytes of the data, starting at byte 3. It waits 200 ms between parts.
A second path, probably the receiver's, waits one second, uses length `0c` for the
last part and tries up to 10 times.

## Messages from the mouse

| Bytes | Meaning | Source |
| --- | --- | --- |
| `03 10 10 stage 00` | The DPI stage changed | Tested |
| `03 10 50 status id` | Receipt for the report with this ID, status 0 is success | Tested |
| `03 10 40 state percent` | Battery. State 1 is not charging, 2 is full and 3 is charging. Sent without being asked for every two seconds over USB, two to four over the receiver and five over Bluetooth | Tested, except state 2 |
| `03 10 20 rate` | The polling rate changed. Not sent over USB or the receiver when the computer changes the rate | App |

A receipt only says that the mouse accepted the report.

## Writing

This driver waits for the receipt and then 500 ms before the next report. The
Windows app repeats a write over the receiver up to 10 times, 500 ms apart, until
the mouse confirms it.

## Bluetooth

| Characteristic | Use |
| --- | --- |
| `0xfee3` | Write. Takes the same bytes as over USB, report ID included |
| `0xfee4` | Notify. Sends the same messages as over USB, without the leading `03` |

Both belong to service `0xfee0`, which also has `0xfee1` (read), `0xfee2` (write
without response) and `0xfee5` (indicate). Their use is unknown. DPI, power and button reports work (**tested**).
The mouse's Bluetooth HID descriptor has no Feature Reports, so hidraw cannot
configure it.

The polling report has no effect over Bluetooth (**tested**). The mouse confirms
it, but sent about 133 movement reports per second before the change, at 125 Hz
and at 1000 Hz. That matches a Bluetooth connection interval of 7.5 ms. This
driver therefore leaves the report out, as the Windows app does. Over USB the same
measurement gave 492 reports per second at 500 Hz and 940 at 1000 Hz.

## Files of the Windows app

In a `.pro` file, the record of each button starts at `0x9a0 + slot * 0x4f8`:

| Offset | Content |
| --- | --- |
| `+0x1` | Action |
| `+0x3` | Shortcut key |
| `+0x7` | Shortcut modifiers |
| `+0xc` | Macro repeat mode |
| `+0x10` | Macro name |
| `+0x40` | Macro repeat count |
| `+0x44` | Number of macro events |
| `+0x440` | Macro events |

The lift-off value is at `0x8b4`.

## Open questions

- The app sends `0a 0a 01 fe 01 fe 00 00 00 00` and then all settings reports,
  probably for its Reset button.
- The app contains a hidden control for motion sync. Whether this mouse supports it
  is unknown. Its other hidden controls do not apply: the mouse has no lights and no
  button for switching profiles, and it already wakes up when moved.
- The meaning of the last byte of the temporary DPI action, and of bytes 4–6 of
  the macro report.
