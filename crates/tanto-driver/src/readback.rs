//! Turns the settings reports that the mouse returns back into a profile. Like the
//! encoder, none of this performs hardware I/O.
use crate::profile::{
    CUSTOM_SHORTCUT, DPI_STAGE_COUNT, DpiStage, MACRO, Macro, MacroEvent, MacroRepeat, Profile,
    Shortcut, TEMPORARY_DPI, dpi_at,
};
use crate::protocol::{
    BUTTON_SLOTS, MACRO_CODE, MACRO_MAX_STEPS, MACRO_NAME, MACRO_RELEASE, MACRO_REPORT, MACRO_WAIT,
    MACRO_WAIT_MS, PreparedProfile, Report, SHORTCUT_CODE, TEMPORARY_DPI_CODE,
    WIRED_FEATURE_LENGTHS,
};
use crate::templates::{ACTIONS, BUTTON_NAMES, DPI_CODES};

/// Asks for access to a settings report. It is good for reading one report once.
pub const ACCESS_REPORT: u8 = 0xa0;
pub const ACCESS_LENGTH: usize = 8;
pub const MACRO_LENGTH: usize = 131;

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

/// The request for access to a macro, by the number that its button has.
pub fn macro_access_request(number: u8) -> [u8; ACCESS_LENGTH] {
    [
        ACCESS_REPORT,
        MACRO_REPORT,
        MACRO_LENGTH as u8,
        0,
        number,
        0,
        0,
        0,
    ]
}

/// Whether this is the undamaged report that was asked for.
pub fn is_reply(request: &[u8; ACCESS_LENGTH], report: &[u8]) -> bool {
    match request[1] {
        MACRO_REPORT => is_macro_report(report, request[4]),
        id => is_settings_report(report, id),
    }
}

pub fn access_granted(reply: &[u8]) -> bool {
    matches!(reply, [ACCESS_REPORT, 1, ..])
}

/// The numbers of the macros that the buttons of this button report play.
pub fn macro_numbers(buttons: &[u8]) -> Vec<u8> {
    let mut numbers: Vec<_> = BUTTON_SLOTS
        .into_iter()
        .filter_map(|slot| match buttons.get(3 + slot * 3..6 + slot * 3) {
            Some(&[MACRO_CODE, _, number]) => Some(number),
            _ => None,
        })
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

/// The settings stored in the mouse, with the macros that its buttons play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MouseSettings {
    profile: Profile,
}

impl MouseSettings {
    /// Decode the reports 0x04, 0x05, 0x06 and 0x08, in this order, and then the macros.
    pub fn decode(reports: &[Vec<u8>]) -> Result<Self, String> {
        let [dpi, power, polling, buttons, macros @ ..] = reports else {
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
            if let [MACRO_CODE, _, number] = wire {
                if let Some((entry, repeat)) = macros
                    .iter()
                    .find(|report| is_macro_report(report, number))
                    .and_then(|report| decode_macro(report))
                {
                    profile.macro_bindings[index] = Some(add_macro(index, entry, &mut profile));
                    profile.macro_repeats[index] = repeat;
                }
            }
        }
        profile.validate()?;
        Ok(Self { profile })
    }

    /// The mouse keeps only the start of a long macro name, and older versions of this
    /// driver left it out. Such macros are named after their button.
    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    /// Whether a button plays a macro that is missing in the mouse or not a valid one.
    pub fn lost_macro(&self) -> bool {
        let actions = self.profile.button_actions().into_iter();
        actions
            .zip(&self.profile.macro_bindings)
            .any(|(action, binding)| action == Some(MACRO) && binding.is_none())
    }

    /// The steps that each button plays.
    fn played(&self) -> Vec<Option<&[MacroEvent]>> {
        let find = |name: &String| self.profile.macros.iter().find(|entry| entry.name == *name);
        let bindings = self.profile.macro_bindings.iter();
        bindings
            .map(|name| Some(find(name.as_ref()?)?.events.as_slice()))
            .collect()
    }

    /// Whether applying this profile would change nothing, apart from the stage in
    /// use and the names of macros.
    pub fn matches(&self, profile: &Profile) -> bool {
        let Ok(prepared) = PreparedProfile::new(profile) else {
            return false;
        };
        let reports: Vec<_> = prepared
            .reports()
            .iter()
            .map(|report| report.bytes().to_vec())
            .collect();
        // Reading the prepared reports back evens out what can be written in two ways,
        // such as unset values.
        Self::decode(&reports).is_ok_and(|mut other| {
            if other.played() != self.played() {
                return false;
            }
            other.profile.active_stage = self.profile.active_stage;
            other.profile.macros.clone_from(&self.profile.macros);
            let bindings = &self.profile.macro_bindings;
            other.profile.macro_bindings.clone_from(bindings);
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

/// Whether this is the undamaged macro with this number. The mouse returns the checksum
/// with its bytes swapped. A macro that was never stored has only `ff` bytes.
fn is_macro_report(report: &[u8], number: u8) -> bool {
    if report.len() != MACRO_LENGTH
        || report[0] != MACRO_REPORT
        || ![MACRO_LENGTH, MACRO_LENGTH + 2].contains(&usize::from(report[1]))
        || report[2] != number
    {
        return false;
    }
    let (data, checksum) = report[3..].split_at(MACRO_LENGTH - 5);
    let sum: u16 = data.iter().map(|&byte| u16::from(byte)).sum();
    checksum == sum.to_le_bytes()
        || checksum == sum.to_be_bytes()
        || report[3..].iter().all(|&byte| byte == 0xff)
}

/// `None` for a macro that was never stored, or that a profile cannot hold.
fn decode_macro(report: &[u8]) -> Option<(Macro, MacroRepeat)> {
    let repeat = match (report[3], report[7]) {
        (0, count @ 1..) => MacroRepeat::Times(count),
        (1, _) => MacroRepeat::UntilPressed,
        (2, _) => MacroRepeat::WhileHeld,
        _ => return None,
    };
    let count = usize::from(report[28]);
    if !(1..=MACRO_MAX_STEPS).contains(&count) {
        return None;
    }
    let mut events: Vec<MacroEvent> = Vec::new();
    for step in report[29..29 + count * 2].chunks_exact(2) {
        if step[1] == MACRO_WAIT {
            let last = events.last_mut()?;
            let wait = u16::from(step[0]) * MACRO_WAIT_MS;
            last.delay_ms = last.delay_ms.saturating_add(wait);
        } else {
            events.push(MacroEvent {
                code: step[1],
                pressed: step[0] & MACRO_RELEASE == 0,
                delay_ms: u16::from(step[0] & !MACRO_RELEASE) * 10,
            });
        }
    }
    let name = &report[MACRO_NAME];
    let end = name.iter().position(|&byte| byte == 0);
    let name = std::str::from_utf8(&name[..end.unwrap_or(name.len())]).unwrap_or_default();
    let entry = Macro {
        name: name.trim().to_owned(),
        events,
    };
    let named = Macro {
        name: "Macro".into(),
        ..entry.clone()
    };
    named.validate().ok()?;
    Some((entry, repeat))
}

/// Add a macro of a button and return its name. Each button has its own copy in the
/// mouse, so the same macro can come twice.
fn add_macro(index: usize, mut entry: Macro, profile: &mut Profile) -> String {
    if entry.name.is_empty() {
        entry.name = format!("{} macro", BUTTON_NAMES[index]);
    }
    let name = entry.name.clone();
    let mut number = 1;
    while let Some(other) = profile.macros.iter().find(|other| other.name == entry.name) {
        if *other == entry {
            return entry.name;
        }
        number += 1;
        entry.name = format!("{name} {number}");
    }
    let name = entry.name.clone();
    profile.macros.push(entry);
    name
}

/// Whether the mouse stores what was sent. The stage in use does not count: the DPI
/// button can change it at any time.
pub fn is_stored(sent: &Report, read: &[u8]) -> bool {
    let bytes = sent.bytes();
    if matches!(sent, Report::Macro(_)) {
        let data = 3..MACRO_LENGTH - 2;
        return is_macro_report(read, bytes[2]) && bytes[data.clone()] == read[data];
    }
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
