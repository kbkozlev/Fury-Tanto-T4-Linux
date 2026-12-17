# Mouse protocol

This document explains how the Fury Tanto T4 Wireless is configured, in enough detail to
write a driver for it without Fury's Windows app and without reading the code of this
project. No knowledge of USB or Bluetooth is needed to start.

> [!CAUTION]
> Two things can put the mouse into its firmware update mode, from which it may not come
> back:
>
> - **Never read or write Feature Report `0x10`.** On a related mouse, even reading it
>   restarts the mouse in that mode.
> - **Never write to the Bluetooth service `f000ffc0-0451-4000-b000-000000000000`.** Its
>   UUID belongs to the firmware update service of Texas Instruments.
>
> Do not send guessed values or try unknown reports either.

**Contents**

1. [How it works](#1-how-it-works)
2. [A first change](#2-a-first-change)
3. [Connections](#3-connections)
4. [Writing settings](#4-writing-settings)
5. [The reports](#5-the-reports): [DPI](#51-dpi-report-0x04), [power](#52-power-report-0x05),
   [polling](#53-polling-report-0x06), [buttons](#54-button-report-0x08),
   [macros](#55-macro-report-0x09)
6. [Reading settings](#6-reading-settings)
7. [Messages from the mouse](#7-messages-from-the-mouse)
8. [Sleep and hibernation](#8-sleep-and-hibernation)
9. [Sets of settings](#9-sets-of-settings)
10. [Code tables](#10-code-tables): [DPI codes](#101-dpi-codes),
    [button actions](#102-button-actions), [keys](#103-keys)
11. [Files of the Windows app](#11-files-of-the-windows-app)
12. [Settings without effect](#12-settings-without-effect)
13. [Open questions](#13-open-questions)

**How sure is each fact?**

- **Tested**: seen on a physical mouse.
- **App**: read from Fury's Windows app v1.1, not confirmed on a mouse.
- **X11**: documented for the
  [Attack Shark X11](https://github.com/HarukaYamamoto0/attack-shark-x11-driver/tree/247eda6153bd517e953f7505a133d43f923fe32f/docs/protocols),
  a related mouse, and not confirmed on this one.

Try every packet that is not marked as tested on a mouse before releasing a feature that
sends it. The Windows app was studied without running it, from the
[official installer](https://fury-zone.com/product/download-file/2865/Drivers)
(SHA-256 `d56a8609d92f1e9ffe8f5301443b0d5e6aa97b6698b876ca6c7a2e6c4a12c10f`).

The tables and examples are compared with the driver by
[protocol_notes.rs](../crates/tanto-driver/tests/protocol_notes.rs), so a change of one
needs a change of the other.

## 1. How it works

The mouse stores its settings itself, so they also apply on a computer without any driver.
They stay when the mouse is switched off and when the connection changes (**tested**). A
driver only has to hand over new settings; it does not need to keep running.

The settings are divided into five blocks. Each block has a **report**, a short row of
bytes with a fixed layout:

| Report | Length in bytes | Content |
| --- | --- | --- |
| `0x04` | 52 | DPI stages, current stage, angle snapping, jitter control |
| `0x05` | 13 | Sleep, hibernation, debounce |
| `0x06` | 9 | Polling rate |
| `0x08` | 59 | What each button does |
| `0x09` | 131 | One macro |

A change takes three steps:

1. **Build the report.** It always holds the whole block. To change only the sleep time,
   you also send the hibernation and debounce times, so you need to know them.
2. **Send it.** The bytes are the same on every connection, but the way to send them is
   not: a Feature Report over USB, or a characteristic over Bluetooth.
3. **Wait for the receipt.** The mouse answers with a short message that says whether it
   accepted the report.

### Terms

| Term | Meaning |
| --- | --- |
| `0x1f`, `1f` | A number in hexadecimal, here 31. Rows of bytes are written without `0x`: `05 0f 01` |
| Byte 3 | The fourth byte of a report. Counting starts at 0 |
| Bit 0 | The lowest bit of a byte, with the value 1. Bit 7 has the value 128 |
| High half, low half | The first and the second hexadecimal digit of a byte: in `a8`, they are `a` and `8` |
| HID | The standard for mice and keyboards, over USB and Bluetooth |
| Feature Report | Data that a program exchanges with a HID device, separate from movement and clicks |
| hidraw | The Linux interface for such data: one file `/dev/hidraw…` for each HID interface |
| Characteristic | A value that a Bluetooth device offers for reading, writing or notifications. Related ones form a service |
| Receipt | The message with which the mouse confirms a report |
| Stage | One of the seven DPI values that the DPI button switches between |
| Slot | The place of one button in the button report |
| Set | One of five complete groups of settings in the mouse. Only set 1 is needed |

### Checksum

Every report except polling ends with two checksum bytes. Add all bytes from byte 3 up to
the last one before the checksum. Write the sum as a 16-bit number, high byte first. X11: the
mouse rejects a report with a wrong sum.

In the power report `05 0f 01 00 03 a8 00 00 ff 01 04 01 af`, the sum is
`00 + 03 + a8 + 00 + 00 + ff + 01 + 04 = 01af`.

## 2. A first change

This sets sleep to 10 minutes, hibernation to 30 minutes and debounce to 8 ms. The
report is explained in [section 5.2](#52-power-report-0x05):

```text
05 0f 01 00 13 e8 00 00 ff 14 04 02 12
```

### Over USB

This program works with the cable and with the 2.4 GHz receiver. It needs access to the
mouse, see [Access](#access).

```python
import fcntl, glob, os, select, sys, time


def find_mouse():
    for path in glob.glob("/sys/class/hidraw/hidraw*"):
        hid = os.path.realpath(path + "/device")
        if not os.path.basename(hid).startswith(("0003:1D57:3005", "0003:1D57:3006")):
            continue
        with open(os.path.dirname(hid) + "/bInterfaceNumber") as file:
            if file.read().strip() == "02":
                return "/dev/" + os.path.basename(path)
    sys.exit("No mouse found.")


def send(mouse, report):
    # HIDIOCSFEATURE: the length of the report is part of the request number.
    fcntl.ioctl(mouse, 0xC0004806 | len(report) << 16, bytearray(report))
    end = time.monotonic() + 1
    while select.select([mouse], [], [], max(0, end - time.monotonic()))[0]:
        message = os.read(mouse, 64)
        if message[:3] == b"\x03\x10\x50" and message[4] == report[0]:
            return "Saved." if message[3] == 0 else "Rejected."
    return "No receipt."


if __name__ == "__main__":
    mouse = os.open(find_mouse(), os.O_RDWR | os.O_NONBLOCK)
    print(send(mouse, bytes.fromhex("05 0f 01 00 13 e8 00 00 ff 14 04 02 12")))
```

The receipt is `03 10 50 00 05`. This example was run on a mouse over the cable (**tested**).

### Over Bluetooth

The same bytes go to characteristic `0xfee3`, and the receipt arrives on `0xfee4`. With
the mouse paired and connected, enter these commands in `bluetoothctl`:

```text
menu gatt
select-attribute 0000fee4-0000-1000-8000-00805f9b34fb
notify on
select-attribute 0000fee3-0000-1000-8000-00805f9b34fb
write "0x05 0x0f 0x01 0x00 0x13 0xe8 0x00 0x00 0xff 0x14 0x04 0x02 0x12" 0 request
```

`bluetoothctl` shows only the messages of the characteristic that is selected, so it does
not show the receipt. To see it, run `gdbus monitor --system --dest org.bluez` in a second
terminal before the write. The receipt is `10 50 00 05`, shown as `0x10, 0x50, 0x00, 0x05`:
over Bluetooth, the leading `03` is missing. This example was run on a mouse (**tested**).

## 3. Connections

| Mode | ID | Settings are written to | Settings can be read |
| --- | --- | --- | --- |
| USB cable | `1d57:3005` | Feature Reports on interface 2 | Yes |
| 2.4 GHz receiver | `1d57:3006` | Feature Reports on interface 2 | Yes |
| Bluetooth | `045e:0040` | Characteristic `0xfee3` | No |

The ID is the vendor and the product. Over Bluetooth the mouse uses an ID of Microsoft,
so check its name as well: it contains `Tanto T4`, for example `Tanto T4 BT1`.

### USB cable and receiver

Both have several HID interfaces. Number 2 takes the settings and sends the messages of
[section 7](#7-messages-from-the-mouse). The others send movement and clicks.

#### Find the interface

1. Go through `/sys/class/hidraw/`. For each entry, follow the link `device`.
2. The name of the folder it leads to starts with the bus, vendor and product, such as
   `0003:1D57:3005`. The bus `0003` is USB.
3. The file `bInterfaceNumber` in the folder above must contain `02`.
4. Compare the file `report_descriptor` with the table below. This is optional, but
   protects other mice that use the same ID.

The report descriptor of the receiver's interface 2 declares these reports (**tested**).
The lengths include the report number:

| Report | Length | Direction | Use |
| --- | --- | --- | --- |
| `0x01` | 2 | From the mouse | System keys |
| `0x02` | 3 | From the mouse | Media, browser and application keys |
| `0x03` | 5 | From the mouse | [Messages](#7-messages-from-the-mouse) |
| `0x04` | 52 | Feature | [DPI](#51-dpi-report-0x04) |
| `0x05` | 13 | Feature | [Power](#52-power-report-0x05) |
| `0x06` | 9 | Feature | [Polling](#53-polling-report-0x06) |
| `0x07` | 8 | Feature | Not used here. X11: wake-up mode |
| `0x08` | 59 | Feature | [Buttons](#54-button-report-0x08) |
| `0x09` | 64 | Feature | [One part of a macro](#55-macro-report-0x09) |
| `0x0a` | 8 | Feature | Probably a reset, see [Open questions](#13-open-questions) |
| `0x0b` | 8 | Feature | Not used here. X11: version number |
| `0x0c` | 6 | Feature | [Set in use](#9-sets-of-settings) |
| `0x10` | 8 | Feature | **Never use it.** Firmware update mode |
| `0xa0` | 8 | Feature | [Access for reading](#6-reading-settings) |
| `0x22`–`0x2e` | 4–132 | Feature | Unknown. Do not use them |

This driver configures a mouse when the lengths of reports `0x04`, `0x05`, `0x06` and
`0x08` match. Macros also need `0x09`, and reading needs `0xa0`.

Some receivers may declare only `0x04`, `0x06` and `0x08`. This driver then leaves out the
power report, sends `00 01` in bytes 3 and 4 of the DPI report, and offers no reading. The
receiver that was tested for these notes had all reports.

#### Access

Normally only root may open `/dev/hidraw…`. This udev rule gives access to the person who
is logged in. Save it as `/etc/udev/rules.d/71-tanto-t4.rules` and reconnect the mouse:

```text
ACTION!="add|change", GOTO="tanto_t4_end"
SUBSYSTEM!="hidraw", GOTO="tanto_t4_end"
SUBSYSTEMS=="usb", ATTRS{idVendor}=="1d57", ATTRS{idProduct}=="300[56]", ENV{.TANTO_T4_USB}="1"
ENV{.TANTO_T4_USB}=="1", SUBSYSTEMS=="usb", ATTRS{bInterfaceNumber}=="02", TAG+="uaccess"
LABEL="tanto_t4_end"
```

#### Transfers

Open the file for reading and writing. There are three operations:

| Operation | How |
| --- | --- |
| Write a Feature Report | `ioctl` with `HIDIOCSFEATURE(length)`, the number `0xC0004806 + length × 65536` |
| Read a Feature Report | `ioctl` with `HIDIOCGFEATURE(length)`, the number `0xC0004807 + length × 65536`. Put the report number in the first byte of the buffer |
| Receive a message | An ordinary `read`. `poll` tells when there is one |

`length` is the full length from the table, with the report number. Every program that
opens the file gets its own copy of the messages. Use a lock, such as `flock`, so that two
programs do not write at the same time.

### Bluetooth

The settings use the service `0000fee0-0000-1000-8000-00805f9b34fb`. The short numbers
below stand in place of `fee0` in that UUID:

| Characteristic | Properties | Use |
| --- | --- | --- |
| `0xfee1` | Read | Only a counter, see [Reading settings](#over-bluetooth-1) |
| `0xfee2` | Write without response | Accepts commands, but none are known. **Do not guess them** |
| `0xfee3` | Write | Takes the reports, with the report number, in one piece |
| `0xfee4` | Notify | Sends the messages, without the leading `03` |
| `0xfee5` | Indicate | Unknown |

On Linux, use BlueZ over the system D-Bus, under the name `org.bluez`. No special
permission is needed:

1. Call `GetManagedObjects` on `/`. Find the `org.bluez.Device1` that is paired and
   connected, with the name and the ID of the mouse. Its `Modalias` contains
   `v045Ep0040d`.
2. Find the service, whose `Device` is that object, and then the two characteristics,
   whose `Service` is the service.
3. Listen for `PropertiesChanged` on the `0xfee4` characteristic and call `StartNotify` on
   it. Messages arrive as its property `Value`.
4. Call `WriteValue` on the `0xfee3` characteristic with the report and the option
   `type` = `request`, so that a lost connection is reported as an error.

Over Bluetooth the mouse offers no Feature Reports, so `/dev/hidraw…` cannot be used
(**tested**).

DPI, power, button and macro reports work (**tested**). The polling report has no effect:
the mouse confirms it, but always sends about 133 movement reports per second. That
matches the 7.5 ms interval of the Bluetooth connection. Leave the report out, as the
Windows app does.

## 4. Writing settings

1. Throw away messages that are already waiting, so that an old receipt is not taken for a
   new one.
2. Send the report.
3. Wait up to 1 second for the receipt `03 10 50 status id`. `id` is the number of the
   report. Status `00` means accepted, anything else rejected.
4. Wait 500 ms before the next report.

This driver sends the blocks in the order DPI, power, polling, buttons, macros.

A missing receipt does not mean that the settings were lost (**tested**):

- The receiver sometimes loses the report, part of a macro or the receipt.
- A moving mouse often overwrites its receipt with movement data. It sent `03 10 0b 00 fd`
  instead of `03 10 50 00 06`. About half of the receipts were lost this way over the
  receiver, and most of those reports had been stored.

So when the receipt is missing, [read the report back](#6-reading-settings), and send it
again if it was not stored. Sending the same report twice does no harm. This driver tries
up to five times. The Windows app tries up to ten times over the receiver, 500 ms apart
(**app**).

If the mouse sends nothing at all, not even its battery level, it hibernates, is switched
off or is out of range. See [Sleep and hibernation](#8-sleep-and-hibernation).

## 5. The reports

All reports start the same way:

| Byte | Content |
| --- | --- |
| 0 | Number of the report |
| 1 | A fixed length value. It is not always the real length, so copy it from the tables |
| 2 | Number of the set, always `01`. In a macro report, number of the macro |

The column **Default** shows the value in this driver's default profile, *Main*, whose
reports are those of the Windows app. Together, the values form a complete report that the
mouse accepts (**tested**).

For bytes marked as *light*, the meaning is known from the X11. This mouse has no lights.
Always send the default for these and for unknown bytes.

### 5.1 DPI report, `0x04`

| Byte | Default | Content |
| --- | --- | --- |
| 0–2 | `04 38 01` | Start of the report |
| 3 | `00` | Angle snapping: `01` on, `00` off |
| 4 | `01` | Jitter control, also called ripple control: `01` on, `00` off |
| 5 | `7f` | Stages that are on. Bit 0 is stage 1 and bit 6 is stage 7 |
| 6–7 | `00 00` | X11: for values above 12,000 DPI |
| 8–14 | `12 25 38 4b 70 a9 8d` | [DPI code](#101-dpi-codes) of stages 1–7 |
| 15 | `00` | An eighth stage, not used |
| 16–22 | `00 00 00 00 00 00 01` | High flag of stages 1–7: `01` above 10,000 DPI, otherwise `00` |
| 23 | `00` | High flag of the eighth stage |
| 24 | `02` | Stage to switch to, `01`–`07`. It must be on |
| 25–27 | `ff 00 00` | Light: color of stage 1, as red, green and blue |
| 28–30 | `00 ff 00` | Light: color of stage 2 |
| 31–33 | `00 00 ff` | Light: color of stage 3 |
| 34–36 | `00 ff ff` | Light: color of stage 4 |
| 37–39 | `ff ff 00` | Light: color of stage 5 |
| 40–42 | `ff 00 ff` | Light: color of stage 6 |
| 43–45 | `ff ff ff` | Light: color of stage 7 |
| 46–48 | `ff ff ff` | Light: color of the eighth stage |
| 49 | `01` | Light: how a change of stage is shown |
| 50–51 | `11 d5` | Checksum |

Source: **tested** for bytes 3–5, 8–14, 16–22 and 24.

- At least one stage must be on. The DPI button skips the stages that are off, but they
  keep their value.
- Every DPI report switches the mouse to the stage in byte 24. To keep the current stage,
  remember the last [stage message](#7-messages-from-the-mouse), or read the report first.
- There is no separate command for switching the stage. Send the whole report with another
  byte 24.

#### Example: DPI

Stage 1 is set to 400 DPI and used at once, and stage 7 is switched off. The rest is
as in Main.

```text
04 38 01 00 01 3f 00 00 09 25 38 4b 70 a9 8d 00
00 00 00 00 00 00 01 00 01 ff 00 00 00 ff 00 00
00 ff 00 ff ff ff ff 00 ff 00 ff ff ff ff ff ff
ff 01 11 8b
```

| Byte | Value | Why |
| --- | --- | --- |
| 5 | `3f` | `7f` without bit 6, which is stage 7 |
| 8 | `09` | The code of 400 DPI |
| 24 | `01` | Stage 1 |
| 50–51 | `11 8b` | The new sum of bytes 3–49 |

### 5.2 Power report, `0x05`

| Byte | Default | Content |
| --- | --- | --- |
| 0–2 | `05 0f 01` | Start of the report |
| 3 | `00` | Light: effect |
| 4 | `03` | High half: upper part of the hibernation time. Low half: speed of the light, always `3` |
| 5 | `a8` | High half: lower part of the hibernation time. Low half: brightness of the light, always `8` |
| 6–8 | `00 00 ff` | Light: color, as red, green and blue |
| 9 | `01` | Sleep time, in units of 30 seconds: `01`–`3c`, which is 30 seconds to 30 minutes |
| 10 | `04` | Debounce time, in units of 2 ms: `02`–`19`, which is 4 to 50 ms |
| 11–12 | `01 af` | Checksum |

Source: **tested** for the three times.

The hibernation time is a number of minutes, 1–60. Its two hexadecimal digits are in
two different bytes: 30 minutes are `1e`, so byte 4 is `13` and byte 5 is `e8`. The default
is `0a`, 10 minutes. [Section 8](#8-sleep-and-hibernation) explains how the times work
together.

*Debounce* is how long the mouse ignores a button after a click, so that a worn switch does
not click twice.

#### Example: power

Sleep 10 minutes, hibernation 30 minutes and debounce 8 ms:

```text
05 0f 01 00 13 e8 00 00 ff 14 04 02 12
```

| Byte | Value | Why |
| --- | --- | --- |
| 4 | `13` | `1` from the 30 minutes `1e`, and the fixed `3` |
| 5 | `e8` | `e` from the 30 minutes `1e`, and the fixed `8` |
| 9 | `14` | 20 × 30 seconds |
| 10 | `04` | 4 × 2 ms |
| 11–12 | `02 12` | `00 + 13 + e8 + 00 + 00 + ff + 14 + 04` |

### 5.3 Polling report, `0x06`

| Byte | Default | Content |
| --- | --- | --- |
| 0–2 | `06 09 01` | Start of the report |
| 3 | `01` | Milliseconds between two movement reports: `01` for 1000 Hz, `02` for 500 Hz, `04` for 250 Hz, `08` for 125 Hz |
| 4 | `fe` | Byte 3 with all bits inverted, which is `ff` minus byte 3 |
| 5–8 | `00 00 00 00` | Always zero |

Source: **tested** over the cable and the receiver. At 125, 250, 500 and 1000 Hz, the mouse
sent 120, 247, 492 and 940 reports per second while it was moved. Over Bluetooth the report
[has no effect](#bluetooth).

This report has no checksum. Byte 4 takes its place.

#### Example: polling

500 Hz:

```text
06 09 01 02 fd 00 00 00 00
```

### 5.4 Button report, `0x08`

After the start, each of 18 slots has three bytes: an action code and two parameters.

| Byte | Default | Slot and its button |
| --- | --- | --- |
| 0–2 | `08 3b 01` | Start of the report |
| 3–5 | `02 00 00` | 0: left button |
| 6–8 | `03 00 00` | 1: right button |
| 9–11 | `04 00 00` | 2: wheel click |
| 12–14 | `0d 00 00` | 3: not used by this mouse |
| 15–17 | `3c 00 00` | 4: not used. Leave the code `3c`, see below |
| 18–20 | `0d 00 00` | 5: DPI button |
| 21–23 | `01 00 00` | 6: forward side button |
| 24–26 | `01 00 00` | 7: back side button |
| 27–29 | `3c 00 00` | 8: not used. Leave the code `3c` |
| 30–50 | `01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00` | 9–15: not used |
| 51–53 | `0a 00 00` | 16: not used |
| 54–56 | `09 00 00` | 17: not used |
| 57–58 | `00 b7` | Checksum |

Source: **tested**. A different key was put in each unused slot, and no button sent it.

- The codes are listed in [section 10.2](#102-button-actions).
- The Windows app writes the action of the DPI button to slot 3, which the mouse ignores.
  It has to be in slot 5.
- `3c` is the code of a mode button on the X11, whose firmware protects it. This mouse
  has no such button in the report. Its own **mode** button, on the bottom, changes the
  Bluetooth device and cannot be programmed.
- Always keep one button on left click (`02 00 00`). The mouse cannot be used well without
  one, and the Windows app does not allow it either.

#### Example: buttons

The forward side button goes forward, and the back side button sends Ctrl+Shift+T:

```text
08 3b 01 02 00 00 03 00 00 04 00 00 0d 00 00 3c
00 00 0d 00 00 06 00 00 11 03 17 3c 00 00 01 00
00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00
01 00 00 0a 00 00 09 00 00 00 e6
```

| Byte | Value | Why |
| --- | --- | --- |
| 21–23 | `06 00 00` | Forward |
| 24–26 | `11 03 17` | `11` for a shortcut, `03` for Ctrl and Shift, `17` for the key T |
| 57–58 | `00 e6` | The new sum of bytes 3–56 |

### 5.5 Macro report, `0x09`

The mouse stores and plays macros itself. Each button has room for one macro. A macro that
is used by two buttons is stored twice.

To put a macro on a button:

1. Send the button report with the action `12 00 number` for the button. `number` is
   the slot of the button plus 1.
2. Send the macro report with the same number in byte 2.

| Byte | Content |
| --- | --- |
| 0–1 | `09 83` |
| 2 | Number of the macro: the slot of its button plus 1 |
| 3 | When to stop: `00` after a number of times, `01` when any mouse button is pressed, `02` when the button is released |
| 4–6 | Light: color, as red, green and blue. Always `00 00 00` |
| 7 | How many times to play it, `01`–`ff`. Send `01` unless byte 3 is `00` |
| 8–27 | Name, as UTF-8 text, filled up with zeros. The mouse does not use it |
| 28 | Number of steps, at most 50 |
| 29–128 | The steps, two bytes each, filled up with zeros |
| 129–130 | Checksum |

Source: **tested** over the cable, the receiver and Bluetooth. The stop modes and the
timing were measured over the receiver only.

#### Steps

A step presses or releases one key, and then waits:

| Byte of the step | Content |
| --- | --- |
| First, bit 7 | 0 to press the key, 1 to release it |
| First, bits 0–6 | Time to wait after it, in units of 10 ms, at least 1 |
| Second | [Key code](#103-keys) |

For a longer wait, up to 25.4 seconds, add a step with the key code `03`. Its first byte is
a number of 200 ms units, 1–127. There can be several of them.

This driver handles a wait above 1270 ms like the Windows app: the remainder after
dividing by 200 ms stays in the step, and the rest goes to a wait step after it. The app
always sets bit 0 of a wait, so it can only send odd numbers. The mouse accepts all of them
(**tested**).

Release every key that was pressed. Otherwise the computer takes it as held. The mouse
plays macros about 4% too fast: 1000 ms take 960 ms.

#### Example: macro

Ctrl+C on the back side button, then 1.5 seconds of waiting, played twice. The name is
*Copy*. The back side button is slot 7, so its action in the button report is `12 00 08`,
and the macro has the number 8:

| Step | Bytes | Meaning |
| --- | --- | --- |
| 1 | `01 e0` | Press left Ctrl, wait 10 ms |
| 2 | `01 06` | Press C, wait 10 ms |
| 3 | `81 06` | Release C, wait 10 ms |
| 4 | `8a e0` | Release left Ctrl, wait 100 ms |
| 5 | `07 03` | Wait 7 × 200 ms |

The whole report:

```text
09 83 08 00 00 00 00 02 43 6f 70 79 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 05 01 e0 01
06 81 06 8a e0 07 03 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 04 85
```

`43 6f 70 79` is the name, and `05` before the steps is their number.

#### Sending a macro

Over Bluetooth, all 131 bytes go in one write.

Over USB a Feature Report `0x09` has only 64 bytes, so the macro is divided into three
parts. Leave out the first three bytes of the report. The other 128 bytes are sent as 60,
60 and 8 bytes:

| Byte of a part | Content |
| --- | --- |
| 0 | `09` |
| 1 | `40`. Over the receiver, the last part has `0c`, the number of bytes it uses |
| 2 | Number of the macro |
| 3 | Number of the part: `00`, `01` or `02` |
| 4–63 | The next 60 bytes, filled up with zeros |

Wait 200 ms between two parts. The mouse sends one receipt, after the last part. Over the
receiver, the three parts of the example are:

```text
09 40 08 00 00 00 00 00 02 43 6f 70 79 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 05 01 e0
01 06 81 06 8a e0 07 03 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

```text
09 40 08 01 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

```text
09 0c 08 02 00 00 00 00 00 00 04 85 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

Over the cable only one byte is different: the second byte of the last part is `40`.

The receiver sometimes loses a part: 2 of 28 macros were rejected with status 1
(**tested**). The mouse then keeps the previous macro, and sending all three parts again
works.

## 6. Reading settings

Over the cable and the receiver, the mouse returns a report only after it was asked for
access, and only once for each request (**tested**). Without that, every read ends with an
error after 5 seconds. Fury's Windows app never reads the settings.

1. Write the Feature Report `a0 id length 00 number 00 00 00`:

   | Report | Request |
   | --- | --- |
   | DPI | `a0 04 38 00 01 00 00 00` |
   | Power | `a0 05 0f 00 01 00 00 00` |
   | Polling | `a0 06 09 00 01 00 00 00` |
   | Buttons | `a0 08 3b 00 01 00 00 00` |
   | Macro 8 | `a0 09 83 00 08 00 00 00` |

   `number` is the set, always `01`, and for a macro the number of the macro.
2. Read Feature Report `0xa0`, 8 bytes, until its second byte is `01`. Ask every 50 ms, for
   up to one second. Over the receiver it takes about 0.2 seconds. **Do not send the
   request again meanwhile.**
3. Read the report, with its full length from [section 1](#1-how-it-works). A macro
   comes in one piece of 131 bytes.

The answer has the same layout as a written report, with these differences (**tested**):

- Over the receiver, byte 1 is 2 higher.
- The checksum of a macro has the low byte first.
- A macro that was never stored has only `ff` after its number.

Always check the report number, the length, the set or macro number and the checksum.

#### Example: reading

The power report of a mouse, read over the receiver:

```text
write  a0 05 0f 00 01 00 00 00
read   a0 01 …
read   05 11 01 00 33 c8 00 00 ff 3c 04 02 3a
```

| Byte | Value | Meaning |
| --- | --- | --- |
| 1 | `11` | `0f` + 2, because of the receiver |
| 4–5 | `33 c8` | Hibernation: `3` and `c` make `3c`, 60 minutes |
| 9 | `3c` | Sleep: 60 × 30 seconds, 30 minutes |
| 10 | `04` | Debounce: 4 × 2 ms |
| 11–12 | `02 3a` | `00 + 33 + c8 + 00 + 00 + ff + 3c + 04` |

#### When the receiver returns something else

The receiver keeps answers that nobody read, and returns them later, also when another
report was asked for. Requests that overlap confuse it: it then returns set 2, or data that
is no report at all, for as long as it is asked (**tested**). This order avoids both:

1. Before a request, read `0xa0`. If it grants access although nothing was requested, an
   old answer is waiting. Read the report and throw it away. Repeat this until access is
   not granted, at most five times.
2. Send one request, and wait for access as above.
3. If the answer is wrong, leave the receiver alone for 3 seconds, then start again.

### Over Bluetooth

The settings cannot be read (**tested**). `0xfee1` is the only characteristic of the
service that can be read. It holds ten bytes: a counter that goes up with every read, eight
zeros and the counter again. The Windows app for the Attack Shark R1, which has the same
Bluetooth ID, asks for the settings by writing `a0 08 00 00 00 00 00 00` to `0xfee3`. This
mouse accepts that, but sends no answer.

## 7. Messages from the mouse

The mouse sends these on its own. They have five bytes. Over Bluetooth, the first one is
missing. `10` is the same in all of them; on the X11, this byte tells the model of the
mouse.

| Bytes | Meaning | Source |
| --- | --- | --- |
| `03 10 10 stage 00` | A button changed the DPI stage, 1–7. Not sent when a DPI report changes it, tested over the cable | Tested |
| `03 10 20 rate …` | The polling rate changed. Not sent when the computer changes the rate. The last byte is unknown | App |
| `03 10 40 state percent` | Battery level, 0–100. State 1: not charging, 2: full, 3: charging | Tested, except state 2 |
| `03 10 50 status id` | Receipt for the report `id`. Status 0: accepted, 1: rejected | Tested |
| `03 10 80 set-1 00` | A button switched to another [set](#9-sets-of-settings) | Tested |

The battery level comes every two seconds over the cable, every two to four over the
receiver and every five over Bluetooth, without being asked for. It is an estimate that can
change by a few percent when the mouse is switched on.

Ignore all other messages. While the mouse moves, some messages contain movement data
instead, such as `03 10 0b 00 fd`.

#### Example: messages

| Bytes | Meaning |
| --- | --- |
| `03 10 10 04 00` | Stage 4 is in use |
| `03 10 40 03 59` | 89 percent, charging |
| `03 10 50 00 08` | The button report was accepted |
| `03 10 50 01 09` | A macro was rejected |

## 8. Sleep and hibernation

A mouse that is not moved first sleeps and then hibernates. The sleep time counts from the
last movement, and the hibernation time from the start of sleep. With 2 minutes of sleep
and 1 minute of hibernation, the mouse hibernated after 3 minutes (**tested**). The sleep
time can therefore be the longer one.

| State | 2.4 GHz receiver | Bluetooth |
| --- | --- | --- |
| Asleep | A battery message every 4 s instead of 2 s. A setting was confirmed after 2.5 s | A battery message every 5 s, as before |
| Hibernating | No messages, and settings are not confirmed | Disconnected |

Moving the mouse wakes it, and it then sends its battery level at once. A driver can wait
for that message to send settings that the mouse missed. A setting that is sent to a
sleeping mouse over the receiver wakes it too. It then stayed awake for seven minutes,
until it was moved.

Over the cable the mouse kept sending its battery level every 2 s for 4½ minutes without
movement, with 2 minutes of sleep and 1 minute of hibernation. It did not hibernate. It was
charging at the time.

This was measured on a mouse with sleep at 30 seconds and hibernation at 1 and 2 minutes,
and over the receiver also with sleep at 2 minutes and hibernation at 1 minute.

## 9. Sets of settings

The mouse stores five sets and can switch between them. This driver and the Windows app use
only set 1, and a driver can ignore the others. The sets have no connection to the
**mode** button on the bottom, which changes the Bluetooth device: with three sets turned
on, two Bluetooth devices both used set 1 (**tested**).

The following was **tested** over the receiver with sets 1 to 3:

- Each set has its own DPI, power, polling and button reports. Byte 2 of a report is the
  set it is written to.
- The Feature Report `0c 0a set ~set count ~count` switches to a set and says how many
  there are. `~` means all bits inverted, so `0c 0a 02 fd 03 fc` switches to set 2 of 3.
- Reading report `0x0c`, with the request `a0 0c 0a 00 01 00 00 00`, returned
  `0c 0c 01 01 fe 01`. The fourth byte is the set in use, followed by its inverse and by the
  number of sets.
- The button action `34 00 00` switches to the next set, and from the last one to set 1.
  A set whose buttons do not have this action cannot be left with the mouse. The mouse
  then sends `03 10 80 set-1 00`.
- Writing the polling report to a set that is not in use also replaces its DPI, power and
  button reports with those of the set in use. Write it before the others.
- When the computer switches back to set 1, the mouse keeps using the DPI, power and
  polling settings of the previous set. Sending `0x0c` a second time did not reliably fix
  this. Writing the DPI report to set 1 did. Switching with a button works at once.

All five sets can be read. Those that were never written had default values. Writing to sets
4 and 5, switching over the cable, and whether each set can have its own macros were not
tested.

## 10. Code tables

### 10.1 DPI codes

The mouse takes 50–10,000 DPI in steps of 50, and 10,100–12,000 DPI in steps of 100.
The values are from the Windows app. Of them, 50, 200, 800, 1600, 2400, 3200, 4800, 7200,
10,500 and 12,000 DPI were **tested** by feel, not measured.

To find a code, take the row with the next lower DPI value and go right by the rest. The
code of 1250 DPI is in the row 1050, in the column +200: `1d`.

| DPI | +0 | +50 | +100 | +150 | +200 | +250 | +300 | +350 | +400 | +450 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 50 | `01` | `02` | `03` | `04` | `05` | `06` | `08` | `09` | `0a` | `0b` |
| 550 | `0c` | `0e` | `0f` | `10` | `11` | `12` | `13` | `15` | `16` | `17` |
| 1050 | `18` | `19` | `1b` | `1c` | `1d` | `1e` | `1f` | `20` | `22` | `23` |
| 1550 | `24` | `25` | `26` | `27` | `29` | `2a` | `2b` | `2c` | `2d` | `2f` |
| 2050 | `30` | `31` | `32` | `33` | `34` | `36` | `37` | `38` | `39` | `3a` |
| 2550 | `3b` | `3d` | `3e` | `3f` | `40` | `41` | `43` | `44` | `45` | `46` |
| 3050 | `47` | `48` | `4a` | `4b` | `4c` | `4d` | `4e` | `4f` | `51` | `52` |
| 3550 | `53` | `54` | `55` | `57` | `58` | `59` | `5a` | `5b` | `5c` | `5e` |
| 4050 | `5f` | `60` | `61` | `62` | `63` | `65` | `66` | `67` | `68` | `69` |
| 4550 | `6b` | `6c` | `6d` | `6e` | `6f` | `70` | `72` | `73` | `74` | `75` |
| 5050 | `76` | `77` | `79` | `7a` | `7b` | `7c` | `7d` | `7f` | `80` | `81` |
| 5550 | `82` | `83` | `84` | `86` | `87` | `88` | `89` | `8a` | `8b` | `8d` |
| 6050 | `8e` | `8f` | `90` | `91` | `93` | `94` | `95` | `96` | `97` | `98` |
| 6550 | `9a` | `9b` | `9c` | `9d` | `9e` | `9f` | `a1` | `a2` | `a3` | `a4` |
| 7050 | `a5` | `a7` | `a8` | `a9` | `aa` | `ab` | `ac` | `ae` | `af` | `b0` |
| 7550 | `b1` | `b2` | `b3` | `b5` | `b6` | `b7` | `b8` | `b9` | `bb` | `bc` |
| 8050 | `bd` | `be` | `bf` | `c0` | `c2` | `c3` | `c4` | `c5` | `c6` | `c7` |
| 8550 | `c9` | `ca` | `cb` | `cc` | `cd` | `cf` | `d0` | `d1` | `d2` | `d3` |
| 9050 | `d4` | `d6` | `d7` | `d8` | `d9` | `da` | `db` | `dd` | `de` | `df` |
| 9550 | `e0` | `e1` | `e3` | `e4` | `e5` | `e6` | `e7` | `e8` | `ea` | `eb` |

Above 10,000 DPI, the stage also needs its high flag:

| DPI | +0 | +100 | +200 | +300 | +400 | +500 | +600 | +700 | +800 | +900 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10100 | `76` | `77` | `79` | `7a` | `7b` | `7c` | `7d` | `7f` | `80` | `81` |
| 11100 | `82` | `83` | `84` | `86` | `87` | `88` | `89` | `8a` | `8b` | `8d` |

One unit is about 42.5 DPI, and the high flag doubles it: `76` is 5050 DPI, or
10,100 DPI with the flag. Use the table, because the rounding is not the same everywhere.

### 10.2 Button actions

The first column is what goes into the slot of a button. The last one is the number of the
action in a [`.pro` file](#11-files-of-the-windows-app).

| Bytes | Action | In a `.pro` file |
| --- | --- | --- |
| `01 00 00` | Disabled | `00` |
| `02 00 00` | Left click | `01` |
| `03 00 00` | Right click | `02` |
| `04 00 00` | Middle click | `03` |
| `06 00 00` | Forward | `04` |
| `05 00 00` | Back | `05` |
| `0d 00 00` | Cycle DPI | `06` |
| `0e 00 00` | Increase DPI | `07` |
| `0f 00 00` | Decrease DPI | `08` |
| `07 00 00` | Double click | `09` |
| `08 00 00` | Repeated click | `0a` |
| `09 00 00` | Scroll up | `0b` |
| `0a 00 00` | Scroll down | `0c` |
| `0b 00 00` | Wheel tilt left | `0d` |
| `0c 00 00` | Wheel tilt right | `0e` |
| `11 modifiers key` | Custom shortcut | `10` |
| `12 00 number` | Macro | `11` |
| `10 00 code` | Temporary DPI | `16` |
| `11 01 1b` | Cut (Ctrl+X) | `20` |
| `11 01 06` | Copy (Ctrl+C) | `21` |
| `11 01 19` | Paste (Ctrl+V) | `22` |
| `11 01 12` | Open (Ctrl+O) | `23` |
| `11 01 16` | Save (Ctrl+S) | `24` |
| `11 01 09` | Find (Ctrl+F) | `25` |
| `11 01 1c` | Redo (Ctrl+Y) | `26` |
| `11 01 1d` | Undo (Ctrl+Z) | `27` |
| `11 01 04` | Select all (Ctrl+A) | `28` |
| `11 01 13` | Print (Ctrl+P) | `29` |
| `11 04 3d` | Close window (Alt+F4) | `2a` |
| `11 04 2b` | Switch window (Alt+Tab) | `2b` |
| `11 08 07` | Show desktop (Meta+D) | `2c` |
| `11 04 3b` | Run dialog (Alt+F2) | `2d` |
| `11 08 0f` | Lock screen (Meta+L) | `2e` |
| `11 0a 16` | Screenshot (Meta+Shift+S) | `32` |
| `15 00 00` | Open media player | `40` |
| `18 00 00` | Play / pause | `41` |
| `19 00 00` | Stop media | `42` |
| `16 00 00` | Previous track | `43` |
| `17 00 00` | Next track | `44` |
| `1b 00 00` | Volume up | `45` |
| `1c 00 00` | Volume down | `46` |
| `1a 00 00` | Mute | `47` |
| `25 00 00` | Browser home | `50` |
| `11 03 12` | Browser bookmarks (Ctrl+Shift+O) | `51` |
| `20 00 00` | Browser forward | `52` |
| `21 00 00` | Browser back | `53` |
| `22 00 00` | Stop page load | `54` |
| `24 00 00` | Refresh browser | `55` |
| `26 00 00` | Browser search | `56` |
| `1e 00 00` | Open email | `57` |
| `1d 00 00` | Open calculator | `58` |
| `23 00 00` | Open file manager | `59` |

Source: **tested** over the receiver: the mouse sent the expected events. Only *Disabled* was
not part of that test.

Notes:

- **Shortcuts** have the code `11`, then the modifiers, then a [key](#103-keys). The
  modifiers are the sum of 1 for Ctrl, 2 for Shift, 4 for Alt and 8 for Meta, the Windows
  key. With the key `00`, only the modifiers are sent. Any other shortcut can be made the
  same way.
- **Macro**: `number` is the slot of the button plus 1. See
  [section 5.5](#55-macro-report-0x09).
- **Temporary DPI** applies while the button is held. The Windows app calls it the sniper
  button and always sends `03`, 150 DPI. 150, 800 and 1600 DPI were tested. There is no
  known place for the high flag, so the limit is 10,000 DPI.
- **Repeated click** sends left clicks while the button is held, one every 77 ms. Other
  values in the last two bytes change nothing (**tested**).
- **Run dialog**: the Windows app sends Meta+R, `11 08 15`, for action `2d`. Linux
  desktops use Alt+F2.
- The unused slots have the code `3c`, which is action `79` in a `.pro` file. `34`
  switches [sets](#9-sets-of-settings). Other codes are unknown. Do not try them.

### 10.3 Keys

Shortcuts and macros use the usage codes of the HID standard, page 7, *Keyboard/Keypad*.
The names are those of the US layout: on another layout, code `1c` is the key at the
place of the US key Y.

| Code | Key | Code | Key | Code | Key | Code | Key |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `04` | A | `20` | 3 | `3d` | F4 | `59` | Keypad 1 |
| `05` | B | `21` | 4 | `3e` | F5 | `5a` | Keypad 2 |
| `06` | C | `22` | 5 | `3f` | F6 | `5b` | Keypad 3 |
| `07` | D | `23` | 6 | `40` | F7 | `5c` | Keypad 4 |
| `08` | E | `24` | 7 | `41` | F8 | `5d` | Keypad 5 |
| `09` | F | `25` | 8 | `42` | F9 | `5e` | Keypad 6 |
| `0a` | G | `26` | 9 | `43` | F10 | `5f` | Keypad 7 |
| `0b` | H | `27` | 0 | `44` | F11 | `60` | Keypad 8 |
| `0c` | I | `28` | Enter | `45` | F12 | `61` | Keypad 9 |
| `0d` | J | `29` | Esc | `46` | Print Screen | `62` | Keypad 0 |
| `0e` | K | `2a` | Backspace | `47` | Scroll Lock | `63` | Keypad . |
| `0f` | L | `2b` | Tab | `48` | Pause | `64` | Extra key next to left Shift |
| `10` | M | `2c` | Space | `49` | Insert | `65` | Menu |
| `11` | N | `2d` | - | `4a` | Home | `68` | F13 |
| `12` | O | `2e` | = | `4b` | Page Up | `69` | F14 |
| `13` | P | `2f` | \[ | `4c` | Delete | `6a` | F15 |
| `14` | Q | `30` | \] | `4d` | End | `6b` | F16 |
| `15` | R | `31` | \\ | `4e` | Page Down | `6c` | F17 |
| `16` | S | `33` | ; | `4f` | Right | `6d` | F18 |
| `17` | T | `34` | ' | `50` | Left | `6e` | F19 |
| `18` | U | `35` | \` | `51` | Down | `6f` | F20 |
| `19` | V | `36` | , | `52` | Up | `70` | F21 |
| `1a` | W | `37` | . | `53` | Num Lock | `71` | F22 |
| `1b` | X | `38` | / | `54` | Keypad / | `72` | F23 |
| `1c` | Y | `39` | Caps Lock | `55` | Keypad \* | `73` | F24 |
| `1d` | Z | `3a` | F1 | `56` | Keypad - |  |  |
| `1e` | 1 | `3b` | F2 | `57` | Keypad + |  |  |
| `1f` | 2 | `3c` | F3 | `58` | Keypad Enter |  |  |

Macros can also use these:

| Code | Key | Code | Key | Code | Key | Code | Key |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `f1` | Left click | `f5` | Forward button | `e3` | Left Meta | `e7` | Right Meta |
| `f2` | Right click | `e0` | Left Ctrl | `e4` | Right Ctrl |  |  |
| `f3` | Middle click | `e1` | Left Shift | `e5` | Right Shift |  |  |
| `f4` | Back button | `e2` | Left Alt | `e6` | Right Alt |  |  |

Keys `04`–`e7` are accepted in macros, and `f1`–`f5` are the mouse buttons.

A driver that records macros gets other numbers from Linux, such as 46 for C. The kernel
translates between the two in `drivers/hid/hid-input.c`. The list for this driver is
`LINUX_KEYS` in [templates.rs](../crates/tanto-driver/src/templates.rs).

## 11. Files of the Windows app

A driver does not need these files. They are useful for importing and exporting the
profiles of the Windows app.

All numbers have the low byte first. Names are UTF-16 text that ends with a zero, also low
byte first. This was checked with files exported by the app; two of them are in
[tests/data](../crates/tanto-driver/tests/data).

### Macro events

Both files store the events of a macro in the same way, four bytes for each:

| Byte | Content |
| --- | --- |
| 0 | [Key code](#103-keys) |
| 1 | `01` pressed, `02` released |
| 2–3 | Time to wait after it, in milliseconds |

`06 01 0a 00` presses C and waits 10 ms. A macro has at most 46 events.

### `.macro` file

It always has 240 bytes:

| Offset | Content |
| --- | --- |
| `0x0` | Name. The app allows 20 characters |
| `0x34` | Number of events, 4 bytes |
| `0x38` | The events. Unused ones are zero |

### `.pro` file

It always has 32,992 bytes (`0x80e0`). Everything that is not listed here was zero in all
known files.

The name of the profile is at `0x0`, with at most 30 characters. The settings are numbers
of 4 bytes. *Main* is their value in a new profile; values in hexadecimal start with `0x`:

| Offset | Main | Content |
| --- | --- | --- |
| `0x898` | 420 | Unknown |
| `0x89c` | 3 | Unknown |
| `0x8a4` | 6 | Unknown |
| `0x8b4` | 0 | Lift-off distance: 0 for 1 mm, 1 for 2 mm. The app never sends it |
| `0x8c4` | 16 | DPI of stage 1. See below |
| `0x8c8` | 32 | DPI of stage 2 |
| `0x8cc` | 48 | DPI of stage 3 |
| `0x8d0` | 64 | DPI of stage 4 |
| `0x8d4` | 96 | DPI of stage 5 |
| `0x8d8` | 144 | DPI of stage 6 |
| `0x8dc` | 220 | DPI of stage 7 |
| `0x8e4`–`0x8fc` | 16, 32, 48, 64, 96, 144, 220 | A second list of stages. Its use is unknown |
| `0x904` | 1 | Whether stage 1 is on, 0 or 1 |
| `0x908` | 1 | Whether stage 2 is on |
| `0x90c` | 1 | Whether stage 3 is on |
| `0x910` | 1 | Whether stage 4 is on |
| `0x914` | 1 | Whether stage 5 is on |
| `0x918` | 1 | Whether stage 6 is on |
| `0x91c` | 1 | Whether stage 7 is on |
| `0x924` | 8 | Unknown |
| `0x928` | 6 | Unknown |
| `0x92c` | 10 | Hibernation, in minutes |
| `0x930` | 1 | Sleep, in units of 30 seconds |
| `0x934` | 1 | Stage in use. 0 is stage 1 |
| `0x938` | 3 | Polling rate: 0 to 3 for 125, 250, 500 and 1000 Hz |
| `0x940` | 1 | Jitter control, 0 or 1 |
| `0x944` | 0 | Angle snapping, 0 or 1 |
| `0x948` | 1 | Unknown |
| `0x950` | 3 | Unknown |
| `0x954` | 1 | Unknown |
| `0x958` | 4 | Debounce, in units of 2 ms |
| `0x95c` | 0xff0000 | Probably the color of the light in the power report. Colors have red in the lowest byte |
| `0x960`–`0x97c` | 0xff, 0xff00, 0xff0000, 0xffff00, 0xffff, 0xff00ff, 0xffffff, 0xffffff | Probably the eight colors in the DPI report |
| `0x980`–`0x99c` | 0xff, 0xff00, 0xff0000, 0xff00ff, 0xffff, 0xffffff, 0xffffff, 0x80ff | Unknown, looks like more colors |

The DPI of a stage is its place in the list of DPI values: 1–200 stand for 50–10,000 DPI in
steps of 50, and 201–220 for 10,100–12,000 DPI in steps of 100. So 16 is 800 DPI. 0 means
that no value is set.

From `0x9a0` on, there is a record of `0x4f8` bytes for each of 18 buttons. These are not
quite the slots of the button report:

| Record | Action in a new profile | Button |
| --- | --- | --- |
| 0 | `01` | Left button |
| 1 | `02` | Right button |
| 2 | `03` | Wheel click |
| 3 | `06` | DPI button. In the button report it is slot 5 |
| 4 | `79` | Not used |
| 5 | `06` | Not used |
| 6 | `04` | Forward side button |
| 7 | `05` | Back side button |
| 8 | `79` | Not used |
| 9–15 | `00` | Not used |
| 16 | `0c` | Not used |
| 17 | `0b` | Not used |

In each record:

| Offset | Content |
| --- | --- |
| `+0x0` | Number of the record |
| `+0x1` | Action, from [section 10.2](#102-button-actions) |
| `+0x3` | Key of a custom shortcut, action `10` |
| `+0x7` | Modifiers of a custom shortcut |
| `+0x8` | Always `32 02`. Probably unused settings for repeated click |
| `+0xc` | Macro: when to stop, as in byte 3 of the macro report |
| `+0x10` | Macro: name, at most 20 characters |
| `+0x40` | Macro: how many times to play it, 4 bytes |
| `+0x44` | Macro: number of events, 4 bytes |
| `+0x430` | Place of the macro in the list of the app, from 0, or `ff ff ff ff` |
| `+0x434` | Place of the shortcut in the list of the app, or `ff ff ff ff` |
| `+0x440` | Macro: the events |

## 12. Settings without effect

The mouse supports neither lift-off distance nor motion sync. The X11 has the same report
and, according to shops, the same sensor, a PixArt PAW3311. Its
[notes](https://github.com/HarukaYamamoto0/attack-shark-x11-driver/blob/247eda6153bd517e953f7505a133d43f923fe32f/docs/protocols/dpi-protocol.md)
describe both settings in the high half of a byte, and say that the sensor ignores them. The
Tanto T4 accepts and stores both values, but they change nothing (**tested** over the
receiver):

| Setting | Value in the DPI report | Test | Result |
| --- | --- | --- | --- |
| Lift-off at 2 mm | `10` added to byte 3 | Mouse raised by a bank card, about 0.8 mm, where it stops tracking with the normal setting | Still no movement |
| Motion sync | `10` added to byte 4 | Time between movement reports, two rounds with and two without | No difference beyond the variation between rounds |

The motion sync test was done at a moderate speed and cannot rule out a very small effect.
The X11 notes also list a lift-off distance of 0.7 mm, `20` in byte 3, which was not tested.
In the Windows app, the lift-off setting is stored but never sent, and the hidden control
for motion sync has no code behind it.

The other hidden controls of the app do not apply: the mouse has no lights and no button
for switching profiles, and it already wakes up when moved.

## 13. Open questions

- The Windows app sends `0a 0a 01 fe 01 fe 00 00 00 00` and then all settings reports,
  probably for its Reset button (**app**). This driver does not send it. To reset the
  mouse, send the default reports of [section 5](#5-the-reports).
- Whether the temporary DPI can be above 10,000. No place for the high flag is known.
- The use of reports `0x07` and `0x0b` and of those from `0x22` on, and of the Bluetooth
  characteristics `0xfee2` and `0xfee5`.
- Battery state 2 and the polling rate message were not seen on this mouse.
- The unknown values in the `.pro` file.
