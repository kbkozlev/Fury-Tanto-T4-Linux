//! Pure packet encoding. None of these functions performs hardware I/O.
use crate::profile::{
    CUSTOM_SHORTCUT, DPI_STAGE_COUNT, MACRO, Macro, MacroRepeat, Profile, TEMPORARY_DPI,
    WINDOWS_TEMPORARY_DPI, dpi_index,
};
use crate::templates::{
    ACTIONS, BUTTON_NAMES, DPI_CODES, MACRO_EXTRA_KEYS, MAIN_BUTTONS, MAIN_DPI, MAIN_POWER,
    SHORTCUT_KEYS,
};

pub const WIRED_FEATURE_LENGTHS: [(u8, usize); 4] = [(4, 52), (5, 13), (6, 9), (8, 59)];
#[cfg(all(feature = "linux", target_os = "linux"))]
pub(crate) const LIMITED_RECEIVER_FEATURE_LENGTHS: [(u8, usize); 3] = [(4, 52), (6, 9), (8, 59)];

/// The macro report does not fit in one transfer, so it is sent in parts.
pub const MACRO_REPORT: u8 = 0x09;
pub const MACRO_PART_LENGTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Dpi([u8; 52]),
    Power([u8; 13]),
    Polling([u8; 9]),
    Buttons([u8; 59]),
    Macro([u8; 131]),
}

impl Report {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Dpi(bytes) => bytes,
            Self::Power(bytes) => bytes,
            Self::Polling(bytes) => bytes,
            Self::Buttons(bytes) => bytes,
            Self::Macro(bytes) => bytes,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Dpi(_) => "DPI",
            Self::Power(_) => "Power",
            Self::Polling(_) => "Polling",
            Self::Buttons(_) => "Buttons",
            Self::Macro(_) => "Macro",
        }
    }

    /// The USB transfers of a macro report. The receiver wants the used length in
    /// the last one. Every other report is a single transfer of its own bytes.
    pub fn macro_parts(&self, receiver: bool) -> Option<[[u8; MACRO_PART_LENGTH]; 3]> {
        let Self::Macro(bytes) = self else {
            return None;
        };
        let mut parts = [[0; MACRO_PART_LENGTH]; 3];
        for (index, (part, data)) in parts.iter_mut().zip(bytes[3..].chunks(60)).enumerate() {
            let length = if receiver {
                data.len() + 4
            } else {
                MACRO_PART_LENGTH
            };
            part[..4].copy_from_slice(&[MACRO_REPORT, length as u8, bytes[2], index as u8]);
            part[4..4 + data.len()].copy_from_slice(data);
        }
        Some(parts)
    }
}

pub fn polling_report(rate: u16) -> Result<Report, String> {
    let interval = match rate {
        125 => 8,
        250 => 4,
        500 => 2,
        1000 => 1,
        _ => return Err("Polling rate must be 125, 250, 500, or 1,000 Hz.".into()),
    };
    Ok(Report::Polling([6, 9, 1, interval, !interval, 0, 0, 0, 0]))
}

pub fn decode_wired_dpi_stage(bytes: &[u8]) -> Option<u8> {
    const LAST_STAGE: u8 = DPI_STAGE_COUNT as u8;
    match bytes {
        [0x03, 0x10, 0x10, stage @ 1..=LAST_STAGE, 0] => Some(*stage),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// The mouse sends its battery level every few seconds on every connection.
pub fn decode_battery(bytes: &[u8]) -> Option<Battery> {
    match bytes {
        [0x03, 0x10, 0x40, state, percent @ 0..=100] => Some(Battery {
            percent: *percent,
            charging: *state == 3,
        }),
        _ => None,
    }
}

/// What the mouse reported since the last check. `None` means nothing new.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Updates {
    pub stage: Option<u8>,
    pub battery: Option<Battery>,
}

impl Updates {
    /// Take over what this message reports. Other messages change nothing.
    pub fn read(&mut self, message: &[u8]) {
        self.stage = decode_wired_dpi_stage(message).or(self.stage);
        self.battery = decode_battery(message).or(self.battery);
    }
}

/// Return the settings report ID and firmware status from a receipt.
pub fn decode_write_receipt(bytes: &[u8]) -> Option<(u8, u8)> {
    match bytes {
        [0x03, 0x10, 0x50, status, report_id] => Some((*report_id, *status)),
        _ => None,
    }
}

/// The DPI report that switches the mouse to a stage. It replaces all DPI settings,
/// so it needs the profile that is on the mouse.
pub fn dpi_stage_report(profile: &Profile, stage: u8) -> Result<Report, String> {
    let mut profile = profile.clone();
    profile.active_stage = Some(stage);
    profile.validate()?;
    prepare_dpi(&profile)
}

/// Prepare one settings block using the same encoder as a full profile write. The
/// buttons block is followed by the macros that its buttons play.
pub fn prepare_block(profile: &Profile, report_id: u8) -> Result<Vec<Report>, String> {
    profile.validate()?;
    let report = match report_id {
        0x04 => prepare_dpi(profile)?,
        0x05 => prepare_power(profile),
        0x06 => polling_report(profile.polling_hz.unwrap_or(1000))?,
        0x08 => {
            let mut reports = vec![prepare_buttons(profile)?];
            reports.extend(prepare_macros(profile)?);
            return Ok(reports);
        }
        _ => return Err("Unknown mouse settings block.".into()),
    };
    Ok(vec![report])
}

/// A complete prevalidated Main-based write. Unset values fall back to the preset,
/// not the mouse's unknown stored settings.
#[derive(Debug)]
pub struct PreparedProfile(Vec<Report>);

impl PreparedProfile {
    pub fn new(profile: &Profile) -> Result<Self, String> {
        let mut reports = Vec::new();
        for block in [0x04, 0x05, 0x06, 0x08] {
            reports.extend(prepare_block(profile, block)?);
        }
        Ok(Self(reports))
    }

    /// DPI, power, polling and buttons, then one report for each macro in use.
    pub fn reports(&self) -> &[Report] {
        &self.0
    }

    #[cfg(all(feature = "linux", target_os = "linux"))]
    pub(crate) fn limited_receiver_reports(&self) -> Vec<Report> {
        let &[Report::Dpi(mut dpi), _, ref rest @ ..] = self.0.as_slice() else {
            unreachable!("prepared profiles start with the DPI and power reports")
        };
        // Preserve the established three-report path on receivers whose
        // descriptors don't match the complete layout.
        dpi[3..5].copy_from_slice(&MAIN_DPI[3..5]);
        set_checksum(&mut dpi);
        let mut reports = vec![Report::Dpi(dpi)];
        reports.extend(rest);
        reports
    }
}

fn prepare_dpi(profile: &Profile) -> Result<Report, String> {
    // Lift-off distance is not encoded: the mouse does not support changing it and
    // the Windows app never sends it. Its imports always carry a value, so it
    // must not reject the block.
    // Keep the 52-byte wire layout; the spare slot stays disabled and untouched.
    let mut dpi = MAIN_DPI;
    if profile.stages.iter().any(|stage| stage.dpi.is_some()) {
        dpi[5] = 0;
        for (index, stage) in profile.stages.iter().enumerate() {
            if let Some(code) = stage.dpi.and_then(dpi_index) {
                dpi[8 + index] = DPI_CODES[code];
                dpi[16 + index] = u8::from(code >= 200);
            }
            dpi[5] |= u8::from(stage.enabled) << index;
        }
    }
    dpi[24] = profile.active_stage.unwrap_or(dpi[24]);
    if dpi[5] == 0 {
        return Err("Enable at least one DPI stage.".into());
    }
    if dpi[5] & (1 << (dpi[24] - 1)) == 0 {
        return Err("The active DPI stage must be enabled.".into());
    }
    if let Some(angle) = profile.advanced.angle_snapping {
        dpi[3] = u8::from(angle);
    }
    if let Some(ripple) = profile.advanced.ripple_control {
        dpi[4] = u8::from(ripple);
    }
    set_checksum(&mut dpi);
    Ok(Report::Dpi(dpi))
}

fn prepare_power(profile: &Profile) -> Report {
    let mut power = MAIN_POWER;
    if let Some(minutes) = profile.advanced.hibernation_minutes {
        let minutes = minutes as u8;
        power[4] = (power[4] & 0x0f) | (minutes & 0xf0);
        power[5] = (power[5] & 0x0f) | ((minutes & 0x0f) << 4);
    }
    if let Some(seconds) = profile.advanced.sleep_seconds {
        power[9] = (seconds / 30) as u8;
    }
    if let Some(milliseconds) = profile.advanced.debounce_ms {
        power[10] = (milliseconds / 2) as u8;
    }
    set_checksum(&mut power);
    Report::Power(power)
}

/// The slot that each physical button reads, in the order of `BUTTON_NAMES`. The
/// Windows app puts the action of the DPI button in slot 3, which the mouse ignores.
pub(crate) const BUTTON_SLOTS: [usize; 6] = [0, 1, 2, 5, 6, 7];
const LEFT_CLICK_CODE: u8 = 0x02;
pub(crate) const SHORTCUT_CODE: u8 = 0x11;
pub(crate) const MACRO_CODE: u8 = 0x12;
pub(crate) const TEMPORARY_DPI_CODE: u8 = 0x10;

fn prepare_buttons(profile: &Profile) -> Result<Report, String> {
    let mut buttons = MAIN_BUTTONS;
    for (index, (slot, action)) in BUTTON_SLOTS
        .into_iter()
        .zip(profile.button_actions())
        .enumerate()
    {
        let Some(action) = action else { continue };
        let wire = if action == CUSTOM_SHORTCUT {
            let keys = profile.shortcuts[index].ok_or_else(|| {
                format!(
                    "{}: choose the keys for its custom shortcut.",
                    BUTTON_NAMES[index]
                )
            })?;
            [SHORTCUT_CODE, keys.modifiers, keys.key]
        } else if action == MACRO {
            [MACRO_CODE, 0, slot as u8 + 1]
        } else if action == TEMPORARY_DPI {
            let dpi = profile.temporary_dpi[index].unwrap_or(WINDOWS_TEMPORARY_DPI);
            let code = dpi_index(dpi).ok_or("Unknown temporary DPI.")?;
            [TEMPORARY_DPI_CODE, 0, DPI_CODES[code]]
        } else {
            ACTIONS
                .iter()
                .find(|entry| entry.0 == action)
                .and_then(|entry| entry.2)
                .ok_or_else(|| {
                    format!(
                        "{}: action {action:#04x} cannot be programmed. Choose another one.",
                        BUTTON_NAMES[index]
                    )
                })?
        };
        let start = 3 + slot * 3;
        buttons[start..start + 3].copy_from_slice(&wire);
    }
    // Like the Windows app, never leave the mouse without a left click.
    if !BUTTON_SLOTS
        .iter()
        .any(|slot| buttons[3 + slot * 3] == LEFT_CLICK_CODE)
    {
        return Err("One button must be Left click.".into());
    }
    set_checksum(&mut buttons);
    Ok(Report::Buttons(buttons))
}

fn prepare_macros(profile: &Profile) -> Result<Vec<Report>, String> {
    let mut reports = Vec::new();
    for (index, (slot, action)) in BUTTON_SLOTS
        .into_iter()
        .zip(profile.button_actions())
        .enumerate()
    {
        if action != Some(MACRO) {
            continue;
        }
        let binding = profile.macro_bindings[index].as_ref();
        let entry = binding
            .and_then(|name| profile.macros.iter().find(|entry| entry.name == *name))
            .ok_or_else(|| format!("{}: choose the macro to play.", BUTTON_NAMES[index]))?;
        let report = prepare_macro(entry, slot as u8 + 1, profile.macro_repeats[index])
            .map_err(|error| format!("Macro “{}”: {error}", entry.name))?;
        reports.push(report);
    }
    Ok(reports)
}

pub(crate) const MACRO_MAX_STEPS: usize = 50;
/// In place of a key: wait for this many times 200 ms.
pub(crate) const MACRO_WAIT: u8 = 0x03;
pub(crate) const MACRO_WAIT_MS: u16 = 200;
pub(crate) const MACRO_RELEASE: u8 = 0x80;
/// The delay of a step has seven bits, in units of 10 ms.
const MACRO_MAX_DELAY: u16 = 0x7f;

/// Tell why the mouse could not play this macro.
pub fn check_macro(entry: &Macro) -> Result<(), String> {
    prepare_macro(entry, 1, MacroRepeat::default()).map(drop)
}

/// Where the mouse keeps the name of a macro, as UTF-8.
pub(crate) const MACRO_NAME: std::ops::Range<usize> = 8..28;

fn short_name(name: &str) -> &str {
    let mut end = name.len().min(MACRO_NAME.len());
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

fn macro_key_name(code: u8) -> String {
    let mut keys = SHORTCUT_KEYS.iter().chain(MACRO_EXTRA_KEYS);
    keys.find(|(key, _)| *key == code)
        .map_or_else(|| format!("key {code:#04x}"), |(_, name)| (*name).into())
}

fn prepare_macro(entry: &Macro, slot: u8, repeat: MacroRepeat) -> Result<Report, String> {
    let mut steps = Vec::new();
    let mut held = std::collections::BTreeSet::new();
    for event in &entry.events {
        // Keyboard keys as HID usages, then the mouse buttons.
        if !matches!(event.code, 0x04..=0xe7 | 0xf1..=0xf5) {
            return Err(format!("key code {:#04x} is not supported.", event.code));
        }
        if event.pressed {
            held.insert(event.code);
        } else {
            held.remove(&event.code);
        }
        let (delay, mut waits) = if event.delay_ms <= MACRO_MAX_DELAY * 10 {
            (event.delay_ms, 0)
        } else {
            (
                event.delay_ms % MACRO_WAIT_MS,
                event.delay_ms / MACRO_WAIT_MS,
            )
        };
        let delay = ((delay + 5) / 10).max(1) as u8;
        let release = if event.pressed { 0 } else { MACRO_RELEASE };
        steps.push([delay | release, event.code]);
        while waits > 0 {
            let wait = waits.min(MACRO_MAX_DELAY);
            steps.push([wait as u8, MACRO_WAIT]);
            waits -= wait;
        }
    }
    if steps.is_empty() {
        return Err("it has no steps.".into());
    }
    if let Some(code) = held.first() {
        return Err(format!(
            "{} is pressed but not released.",
            macro_key_name(*code)
        ));
    }
    if steps.len() > MACRO_MAX_STEPS {
        return Err("it is too long. Use fewer steps or shorter delays.".into());
    }
    let mut bytes = [0; 131];
    let (mode, count) = match repeat {
        MacroRepeat::Times(count) => (0, count),
        MacroRepeat::UntilPressed => (1, 1),
        MacroRepeat::WhileHeld => (2, 1),
    };
    bytes[..4].copy_from_slice(&[MACRO_REPORT, 131, slot, mode]);
    bytes[7] = count;
    let name = short_name(&entry.name).as_bytes();
    bytes[MACRO_NAME][..name.len()].copy_from_slice(name);
    bytes[28] = steps.len() as u8;
    for (target, step) in bytes[29..129].chunks_exact_mut(2).zip(&steps) {
        target.copy_from_slice(step);
    }
    set_checksum(&mut bytes);
    Ok(Report::Macro(bytes))
}

fn set_checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 2;
    let checksum: u16 = bytes[3..end].iter().map(|&byte| u16::from(byte)).sum();
    bytes[end..].copy_from_slice(&checksum.to_be_bytes());
}
