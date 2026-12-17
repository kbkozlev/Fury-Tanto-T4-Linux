use crate::templates::SHORTCUT_KEYS;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

const FORMAT: &str = "tanto-linux/profile-v1";
const SIZE_LIMIT: usize = 1024 * 1024;
const WINDOWS_PROFILE_SIZE: usize = 0x80e0;
const WINDOWS_MACRO_SIZE: usize = 0xf0;
/// The most characters the Windows app lets you type for the name of a macro.
pub const WINDOWS_MACRO_NAME_LIMIT: usize = 20;
pub const DPI_STAGE_COUNT: usize = 7;
const LEGACY_DPI_STAGE_COUNT: usize = DPI_STAGE_COUNT + 1;
/// Where a `.pro` file of the Windows app keeps each button.
const WINDOWS_BUTTON_SLOTS: [usize; 6] = [0, 1, 2, 3, 6, 7];
const WINDOWS_BUTTON_START: usize = 0x9a0;
const WINDOWS_BUTTON_SIZE: usize = 0x4f8;
/// The actions of a new profile in the Windows app. It also keeps slots that this
/// mouse has no button for.
const WINDOWS_BUTTON_ACTIONS: [u8; 18] = [
    1, 2, 3, 6, 0x79, 6, 4, 5, 0x79, 0, 0, 0, 0, 0, 0, 0, 0x0c, 0x0b,
];
/// Values of a new profile in the Windows app that this driver has no setting for:
/// the second list of DPI stages, colors and others that are unknown.
const WINDOWS_OTHER_SETTINGS: [(usize, u32); 32] = [
    (0x898, 0x1a4),
    (0x89c, 3),
    (0x8a4, 6),
    (0x8e4, 16),
    (0x8e8, 32),
    (0x8ec, 48),
    (0x8f0, 64),
    (0x8f4, 96),
    (0x8f8, 144),
    (0x8fc, 220),
    (0x924, 8),
    (0x928, 6),
    (0x948, 1),
    (0x950, 3),
    (0x954, 1),
    (0x95c, 0xff0000),
    (0x960, 0xff),
    (0x964, 0xff00),
    (0x968, 0xff0000),
    (0x96c, 0xffff00),
    (0x970, 0xffff),
    (0x974, 0xff00ff),
    (0x978, 0xffffff),
    (0x97c, 0xffffff),
    (0x980, 0xff),
    (0x984, 0xff00),
    (0x988, 0xff0000),
    (0x98c, 0xff00ff),
    (0x990, 0xffff),
    (0x994, 0xffffff),
    (0x998, 0xffffff),
    (0x99c, 0x80ff),
];
const WINDOWS_PROFILE_NAME_LIMIT: usize = 30;
const WINDOWS_POLLING_RATES: [u16; 4] = [125, 250, 500, 1000];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DpiStage {
    pub dpi: Option<u16>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Advanced {
    #[serde(alias = "sleep_minutes")]
    pub hibernation_minutes: Option<u16>,
    pub debounce_ms: Option<u16>,
    /// Kept so profiles survive a round trip. The mouse does not support it.
    pub lift_off_mm: Option<u16>,
    pub ripple_control: Option<bool>,
    pub angle_snapping: Option<bool>,
    pub sleep_seconds: Option<u16>,
}

/// The limit of the Windows app.
pub const MACRO_EVENT_LIMIT: usize = 46;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct MacroEvent {
    pub code: u8,
    pub pressed: bool,
    pub delay_ms: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Macro {
    pub name: String,
    pub events: Vec<MacroEvent>,
}

impl Macro {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || self.name.chars().count() > 80 {
            return Err("Use a macro name from 1 to 80 characters.".into());
        }
        if self.events.len() > MACRO_EVENT_LIMIT {
            return Err(format!("Use at most {MACRO_EVENT_LIMIT} macro steps."));
        }
        if self.events.iter().any(|event| event.code == 0) {
            return Err("A macro step has no key.".into());
        }
        Ok(())
    }
}

/// How often the mouse plays a macro when its button is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroRepeat {
    Times(u8),
    /// Until any mouse button is pressed.
    UntilPressed,
    WhileHeld,
}

impl Default for MacroRepeat {
    fn default() -> Self {
        Self::Times(1)
    }
}

/// The profile action that plays the macro bound to a button.
pub const MACRO: u8 = 0x11;

/// The profile action that sends a button's own [`Shortcut`].
pub const CUSTOM_SHORTCUT: u8 = 0x10;

/// The profile action that changes the DPI while its button is held.
pub const TEMPORARY_DPI: u8 = 0x16;

/// What the Windows app always sends, without showing it.
pub const WINDOWS_TEMPORARY_DPI: u16 = 150;

/// Higher stage values need a second byte. Whether this action has one is unknown.
const TEMPORARY_DPI_LIMIT: u16 = 10_000;

/// Keyboard modifiers and one key, both as HID usages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Shortcut {
    /// Ctrl 1, Shift 2, Alt 4, Meta 8.
    pub modifiers: u8,
    /// Zero sends the modifiers alone.
    pub key: u8,
}

impl Shortcut {
    fn is_valid(self) -> bool {
        self.modifiers <= 0x0f
            && if self.key == 0 {
                self.modifiers != 0
            } else {
                SHORTCUT_KEYS.iter().any(|(code, _)| *code == self.key)
            }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Profile {
    pub stages: [DpiStage; DPI_STAGE_COUNT],
    pub active_stage: Option<u8>,
    pub forward_action: Option<u8>,
    pub back_action: Option<u8>,
    #[serde(default)]
    pub other_actions: [Option<u8>; 4],
    #[serde(default)]
    pub advanced: Advanced,
    #[serde(default)]
    pub macros: Vec<Macro>,
    #[serde(default)]
    pub macro_bindings: [Option<String>; 6],
    /// Used only for buttons set to [`MACRO`].
    #[serde(default)]
    pub macro_repeats: [MacroRepeat; 6],
    /// Keys for buttons set to [`CUSTOM_SHORTCUT`].
    #[serde(default)]
    pub shortcuts: [Option<Shortcut>; 6],
    /// For buttons set to [`TEMPORARY_DPI`]. Unset means [`WINDOWS_TEMPORARY_DPI`].
    #[serde(default)]
    pub temporary_dpi: [Option<u16>; 6],
    pub polling_hz: Option<u16>,
}

#[derive(Deserialize, Serialize)]
struct ProfileFile {
    format: String,
    #[serde(flatten)]
    profile: Profile,
}

impl Profile {
    /// Built-in editor preset, not settings retrieved from a mouse.
    pub fn main() -> Self {
        Self {
            stages: [800, 1600, 2400, 3200, 4800, 7200, 12000].map(|dpi| DpiStage {
                dpi: Some(dpi),
                enabled: true,
            }),
            active_stage: Some(2),
            forward_action: Some(0),
            back_action: Some(0),
            other_actions: [Some(1), Some(2), Some(3), Some(6)],
            advanced: Advanced {
                hibernation_minutes: Some(10),
                debounce_ms: Some(8),
                ripple_control: Some(true),
                angle_snapping: Some(false),
                sleep_seconds: Some(30),
                ..Advanced::default()
            },
            polling_hz: Some(1000),
            ..Self::default()
        }
    }

    pub fn button_actions(&self) -> [Option<u8>; 6] {
        let [left, right, wheel, dpi] = self.other_actions;
        [
            left,
            right,
            wheel,
            dpi,
            self.forward_action,
            self.back_action,
        ]
    }

    /// Whether a button is set to a macro, but not to which one.
    pub fn lacks_macro(&self) -> bool {
        let actions = self.button_actions().into_iter();
        actions
            .zip(&self.macro_bindings)
            .any(|(action, binding)| action == Some(MACRO) && binding.is_none())
    }

    pub fn validate(&self) -> Result<(), String> {
        for (index, stage) in self.stages.iter().enumerate() {
            if stage.dpi.is_some_and(|dpi| dpi_index(dpi).is_none()) {
                return Err(format!(
                    "Stage {}: use 50–10,000 DPI in steps of 50, or 10,100–12,000 in steps of 100.",
                    index + 1
                ));
            }
            if stage.enabled && stage.dpi.is_none() {
                return Err(format!(
                    "Stage {} is enabled but has no DPI value.",
                    index + 1
                ));
            }
        }
        if self
            .active_stage
            .is_some_and(|stage| !(1..=DPI_STAGE_COUNT).contains(&usize::from(stage)))
        {
            return Err(format!(
                "Active stage must be 1–{DPI_STAGE_COUNT} or unset."
            ));
        }
        if self
            .polling_hz
            .is_some_and(|rate| ![125, 250, 500, 1000].contains(&rate))
        {
            return Err("Polling rate must be 125, 250, 500, or 1,000 Hz.".into());
        }
        let advanced = &self.advanced;
        check_range(
            advanced.hibernation_minutes,
            1,
            60,
            1,
            "Hibernation (minutes)",
        )?;
        check_range(advanced.sleep_seconds, 30, 1800, 30, "Sleep (seconds)")?;
        check_range(advanced.debounce_ms, 4, 50, 2, "Debounce (ms)")?;
        check_range(advanced.lift_off_mm, 1, 2, 1, "Lift-off distance (mm)")?;

        let mut names = HashSet::new();
        for entry in &self.macros {
            entry.validate()?;
            if !names.insert(entry.name.as_str()) {
                return Err("Macro names must be unique.".into());
            }
        }
        for (action, binding) in self.button_actions().into_iter().zip(&self.macro_bindings) {
            if let Some(name) = binding {
                if action != Some(MACRO) || !names.contains(name.as_str()) {
                    return Err("A button refers to an unavailable macro.".into());
                }
            }
        }
        if self.macro_repeats.contains(&MacroRepeat::Times(0)) {
            return Err("A macro must run at least once.".into());
        }
        for (action, shortcut) in self.button_actions().into_iter().zip(self.shortcuts) {
            if shortcut
                .is_some_and(|shortcut| action != Some(CUSTOM_SHORTCUT) || !shortcut.is_valid())
            {
                return Err("A button has an invalid custom shortcut.".into());
            }
        }
        for (action, dpi) in self.button_actions().into_iter().zip(self.temporary_dpi) {
            if dpi.is_some() && action != Some(TEMPORARY_DPI) {
                return Err("A button has a temporary DPI but another action.".into());
            }
            if dpi.is_some_and(|dpi| dpi > TEMPORARY_DPI_LIMIT || dpi_index(dpi).is_none()) {
                return Err("Temporary DPI: use 50–10,000 DPI in steps of 50.".into());
            }
        }
        Ok(())
    }

    pub fn from_json(data: &[u8]) -> Result<Self, String> {
        if data.len() > SIZE_LIMIT {
            return Err("Profile is too large.".into());
        }
        // Prefer the current field if an older file contains both spellings.
        let mut value: serde_json::Value =
            serde_json::from_slice(data).map_err(|error| error.to_string())?;
        if let Some(advanced) = value
            .get_mut("advanced")
            .and_then(serde_json::Value::as_object_mut)
        {
            if advanced.contains_key("hibernation_minutes") {
                advanced.remove("sleep_minutes");
            }
        }
        // Earlier Rust and Python exports kept the extra slot from the wire layout.
        let legacy = match value
            .get_mut("stages")
            .and_then(serde_json::Value::as_array_mut)
        {
            Some(stages) if stages.len() == LEGACY_DPI_STAGE_COUNT => {
                stages.truncate(DPI_STAGE_COUNT);
                true
            }
            _ => false,
        };
        let mut file: ProfileFile =
            serde_json::from_value(value).map_err(|error| error.to_string())?;
        if file.format != FORMAT {
            return Err("This is not a Tanto profile.".into());
        }
        if legacy {
            file.profile.migrate_legacy_selection();
        }
        file.profile.validate()?;
        Ok(file.profile)
    }

    fn migrate_legacy_selection(&mut self) {
        if self.active_stage == Some(LEGACY_DPI_STAGE_COUNT as u8) {
            self.active_stage = self
                .stages
                .iter()
                .position(|stage| stage.enabled)
                .map(|index| index as u8 + 1);
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        let data = serde_json::to_string_pretty(&ProfileFile {
            format: FORMAT.into(),
            profile: self.clone(),
        })
        .map_err(|error| error.to_string())?
            + "\n";
        if data.len() > SIZE_LIMIT {
            return Err("Profile is too large.".into());
        }
        Ok(data)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        if has_extension(path, "pro") {
            Self::from_windows(&read_limited(path, WINDOWS_PROFILE_SIZE)?)
        } else {
            Self::from_json(&read_limited(path, SIZE_LIMIT)?)
        }
    }

    /// Save a local profile atomically without overwriting Windows exports.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if !has_extension(path, "json") {
            return Err("Save the profile as .json.".into());
        }
        let data = self.to_json()?;
        write_atomic(path, data.as_bytes()).map_err(|error| error.to_string())
    }

    pub fn from_windows(data: &[u8]) -> Result<Self, String> {
        if data.len() != WINDOWS_PROFILE_SIZE {
            return Err("This is not a .pro file of the Windows app v1.1.".into());
        }
        let word = |offset| read_word(data, offset);
        let mut profile = Self::default();
        for (index, stage) in profile.stages.iter_mut().enumerate() {
            let code = word(0x8c4 + 4 * index);
            let enabled = word(0x904 + 4 * index);
            if code > 220 || enabled > 1 {
                return Err("The .pro file does not match the v1.1 DPI layout.".into());
            }
            stage.dpi = code.checked_sub(1).map(|index| dpi_at(index as usize));
            stage.enabled = enabled == 1;
        }
        let active = word(0x934);
        if active >= LEGACY_DPI_STAGE_COUNT as u32 {
            return Err("The .pro file has an invalid active stage.".into());
        }
        profile.active_stage = Some(active as u8 + 1);
        profile.migrate_legacy_selection();
        let actions = WINDOWS_BUTTON_SLOTS.map(|slot| Some(data[0x9a1 + slot * 0x4f8]));
        profile.other_actions.copy_from_slice(&actions[..4]);
        profile.forward_action = actions[4];
        profile.back_action = actions[5];
        let (lod, ripple, angle) = (word(0x8b4), word(0x940), word(0x944));
        if lod > 1 || ripple > 1 || angle > 1 {
            return Err("The .pro file does not match the v1.1 advanced settings layout.".into());
        }
        let polling_rate = WINDOWS_POLLING_RATES.get(word(0x938) as usize);
        profile.polling_hz =
            Some(*polling_rate.ok_or("The .pro file has an invalid polling rate.")?);
        profile.advanced = Advanced {
            hibernation_minutes: scaled_word(word(0x92c), 1)?,
            sleep_seconds: scaled_word(word(0x930), 30)?,
            debounce_ms: scaled_word(word(0x958), 2)?,
            lift_off_mm: Some(lod as u16 + 1),
            ripple_control: Some(ripple == 1),
            angle_snapping: Some(angle == 1),
        };
        for (index, slot) in WINDOWS_BUTTON_SLOTS.into_iter().enumerate() {
            if actions[index] == Some(CUSTOM_SHORTCUT) {
                let base = 0x9a0 + slot * 0x4f8;
                let shortcut = Shortcut {
                    modifiers: data[base + 7],
                    key: data[base + 3],
                };
                // Keep the rest of the profile if this key is not supported.
                profile.shortcuts[index] = Some(shortcut).filter(|keys| keys.is_valid());
            }
            if actions[index] != Some(MACRO) {
                continue;
            }
            let base = 0x9a0 + slot * 0x4f8;
            let count = u16::from_le_bytes([data[base + 0x44], data[base + 0x45]]);
            if count == 0 {
                continue;
            }
            let events = windows_events(&data[base + 0x440..], count.into())?;
            let fallback = format!("{} macro", crate::BUTTON_NAMES[index]);
            let original = windows_name(&data[base + 0x10..base + 0x40], &fallback);
            let mut name = original.clone();
            let mut suffix = 2;
            loop {
                match profile.macros.iter().find(|entry| entry.name == name) {
                    Some(entry) if entry.events == events => break,
                    Some(_) => {
                        name = format!("{original} ({suffix})");
                        suffix += 1;
                    }
                    None => {
                        profile.macros.push(Macro {
                            name: name.clone(),
                            events,
                        });
                        break;
                    }
                }
            }
            profile.macro_bindings[index] = Some(name);
            profile.macro_repeats[index] = match data[base + 0xc] {
                1 => MacroRepeat::UntilPressed,
                2 => MacroRepeat::WhileHeld,
                _ => MacroRepeat::Times(data[base + 0x40].max(1)),
            };
        }
        profile.validate()?;
        Ok(profile)
    }
}

pub fn import_windows_macro(path: &Path) -> Result<Macro, String> {
    let data = read_limited(path, WINDOWS_MACRO_SIZE)?;
    if data.len() != WINDOWS_MACRO_SIZE {
        return Err("This is not a .macro file of the Windows app v1.1.".into());
    }
    let entry = Macro {
        name: windows_name(
            &data[..0x34],
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Imported macro"),
        ),
        events: windows_events(&data[0x38..], read_word(&data, 0x34))?,
    };
    entry.validate()?;
    Ok(entry)
}

/// Write a `.macro` file for the Windows app. It gets the start of a name that is too
/// long for that app.
pub fn export_windows_macro(entry: &Macro, path: &Path) -> Result<(), String> {
    if !has_extension(path, "macro") {
        return Err("Export the macro as .macro.".into());
    }
    entry.validate()?;
    let mut data = [0; WINDOWS_MACRO_SIZE];
    write_windows_name(&mut data, &entry.name, WINDOWS_MACRO_NAME_LIMIT);
    write_word(&mut data, 0x34, entry.events.len() as u32);
    write_windows_events(&mut data[0x38..], &entry.events);
    write_atomic(path, &data).map_err(|error| error.to_string())
}

/// Write a `.pro` file for the Windows app. Unset values become those of Main, as when
/// sending a profile to the mouse. Returns what the file cannot hold, for the user.
pub fn export_windows_profile(profile: &Profile, path: &Path) -> Result<Vec<String>, String> {
    if !has_extension(path, "pro") {
        return Err("Export the profile as .pro.".into());
    }
    profile.validate()?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    write_atomic(path, &windows_profile(profile, &name)).map_err(|error| error.to_string())?;
    Ok(lost_in_windows(profile))
}

fn windows_profile(profile: &Profile, name: &str) -> Vec<u8> {
    let main = Profile::main();
    let mut data = vec![0; WINDOWS_PROFILE_SIZE];
    write_windows_name(&mut data, name, WINDOWS_PROFILE_NAME_LIMIT);
    for (offset, value) in WINDOWS_OTHER_SETTINGS {
        write_word(&mut data, offset, value);
    }
    let stages = if profile.stages.iter().any(|stage| stage.dpi.is_some()) {
        &profile.stages
    } else {
        &main.stages
    };
    for (index, stage) in stages.iter().enumerate() {
        let code = stage.dpi.or(main.stages[index].dpi).and_then(dpi_index);
        write_word(
            &mut data,
            0x8c4 + 4 * index,
            code.map_or(0, |code| code as u32 + 1),
        );
        write_word(&mut data, 0x904 + 4 * index, stage.enabled.into());
    }
    let word = |value: Option<u16>, default: Option<u16>| value.or(default).map_or(0, u32::from);
    let flag = |value: Option<bool>, default: Option<bool>| value.or(default).map_or(0, u32::from);
    let (advanced, defaults) = (&profile.advanced, &main.advanced);
    let stage = profile.active_stage.or(main.active_stage).unwrap_or(1);
    let polling_hz = profile.polling_hz.or(main.polling_hz);
    let polling_rate = WINDOWS_POLLING_RATES
        .iter()
        .position(|&rate| Some(rate) == polling_hz)
        .expect("validated polling rate");
    for (offset, value) in [
        (0x8b4, word(advanced.lift_off_mm, Some(1)) - 1),
        (
            0x92c,
            word(advanced.hibernation_minutes, defaults.hibernation_minutes),
        ),
        (
            0x930,
            word(advanced.sleep_seconds, defaults.sleep_seconds) / 30,
        ),
        (0x934, u32::from(stage) - 1),
        (0x938, polling_rate as u32),
        (
            0x940,
            flag(advanced.ripple_control, defaults.ripple_control),
        ),
        (
            0x944,
            flag(advanced.angle_snapping, defaults.angle_snapping),
        ),
        (0x958, word(advanced.debounce_ms, defaults.debounce_ms) / 2),
    ] {
        write_word(&mut data, offset, value);
    }

    let records = data[WINDOWS_BUTTON_START..].chunks_exact_mut(WINDOWS_BUTTON_SIZE);
    for (slot, (record, action)) in records.zip(WINDOWS_BUTTON_ACTIONS).enumerate() {
        record[0] = slot as u8;
        record[1] = action;
        // Unused settings for repeated click, then the positions of the macro and the
        // shortcut in the lists of the Windows app. The positions are unknown here.
        record[8..10].copy_from_slice(&[50, 2]);
        record[0x430..0x438].fill(0xff);
    }
    let actions = profile
        .button_actions()
        .into_iter()
        .zip(main.button_actions());
    for (index, (action, default)) in actions.enumerate() {
        let start = WINDOWS_BUTTON_START + WINDOWS_BUTTON_SLOTS[index] * WINDOWS_BUTTON_SIZE;
        let record = &mut data[start..start + WINDOWS_BUTTON_SIZE];
        record[1] = action.or(default).unwrap_or_default();
        if let Some(shortcut) = profile.shortcuts[index] {
            record[3] = shortcut.key;
            record[7] = shortcut.modifiers;
        }
        let binding = profile.macro_bindings[index].as_ref();
        let Some(entry) =
            binding.and_then(|name| profile.macros.iter().find(|entry| entry.name == *name))
        else {
            continue;
        };
        let (mode, count) = match profile.macro_repeats[index] {
            MacroRepeat::Times(count) => (0, count),
            MacroRepeat::UntilPressed => (1, 1),
            MacroRepeat::WhileHeld => (2, 1),
        };
        record[0xc] = mode;
        write_windows_name(
            &mut record[0x10..0x40],
            &entry.name,
            WINDOWS_MACRO_NAME_LIMIT,
        );
        write_word(record, 0x40, count.into());
        write_word(record, 0x44, entry.events.len() as u32);
        write_windows_events(&mut record[0x440..], &entry.events);
    }
    data
}

fn lost_in_windows(profile: &Profile) -> Vec<String> {
    let mut lost = Vec::new();
    if profile
        .temporary_dpi
        .iter()
        .flatten()
        .any(|&dpi| dpi != WINDOWS_TEMPORARY_DPI)
    {
        lost.push(format!(
            "The temporary DPI was set to {WINDOWS_TEMPORARY_DPI}."
        ));
    }
    let (used, unused): (Vec<_>, Vec<_>) = profile
        .macros
        .iter()
        .partition(|entry| profile.macro_bindings.contains(&Some(entry.name.clone())));
    if !unused.is_empty() {
        lost.push("Unused macros were left out.".into());
    }
    if used
        .iter()
        .any(|entry| entry.name.encode_utf16().count() > WINDOWS_MACRO_NAME_LIMIT)
    {
        lost.push(format!(
            "Macro names were cut to {WINDOWS_MACRO_NAME_LIMIT} characters."
        ));
    }
    lost
}

fn write_word(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// Write the start of a name that is too long.
fn write_windows_name(data: &mut [u8], name: &str, limit: usize) {
    let mut units = Vec::new();
    for character in name.trim().chars() {
        if units.len() + character.len_utf16() > limit {
            break;
        }
        units.extend_from_slice(character.encode_utf16(&mut [0; 2]));
    }
    for (target, unit) in data.chunks_exact_mut(2).zip(units) {
        target.copy_from_slice(&unit.to_le_bytes());
    }
}

fn write_windows_events(data: &mut [u8], events: &[MacroEvent]) {
    for (target, event) in data.chunks_exact_mut(4).zip(events) {
        target[0] = event.code;
        target[1] = if event.pressed { 1 } else { 2 };
        target[2..].copy_from_slice(&event.delay_ms.to_le_bytes());
    }
}

pub(crate) fn dpi_index(dpi: u16) -> Option<usize> {
    match dpi {
        50..=10000 if dpi % 50 == 0 => Some(usize::from(dpi / 50 - 1)),
        10100..=12000 if dpi % 100 == 0 => Some(usize::from(dpi / 100 + 99)),
        _ => None,
    }
}

pub(crate) fn dpi_at(index: usize) -> u16 {
    if index < 200 {
        (index as u16 + 1) * 50
    } else {
        (index as u16 - 99) * 100
    }
}

fn check_range(
    value: Option<u16>,
    min: u16,
    max: u16,
    step: u16,
    label: &str,
) -> Result<(), String> {
    if value.is_some_and(|value| !(min..=max).contains(&value) || (value - min) % step != 0) {
        return Err(format!(
            "{label} must be {min}–{max} in steps of {step}, or unset."
        ));
    }
    Ok(())
}

fn read_word(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        data[offset..offset + 4]
            .try_into()
            .expect("fixed record layout"),
    )
}

fn scaled_word(word: u32, scale: u16) -> Result<Option<u16>, String> {
    let value = u16::try_from(word)
        .ok()
        .and_then(|word| word.checked_mul(scale))
        .ok_or("Windows profile setting is out of range.")?;
    Ok((value != 0).then_some(value))
}

/// Names are UTF-16 text that ends at the first zero character.
fn windows_name(bytes: &[u8], fallback: &str) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16(&units)
        .ok()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fallback.into())
}

fn windows_events(bytes: &[u8], count: u32) -> Result<Vec<MacroEvent>, String> {
    if count > MACRO_EVENT_LIMIT as u32 || bytes.len() < count as usize * 4 {
        return Err("Invalid Windows macro event count.".into());
    }
    bytes[..count as usize * 4]
        .chunks_exact(4)
        .map(|event| {
            let pressed = match event[1] {
                1 => true,
                2 => false,
                _ => return Err("Invalid Windows macro event type.".into()),
            };
            if event[0] == 0 {
                return Err("Invalid Windows macro key code.".into());
            }
            Ok(MacroEvent {
                code: event[0],
                pressed,
                delay_ms: u16::from_le_bytes([event[2], event[3]]),
            })
        })
        .collect()
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
}

fn read_limited(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    if !path
        .metadata()
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("Choose a regular file.".into());
    }
    let file = File::open(path).map_err(|error| error.to_string())?;
    if !file
        .metadata()
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("Choose a regular file.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > limit {
        return Err("File is too large.".into());
    }
    Ok(bytes)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static NONCE: AtomicU64 = AtomicU64::new(0);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let (temporary, mut file) = loop {
        let nonce = NONCE.fetch_add(1, Ordering::Relaxed);
        let temporary = path.with_file_name(format!(".tanto-{}-{nonce}.tmp", std::process::id()));
        match options.open(&temporary) {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| std::fs::rename(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}
