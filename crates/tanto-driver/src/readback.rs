//! Turns the settings reports that the mouse returns back into a profile. Like the
//! encoder, none of this performs hardware I/O.
use crate::profile::{
    CUSTOM_SHORTCUT, DPI_STAGE_COUNT, DpiStage, MACRO, Profile, Shortcut, TEMPORARY_DPI, dpi_at,
};
use crate::protocol::{
    BUTTON_SLOTS, MACRO_CODE, PreparedProfile, Report, SHORTCUT_CODE, TEMPORARY_DPI_CODE,
    WIRED_FEATURE_LENGTHS,
};
use crate::templates::{ACTIONS, BUTTON_NAMES, DPI_CODES};

/// Asks for access to a settings report. It is good for reading one report once.
pub const ACCESS_REPORT: u8 = 0xa0;
pub const ACCESS_LENGTH: usize = 8;

/// The request for access to one of the four settings reports. There is none for
/// other reports: reading 0x10 can start the firmware update mode.
pub fn access_request(report_id: u8) -> Option<[u8; ACCESS_LENGTH]> {
    let length = match report_id {
        0x04 => 0x38,
        0x05 => 0x0f,
        0x06 => 0x09,
        0x08 => 0x3b,
        _ => return None,
    };
    Some([ACCESS_REPORT, report_id, length, 0, 1, 0, 0, 0])
}

pub fn access_granted(reply: &[u8]) -> bool {
    matches!(reply, [ACCESS_REPORT, 1, ..])
}

/// The settings stored in the mouse. Macros are not part of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MouseSettings {
    profile: Profile,
}

impl MouseSettings {
    /// Decode the reports 0x04, 0x05, 0x06 and 0x08, in this order.
    pub fn decode(reports: &[Vec<u8>]) -> Result<Self, String> {
        let [dpi, power, polling, buttons] = reports else {
            return Err("The mouse did not return all settings.".into());
        };
        for (report, (id, _)) in reports.iter().zip(WIRED_FEATURE_LENGTHS) {
            if !is_settings_report(report, id) {
                return Err(format!("The mouse returned an invalid report {id:#04x}."));
            }
        }
        let mut profile = Profile::default();
        decode_dpi(dpi, &mut profile)?;
        let advanced = &mut profile.advanced;
        advanced.hibernation_minutes = Some(u16::from(power[4] & 0xf0 | power[5] >> 4));
        advanced.sleep_seconds = Some(u16::from(power[9]) * 30);
        advanced.debounce_ms = Some(u16::from(power[10]) * 2);
        profile.polling_hz = Some(match polling[3] {
            8 => 125,
            4 => 250,
            2 => 500,
            1 => 1000,
            other => return Err(format!("The mouse has an unknown polling rate ({other}).")),
        });
        for (index, slot) in BUTTON_SLOTS.into_iter().enumerate() {
            let start = 3 + slot * 3;
            let wire = [buttons[start], buttons[start + 1], buttons[start + 2]];
            decode_button(index, wire, &mut profile)?;
        }
        profile.validate()?;
        Ok(Self { profile })
    }

    /// A button that plays a macro has no macro chosen: its steps are not read.
    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn plays_macro(&self) -> bool {
        self.profile.button_actions().contains(&Some(MACRO))
    }

    /// Whether applying this profile would change nothing, apart from the stage in
    /// use. The steps of macros are not compared.
    pub fn matches(&self, profile: &Profile) -> bool {
        let Ok(prepared) = PreparedProfile::new(profile) else {
            return false;
        };
        let reports: Vec<_> = prepared
            .reports()
            .iter()
            .filter(|report| !matches!(report, Report::Macro(_)))
            .map(|report| report.bytes().to_vec())
            .collect();
        // Reading the prepared reports back evens out what can be written in two ways,
        // such as unset values.
        Self::decode(&reports).is_ok_and(|mut other| {
            other.profile.active_stage = self.profile.active_stage;
            other == *self
        })
    }
}

/// Whether this is an undamaged settings report. A receiver can also return an old
/// reply of another report, or one of another of the five sets of settings.
pub fn is_settings_report(report: &[u8], id: u8) -> bool {
    let Some(&(_, length)) = WIRED_FEATURE_LENGTHS.iter().find(|entry| entry.0 == id) else {
        return false;
    };
    let Some([_, _, written_length, ..]) = access_request(id) else {
        return false;
    };
    // The receiver adds 2 to the length byte. The third byte is the set: this driver
    // writes only the first one.
    if report.len() != length
        || report[0] != id
        || ![written_length, written_length + 2].contains(&report[1])
        || report[2] != 1
    {
        return false;
    }
    if id == 0x06 {
        return report[4] == !report[3];
    }
    let (data, checksum) = report[3..].split_at(length - 5);
    let sum: u16 = data.iter().map(|&byte| u16::from(byte)).sum();
    checksum == sum.to_be_bytes()
}

/// Whether the mouse stores what was sent. The stage in use does not count: the DPI
/// button can change it at any time.
pub fn is_stored(sent: &Report, read: &[u8]) -> bool {
    let bytes = sent.bytes();
    if !is_settings_report(read, bytes[0]) {
        return false;
    }
    if matches!(sent, Report::Dpi(_)) {
        bytes[2..24] == read[2..24] && bytes[25..50] == read[25..50]
    } else {
        bytes[2..] == read[2..]
    }
}

fn decode_dpi(report: &[u8], profile: &mut Profile) -> Result<(), String> {
    // The high half of both bytes can hold settings that this mouse ignores.
    profile.advanced.angle_snapping = Some(report[3] & 0x0f != 0);
    profile.advanced.ripple_control = Some(report[4] & 0x0f != 0);
    for index in 0..DPI_STAGE_COUNT {
        let enabled = report[5] & (1 << index) != 0;
        let dpi = match (report[8 + index], report[16 + index]) {
            (0, 0) => None,
            (code, high @ 0..=1) => Some(
                dpi_from_code(code, high == 1)
                    .ok_or_else(|| format!("DPI stage {} has an unknown value.", index + 1))?,
            ),
            _ => return Err(format!("DPI stage {} has an unknown value.", index + 1)),
        };
        profile.stages[index] = DpiStage { dpi, enabled };
    }
    profile.active_stage = Some(report[24]);
    Ok(())
}

fn dpi_from_code(code: u8, high: bool) -> Option<u16> {
    let (low_codes, high_codes) = DPI_CODES.split_at(200);
    let (codes, start) = if high {
        (high_codes, 200)
    } else {
        (low_codes, 0)
    };
    let index = codes.iter().position(|&entry| entry == code)?;
    Some(dpi_at(start + index))
}

fn decode_button(index: usize, wire: [u8; 3], profile: &mut Profile) -> Result<(), String> {
    let known = ACTIONS.iter().find(|entry| entry.2 == Some(wire));
    let unknown = || format!("{} has an unknown action.", BUTTON_NAMES[index]);
    let action = match (known, wire) {
        (Some(entry), _) => entry.0,
        (None, [SHORTCUT_CODE, modifiers, key]) => {
            profile.shortcuts[index] = Some(Shortcut { modifiers, key });
            CUSTOM_SHORTCUT
        }
        (None, [MACRO_CODE, ..]) => MACRO,
        (None, [TEMPORARY_DPI_CODE, 0, code]) => {
            let dpi = dpi_from_code(code, false).ok_or_else(unknown)?;
            profile.temporary_dpi[index] = Some(dpi);
            TEMPORARY_DPI
        }
        _ => return Err(unknown()),
    };
    match index {
        0..=3 => profile.other_actions[index] = Some(action),
        4 => profile.forward_action = Some(action),
        _ => profile.back_action = Some(action),
    }
    Ok(())
}
