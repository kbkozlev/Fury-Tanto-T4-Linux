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

### Reading the settings back

Over the cable and the receiver, the mouse returns a settings report only after it has
been asked for access, once for each read (**tested** with `0x04`, `0x05`, `0x06` and
`0x08`):

1. Write the Feature Report `a0 id length 00 01 00 00 00`, with the ID and length of a
   settings report from the table below. The length is the second byte of the report:
   `38`, `0f`, `09` or `3b`.
2. Read Feature Report `0xa0` until its second byte is 1. Over the receiver this takes
   about 0.2 seconds. Do not repeat the request meanwhile.
3. Read the report. It has the layout described below. Over the receiver, its second byte
   is 2 higher than in a write.

A macro, `0x09`, is read the same way, with the length `83` and its number, slot + 1, as
the fifth byte of the request (**tested**). The reply has all 131 bytes of the report. Its
checksum has the low byte first, unlike in a write. A macro that was never stored has only
`ff` bytes.

The receiver keeps replies that nobody read, and returns them to a later request, also for
another report (**tested**). If `0xa0` grants access before anything was requested, there
is such a reply: read it and throw it away.

The fifth byte of the request, here `01`, selects one of five sets of settings that the
mouse stores, and the third byte of every settings report is the number of its set
(**tested**, by reading all five). The driver and the Windows app use only set 1; the
others had default values.

Requests that overlap confuse the receiver: it then returns set 2, or data that is no
report at all, for as long as it is asked. It recovers when it is left alone for 3
seconds (**tested**). So wait for each reply, check the report ID, the set number and the
checksum, and pause before asking again.

Report `0x0c`, read the same way with the length `0a`, returned `0c 0c 01 01 fe 01`. The
fourth byte is the set in use, followed by its inverse and by the number of sets that can
be switched between. See [Sets of settings](#sets-of-settings).

Without the first two steps every read times out after 5 seconds, over the cable and the
receiver (**tested**). The sequence comes
from the [driver for the Attack Shark X11](https://github.com/HarukaYamamoto0/attack-shark-x11-driver/blob/247eda6153bd517e953f7505a133d43f923fe32f/docs/protocols/report-id-reading.md),
a related mouse. Fury's Windows app never reads the settings.

> [!CAUTION]
> Never read or write report `0x10`. On the X11 even reading it can start the firmware
> update mode.

Over Bluetooth, `0xfee1` is the only readable characteristic of the settings service. It
holds ten bytes: a counter that goes up with every read, eight zeros and the counter
again (**tested** with 303 reads). It contains no settings. The Windows app for the
Attack Shark R1, which has the same Bluetooth ID, asks for the settings by writing
`a0 08 00 00 00 00 00 00` to `0xfee3`. This mouse accepts that, but sends no answer
(**tested**). `0xfee2` accepts commands,
but none are known. Do not guess them: a wrong one could change or damage something in
the mouse.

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
| `0x09` | 131 | One macro, sent in three parts |

The encoder is in [protocol.rs](../crates/tanto-driver/src/protocol.rs), the decoder in
[readback.rs](../crates/tanto-driver/src/readback.rs), and the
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

A DPI write always switches the mouse to the stage in byte 24 (**tested**). Byte 49 is
always 1 in the app. On the X11 it sets how the light shows a change of stage, and this
mouse has no lights.

#### Lift-off distance and motion sync

The mouse supports neither. The X11 has the same report and, according to shops, the same
sensor, a PixArt PAW3311. Its driver
[documents](https://github.com/HarukaYamamoto0/attack-shark-x11-driver/blob/247eda6153bd517e953f7505a133d43f923fe32f/docs/protocols/dpi-protocol.md)
both settings in the high half of a byte, and says that the sensor ignores them. The Tanto
T4 accepts and stores both values, but they change nothing (**tested** over the receiver):

| Setting | Value | Test | Result |
| --- | --- | --- | --- |
| Lift-off at 2 mm | `10` added to byte 3 | Mouse raised by a bank card, about 0.8 mm, where it stops tracking with the normal setting | Still no movement |
| Motion sync | `10` added to byte 4 | Time between movement reports, two rounds with and two without | No difference beyond the variation between rounds |

The motion sync test was done at a moderate speed and cannot rule out a very small effect.
The X11 notes also list 0.7 mm, `20` in byte 3, which was not tested. In the Windows app,
the lift-off setting is stored but never sent, and the hidden control for motion sync has
no code behind it.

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
mouse has six buttons: left, right and wheel click in slots 0–2, the DPI button in
slot 5, and the forward and back side buttons in slots 6 and 7. The other slots keep
their defaults. The Windows app changes slot 3 for the DPI button, but the mouse
ignores that slot: with a different key in each unused slot, the button sent the one
from slot 5 (**tested**).

| Action | Bytes | Source |
| --- | --- | --- |
| Keyboard shortcut | `11 modifiers key` | App |
| Macro | `12 00 slot+1`, with the macro sent in report `0x09` | Tested |
| Repeated click ("fire button") | `08 00 00`. Sends left clicks while the button is held, one every 77 ms. Other values in the last two bytes change nothing | Tested |
| Temporary DPI ("sniper button") | `10 00 dpi`, with the value used for DPI stages. Applies while the button is held. The Windows app always sends `03`, which is 150 DPI | Tested with 150, 800 and 1600 DPI |

Modifiers are the sum of 1 Ctrl, 2 Shift, 4 Alt and 8 Meta. The key is a HID
usage code. The remaining actions are in the `ACTIONS` table.

### Macros, `0x09`

The mouse stores and plays macros itself. One report is sent for each button that
runs a macro, after the button report. Macros were tested over the cable, the
receiver and Bluetooth. The repeat modes and the timing were measured over the
receiver only.

| Byte | Content |
| --- | --- |
| 0–1 | `09 83` |
| 2 | Slot + 1 |
| 3 | Repeat mode: 0 a number of times, 1 until any mouse button is pressed, 2 while the button is held |
| 4–6 | The color of a light on the X11. This mouse has no lights, so 0 |
| 7 | Number of times, 1–255 |
| 8–27 | Name, as UTF-8. Older versions of this driver left it empty |
| 28 | Number of steps, at most 50 |
| 29… | Two bytes for each step |
| 129–130 | Checksum |

A step is a delay and a key. The delay follows the step. Bits 0–6 are the delay in
units of 10 ms, and bit 7 is set when the key is released. The mouse runs about 4%
fast: 1000 ms takes 960 ms.

Keys `0x04`–`0xe7` are HID usage codes, with the modifiers at `0xe0`–`0xe7`.
`0xf1`–`0xf5` are the left, right, middle, back and forward mouse buttons.
Key `0x03` is a wait: its first byte is a number of 200 ms units. A delay above
1270 ms is sent as the remainder in the step itself and a wait after it. The app
always sets bit 0 of a delay, but the mouse also accepts even values.

The report is longer than the 64 bytes that the interface takes, so it is sent in
three Feature Reports, 200 ms apart: `09 length slot+1 part`, with parts 0–2, and
then 60 bytes of the data from byte 3. The length is `40`. For the receiver, the
last part has `0c`, the bytes it uses. Over Bluetooth all 131 bytes go in one write.

The mouse answers once, after the last part, with `03 10 50 status 09`. The
receiver sometimes loses a part: 2 of 28 macros were rejected with status 1. The
mouse then keeps the previous macro, and sending the whole macro again works.

### Sets of settings

The mouse can switch between its five sets, but this driver always uses set 1, as the
Windows app does. The sets have no connection to the **mode** button on the bottom, which
changes the Bluetooth device: with three sets turned on, two Bluetooth devices both used
set 1 (**tested**). The following was tested over the receiver with sets 1 to 3:

- Each set has its own DPI, power, polling and button reports. The third byte of a
  report is the set it is written to.
- The Feature Report `0c 0a set ~set count ~count` switches to a set and says how many
  there are. `~` means all bits inverted.
- The button action `34 00 00` switches to the next set, and from the last one to set 1.
  A set whose buttons do not have this action cannot be left with the mouse. The mouse
  then sends `03 10 80 set-1 00`.
- Writing the polling report to a set that is not in use also replaces its DPI, power and
  button reports with those of the set in use. Write it before the others.
- When the computer switches back to set 1, the mouse keeps using the DPI, power and
  polling settings of the previous set. Sending `0x0c` a second time did not reliably fix
  this. Writing the DPI report to set 1 did. Switching with a button works at once.

Sets 4 and 5, the cable, and whether each set can have its own macros were not tested.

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
the mouse confirms it. Receipts do go missing over the receiver: one polling
write had taken effect without a receipt, and a power write was confirmed when it was
repeated. This driver sends a report up to five times until it is confirmed.

While the mouse is moving, it often overwrites its receipt with movement data: it sent
`03 10 0b 00 fd` instead of `03 10 50 00 06`. About half of the receipts were lost this
way over the receiver, and most of the reports had been stored (**tested**). So when the
mouse is there but a receipt is missing, this driver reads the report back, and sends it
again only if it is not stored.

## Sleep and hibernation

Measured on a mouse with sleep at 30 seconds and hibernation at 1 and 2 minutes,
and over the receiver also with sleep at 2 minutes and hibernation at 1 minute.

Over the cable the mouse kept sending its battery level every 2 s for 4½ minutes
without movement, with 2 minutes of sleep and 1 minute of hibernation. It did not
hibernate. It was charging at the time.

| State | 2.4 GHz receiver | Bluetooth |
| --- | --- | --- |
| Asleep | A battery message every 4 s instead of 2 s. A setting was confirmed after 2.5 s | A battery message every 5 s, as before |
| Hibernating | No messages, and settings are not confirmed | Disconnected |

Hibernation starts after the sleep time and the hibernation time together, counted
from the last movement. The sleep time can therefore be the longer one: with 2
minutes of sleep and 1 minute of hibernation, the mouse hibernated after 3 minutes. Moving the mouse wakes it, and it then sends its battery
level at once. A setting sent to a sleeping mouse over the receiver wakes it too,
and it then stayed awake for seven minutes until it was moved.

## Bluetooth

| Characteristic | Use |
| --- | --- |
| `0xfee3` | Write. Takes the same bytes as over USB, report ID included |
| `0xfee4` | Notify. Sends the same messages as over USB, without the leading `03` |

Both belong to service `0xfee0`, which also has `0xfee1` (read, only a
counter), `0xfee2` (write without response) and `0xfee5` (indicate). The use of the last
two is unknown. DPI, power, button and macro reports work (**tested**).
The mouse's Bluetooth HID descriptor has no Feature Reports, so hidraw cannot
configure it.

The polling report has no effect over Bluetooth (**tested**). The mouse confirms
it, but sent about 133 movement reports per second before the change, at 125 Hz
and at 1000 Hz. That matches a Bluetooth connection interval of 7.5 ms. This
driver therefore leaves the report out, as the Windows app does. Over USB the same
measurement gave 120 reports per second at 125 Hz, 247 at 250 Hz, 492 at 500 Hz and
940 at 1000 Hz.

## Files of the Windows app

All numbers are little-endian. Names are UTF-16 text. This was checked with files
exported by the app; two of them are in `crates/tanto-driver/tests/data`.

In a `.pro` file, the record of each button starts at `0x9a0 + slot * 0x4f8`,
with the DPI button in slot 3:

| Offset | Content |
| --- | --- |
| `+0x1` | Action |
| `+0x3` | Shortcut key |
| `+0x7` | Shortcut modifiers |
| `+0xc` | Macro repeat mode |
| `+0x10` | Macro name |
| `+0x40` | Macro repeat count |
| `+0x44` | Number of macro events |
| `+0x430` | Position of the macro in the app's own list, or -1 |
| `+0x440` | Macro events |

Four bytes describe a macro event: the key code, 1 for pressed or 2 for released, and
the delay in milliseconds.

The other settings are 32-bit numbers:

| Offset | Content |
| --- | --- |
| `0x8b4` | Lift-off distance. The app never sends it |
| `0x8c4` | DPI code of each stage |
| `0x904` | Whether each stage is on |
| `0x92c` | Hibernation, in minutes |
| `0x930` | Sleep, in units of 30 seconds |
| `0x934` | Active stage, from 0 |
| `0x938` | Polling rate: 0 to 3 for 125, 250, 500 and 1000 Hz |
| `0x940` | Ripple control |
| `0x944` | Angle snapping |
| `0x958` | Debounce, in units of 2 ms |

A `.macro` file has 240 bytes: the name at `0x0`, the number of events at `0x34` and
the events from `0x38`.

## Open questions

- The app sends `0a 0a 01 fe 01 fe 00 00 00 00` and then all settings reports,
  probably for its Reset button.
- The other hidden controls of the app do not apply: the mouse has no lights and no
  button for switching profiles, and it already wakes up when moved.
- Whether the temporary DPI can be above 10,000, which needs a second byte for DPI
  stages.
- The meaning of bytes 4–6 of the macro report.
