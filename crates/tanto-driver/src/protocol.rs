//! Pure packet encoding. None of these functions performs hardware I/O.
use crate::profile::{BUTTON_SLOTS, CUSTOM_SHORTCUT, DPI_STAGE_COUNT, Profile, dpi_index};
use crate::templates::{ACTIONS, BUTTON_NAMES, DPI_CODES, MAIN_BUTTONS, MAIN_DPI, MAIN_POWER};

pub const WIRED_FEATURE_LENGTHS: [(u8, usize); 4] = [(4, 52), (5, 13), (6, 9), (8, 59)];
#[cfg(all(feature = "linux", target_os = "linux"))]
pub(crate) const LIMITED_RECEIVER_FEATURE_LENGTHS: [(u8, usize); 3] = [(4, 52), (6, 9), (8, 59)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Dpi([u8; 52]),
    Power([u8; 13]),
    Polling([u8; 9]),
    Buttons([u8; 59]),
}

impl Report {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Dpi(bytes) => bytes,
            Self::Power(bytes) => bytes,
            Self::Polling(bytes) => bytes,
            Self::Buttons(bytes) => bytes,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Dpi(_) => "DPI",
            Self::Power(_) => "Power",
            Self::Polling(_) => "Polling",
            Self::Buttons(_) => "Buttons",
        }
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

/// Prepare one settings block using the same encoder as a full profile write.
pub fn prepare_report(profile: &Profile, report_id: u8) -> Result<Report, String> {
    profile.validate()?;
    match report_id {
        0x04 => prepare_dpi(profile),
        0x05 => Ok(prepare_power(profile)),
        0x06 => polling_report(profile.polling_hz.unwrap_or(1000)),
        0x08 => prepare_buttons(profile),
        _ => Err("Unknown mouse settings block.".into()),
    }
}

/// A complete prevalidated Main-based write. Unset values fall back to the preset,
/// not the mouse's unknown stored settings.
#[derive(Debug)]
pub struct PreparedProfile([Report; 4]);

impl PreparedProfile {
    pub fn new(profile: &Profile) -> Result<Self, String> {
        profile.validate()?;
        Ok(Self([
            prepare_dpi(profile)?,
            prepare_power(profile),
            polling_report(profile.polling_hz.unwrap_or(1000))?,
            prepare_buttons(profile)?,
        ]))
    }

    pub fn reports(&self) -> &[Report; 4] {
        &self.0
    }

    #[cfg(all(feature = "linux", target_os = "linux"))]
    pub(crate) fn limited_receiver_reports(&self) -> [Report; 3] {
        let [Report::Dpi(mut dpi), _, polling, buttons] = self.0 else {
            unreachable!("prepared profiles start with the DPI report")
        };
        // Preserve the established three-report path on receivers whose
        // descriptors don't match the complete layout.
        dpi[3..5].copy_from_slice(&MAIN_DPI[3..5]);
        set_checksum(&mut dpi);
        [Report::Dpi(dpi), polling, buttons]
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
        return Err("Enable at least one DPI stage before saving to the mouse.".into());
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

const LEFT_CLICK_CODE: u8 = 0x02;
const SHORTCUT_CODE: u8 = 0x11;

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
        } else {
            ACTIONS.iter().find(|entry| entry.0 == action).and_then(|entry| entry.2)
                .ok_or_else(|| format!("{}: action {action:#04x} cannot be programmed. Choose a supported action or leave it unset.", BUTTON_NAMES[index]))?
        };
        let start = 3 + slot * 3;
        buttons[start..start + 3].copy_from_slice(&wire);
    }
    // Like the Windows app, never leave the mouse without a left click.
    if !BUTTON_SLOTS
        .iter()
        .any(|slot| buttons[3 + slot * 3] == LEFT_CLICK_CODE)
    {
        return Err("At least one button must be set to Left click.".into());
    }
    set_checksum(&mut buttons);
    Ok(Report::Buttons(buttons))
}

fn set_checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 2;
    let checksum: u16 = bytes[3..end].iter().map(|&byte| u16::from(byte)).sum();
    bytes[end..].copy_from_slice(&checksum.to_be_bytes());
}
