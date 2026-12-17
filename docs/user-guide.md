# User guide

How to set up the Fury Tanto T4 Wireless with the app.

**Contents**

- [First steps](#first-steps)
- [Change what a button does](#change-what-a-button-does)
- [Create a macro](#create-a-macro)
- [Set the DPI](#set-the-dpi)
- [Change other settings](#change-other-settings)
- [Undo a change](#undo-a-change)
- [Work with profiles](#work-with-profiles)
- [Move settings to or from the Windows app](#move-settings-to-or-from-the-windows-app)
- [Use the mouse over Bluetooth](#use-the-mouse-over-bluetooth)
- [Troubleshooting](#troubleshooting)
- [Macro code](#macro-code)

You can also do most of this from a terminal or a script, with
[`tantoctl`](tantoctl.md).

## First steps

1. Connect the mouse with the cable, the 2.4 GHz receiver or Bluetooth. Pair Bluetooth in
   the settings of your desktop.
2. Open **Fury Tanto T4**. The app finds the mouse by itself. The top bar shows the
   connection, with a green dot, and the battery level.
3. Change a setting. The app sends it to the mouse after a moment, and the line at the
   bottom says **Saved to the mouse.**

The mouse stores its settings itself. They keep working when the app is closed, and on
other computers.

Over the cable and the receiver, the app first shows what is on the mouse. If that is one
of your profiles, the app shows its name, otherwise **Mouse settings**. Starting the app
changes nothing on the mouse.

If the mouse is connected in several ways, choose one in the top bar. The arrow **↻**
looks for the mouse and reads its settings again.

## Change what a button does

Click the button on the picture of the mouse, or its field on the left, and choose an
action.

| Action | What it does |
| --- | --- |
| **Repeated click** | Sends left clicks while you hold the button, about 13 per second |
| **Temporary DPI** | Changes the pointer speed while you hold the button, for example to aim slowly. Set the DPI below the button |
| **Custom shortcut…** | Presses any of Ctrl, Shift, Alt and Meta together with one key. Meta is the Windows key |
| **Macro** | Plays a [macro](#create-a-macro) |

What a shortcut does depends on your desktop and the program in use.

One button must always be **Left click**. To move it, first set another button to it.

## Create a macro

A macro is a list of up to 46 steps. Each step presses or releases a key or mouse button
and then waits.

1. Click **Macro manager…** and type a name.
2. Add the steps in one of these ways:
   - **Steps:** choose a key or click and press **Add press and release**. Then change, move
     or delete single steps. For Shift+A, move the press of Shift above the one of A.
   - **Record:** press **Start recording**, type, and stop. The recording replaces the
     steps. Shortcuts that your desktop uses itself cannot be recorded.
   - **Code:** type or paste the steps as text. See [Macro code](#macro-code).
3. Click **Keep macro in profile**, then **Done**.
4. Set a mouse button to **Macro**. Below it, choose the macro and how often it runs: a
   number of times, until any mouse button is pressed, or while you hold the button.

If the mouse cannot play a macro, the macro manager says why. Each key that is pressed must
also be released, and very long delays may not fit. The mouse rounds delays to 10 ms and
plays macros about 4% faster than set.

## Set the DPI

The DPI is the speed of the pointer. The mouse has seven stages that you can switch between.

- **Change a stage:** drag its slider, or type a number from 50 to 12,000 below it.
- **Leave out a stage:** clear its checkbox. Its number is kept.
- **Switch the stage:** press the DPI button of the mouse. The app marks the stage in use
  in green.
- **Switch without a DPI button:** if no button changes the DPI, each stage in the app has
  an **Apply** button.

## Change other settings

| Setting | What it does |
| --- | --- |
| **Polling rate** | How often the mouse reports its position. Higher is smoother but uses more battery |
| **Sleep** | How long the mouse waits without movement before it sleeps |
| **Hibernation** | How long it then sleeps before it turns its radio off. Move the mouse to wake it |
| **Debounce** | Stops one press from counting as two clicks. Raise it if that happens |
| **Jitter control** | Smooths out small, shaky movements |
| **Angle snapping** | Straightens movements that are nearly horizontal or vertical |

Pointer speed, acceleration and scrolling belong to your desktop. On KDE Plasma and GNOME,
**Open mouse settings…** under **Pointer** opens the right page.

## Undo a change

Use the arrows in the top bar, or Ctrl+Z to undo and Ctrl+Shift+Z to redo. This also
changes the mouse back. Loading another profile clears the steps.

While you type in a field, the keys undo your typing instead.

To go back to the settings the app came with, choose the profile **Main**.

## Work with profiles

A profile is a file with all settings. The profile list is in the top bar.

- **Save:** click **Save profile…** or press Ctrl+S. "Unsaved" at the bottom means that
  the mouse has your changes, but no file does.
- **Switch:** choose a profile from the list. All its settings are sent to the mouse.
  Choose the same one again to send it again.
- **Open a file:** click **Open / import…** or press Ctrl+O. **Add folder…** adds all
  profiles of a folder to the list.
- **Rename:** click the pencil. The file is renamed too.
- **Remove:** click the trash can. You can take the profile off the list or also move its
  file to the Trash. If it is in use, **Main** is applied instead.

**Main** is built in and cannot be changed or removed. To keep changes to it, save them as
a profile of your own. The app suggests the folder `~/.local/share/tanto-t4/profiles`.

## Move settings to or from the Windows app

- **Profiles:** open a `.pro` file with **Open / import…**. To save one, choose **Export
  for Windows…** in the profile list.
- **Macros:** use **Import .macro…** and **Export .macro…** in the macro manager.

Keep saving your profiles in the app as well, because files for Windows cannot hold
everything:

- Temporary DPI is always 150.
- Only macros that a button uses are included.
- The names of macros are cut after 20 characters.

The app tells you when one of these applies.

## Use the mouse over Bluetooth

Everything works except for two limits of the mouse:

- **The app cannot read the settings.** The ones it shows may differ from those on the
  mouse, and your change may replace others with the ones shown. The app therefore asks
  before the first change. To be safe, first choose the profile that you want on the mouse.
- **The polling rate is always about 133 Hz.** Use the cable or the receiver for a higher
  one.

After a while without movement, the mouse disconnects. Move it, and it connects again.

The **mode** button on the bottom of the mouse switches between two Bluetooth devices. The
settings are the same for both.

## Troubleshooting

### The mouse is not found

The app says **No mouse found.**

- Check that the mouse is switched on and charged.
- Cable: use one that can transfer data, not only charge.
- Receiver: plug it directly into the computer, and move the mouse.
- Bluetooth: pair the mouse in the settings of your desktop first. The app lists only
  paired mice.
- Press **↻**.

### No access to the mouse

The app says **No access to the mouse. Reconnect it.** This happens when the mouse was
plugged in while you installed the app.

Unplug the cable or the receiver and plug it in again. The message goes away by itself. Do
not start the app with `sudo`.

If you built the app yourself, also
[install the access rule](tantoctl.md#no-access-to-the-mouse).

### The mouse is not answering

It is asleep, switched off or too far away. Move it to wake it. The app then sends the
waiting settings by itself.

If the bottom line says **Not applied**, some settings are still waiting. Click **Apply
now**. Over the receiver, a transfer sometimes gets lost. The app tries several times, so
if it still fails, move the receiver closer or use the cable.

**Another program is using the mouse.** means that `tantoctl` or a second window of the app
is sending settings. Try again in a moment.

### The app shows other settings than the mouse has

Over Bluetooth this is normal, because the app [cannot read the
mouse](#use-the-mouse-over-bluetooth). Choose a profile to send all its settings.

Over the cable or the receiver, press **↻**. The app does not replace changes that you have
not saved, so save them first.

### A button does not do what I set

- Look for **Not applied** in the bottom line.
- A shortcut may mean something else on your desktop, or nothing. Press it on the keyboard
  to compare.
- "local only" after an action means that it came from an imported file and the mouse
  does not support it. No button changes are sent until you replace it.
- A button set to **Macro** keeps its old action until you choose a macro below it.

### A macro does not play correctly

- Choose the macro again below the button, so that it is sent again.
- If a program misses keys, use longer delays, such as 50 ms.
- Macros use the key positions of a US keyboard. With another layout, some keys give other
  characters.
- A macro without a name on the mouse is shown with the name of its button. Versions up to
  1.5 did not store names.

### No file window opens

The app says **Install the xdg-desktop-portal of your desktop to choose files.** Install
`xdg-desktop-portal-kde`, `xdg-desktop-portal-gnome` or, for other desktops,
`xdg-desktop-portal-gtk`. Then log out and in again.

### Report a problem

Look through the [open issues](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/issues)
first. If yours is not there,
[open a new one](https://github.com/kbkozlev/Fury-Tanto-T4-Linux/issues/new) with:

- what you did, what you expected and what happened
- the message of the app, word for word
- the version of the app, which the **ⓘ** button shows
- your distribution and desktop, such as Fedora 45 with KDE Plasma
- the connection: cable, receiver or Bluetooth
- what `tantoctl info` prints in a terminal

## Macro code

Use this format to write a macro with a script or an AI assistant, and paste it under
**Code** in the macro manager. Each line is one step with three parts:

```text
press 0xE1 30
press 0x04 50
release 0x04 50
release 0xE1 30
```

This types a capital A. The parts are:

1. `press` or `release`.
2. The key as a code that starts with `0x`.
3. The time to wait after this step in milliseconds, 0–65535.

Comments and other text are not allowed. Empty lines are ignored. The keys are named as on
a US keyboard:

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
