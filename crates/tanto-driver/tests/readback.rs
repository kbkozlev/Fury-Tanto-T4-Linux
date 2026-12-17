use tanto_driver::profile::{
    CUSTOM_SHORTCUT, MACRO, Macro, MacroEvent, MacroRepeat, Profile, TEMPORARY_DPI,
};
use tanto_driver::profile::{DpiStage, Shortcut};
use tanto_driver::protocol::{PreparedProfile, Report};
use tanto_driver::readback::{
    MouseSettings, access_granted, access_request, is_reply, is_settings_report, is_stored,
    macro_access_request, macro_numbers,
};

/// What a real mouse returned: first over the receiver, then over the cable.
const RECEIVER: [&str; 4] = [
    "043a0100017f00001225384b70a98d0000000000000001 00 03ff000000ff000000ff00ffffffff00ff00ffffffffffffff0111d6",
    "0511010033c80000ff3c04023a",
    "060b0101fe00000000",
    "083d0102000003000004 00000d00003c00000d00000100000100003c00000100000100000100000100000100000100000100000a000009000000b7",
];
const CABLE_LENGTHS: [u8; 4] = [0x38, 0x0f, 0x09, 0x3b];

fn from_hex(text: &str) -> Vec<u8> {
    let digits: Vec<_> = text.chars().filter(|digit| *digit != ' ').collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(&pair.iter().collect::<String>(), 16).unwrap())
        .collect()
}

fn mouse_reports() -> Vec<Vec<u8>> {
    RECEIVER.map(from_hex).to_vec()
}

fn written(profile: &Profile) -> Vec<Vec<u8>> {
    let prepared = PreparedProfile::new(profile).unwrap();
    let reports = prepared.reports().iter();
    reports
        .filter(|report| !matches!(report, Report::Macro(_)))
        .map(|report| report.bytes().to_vec())
        .collect()
}

#[test]
fn decodes_what_a_real_mouse_returned() {
    let mut reports = mouse_reports();
    let settings = MouseSettings::decode(&reports).unwrap();
    let mut expected = Profile::main();
    expected.active_stage = Some(3);
    expected.advanced.sleep_seconds = Some(1800);
    expected.advanced.hibernation_minutes = Some(60);
    assert_eq!(settings.profile(), &expected);
    assert!(!settings.lost_macro());

    for (report, length) in reports.iter_mut().zip(CABLE_LENGTHS) {
        report[1] = length;
    }
    assert_eq!(MouseSettings::decode(&reports).unwrap(), settings);
}

#[test]
fn rejects_reports_that_are_damaged_or_unknown() {
    for index in 0..4 {
        let mut reports = mouse_reports();
        reports[index][3] ^= 0x40;
        assert!(MouseSettings::decode(&reports).is_err(), "report {index}");
        let mut reports = mouse_reports();
        reports[index].pop();
        assert!(MouseSettings::decode(&reports).is_err(), "report {index}");
    }
    assert!(MouseSettings::decode(&mouse_reports()[..3]).is_err());
    // A real receiver returned this old reply when it was asked for the DPI report.
    let old = from_hex("083d0200000300000400000d00003c00000d0000060000050000");
    assert!(!is_settings_report(&old, 0x04));
    let mut other_set = mouse_reports().remove(0);
    other_set[2] = 2;
    assert!(!is_settings_report(&other_set, 0x04));

    // Valid checksums, but values that the driver does not know.
    for (report, byte, value) in [(0, 8, 0x07), (0, 16, 2), (0, 24, 9), (3, 3, 0x77)] {
        let mut reports = mouse_reports();
        let data = &mut reports[report];
        data[byte] = value;
        let end = data.len() - 2;
        let sum: u16 = data[3..end].iter().map(|&byte| u16::from(byte)).sum();
        data[end..].copy_from_slice(&sum.to_be_bytes());
        assert!(MouseSettings::decode(&reports).is_err(), "byte {byte}");
    }
}

#[test]
fn every_dpi_value_survives_a_round_trip() {
    for dpi in (50..=10_000)
        .step_by(50)
        .chain((10_100..=12_000).step_by(100))
    {
        let mut profile = Profile::main();
        profile.stages[2].dpi = Some(dpi);
        let settings = MouseSettings::decode(&written(&profile)).unwrap();
        assert_eq!(settings.profile(), &profile);
    }
}

#[test]
fn finds_the_profile_that_is_on_the_mouse() {
    let mut profile = Profile::main();
    profile.stages[4] = DpiStage {
        dpi: Some(10_100),
        enabled: false,
    };
    profile.polling_hz = Some(250);
    profile.advanced.angle_snapping = Some(true);
    profile.other_actions[2] = Some(CUSTOM_SHORTCUT);
    profile.shortcuts[2] = Some(Shortcut {
        modifiers: 5,
        key: 0x11,
    });
    profile.other_actions[3] = Some(TEMPORARY_DPI);
    profile.temporary_dpi[3] = Some(400);
    let settings = MouseSettings::decode(&written(&profile)).unwrap();
    assert_eq!(settings.profile(), &profile);
    assert!(settings.matches(&profile));
    assert!(!settings.matches(&Profile::main()));

    // The stage in use changes without the app, so it does not count.
    profile.active_stage = Some(6);
    assert!(settings.matches(&profile));
    profile.temporary_dpi[3] = Some(450);
    assert!(!settings.matches(&profile));

    // Unset values are written as those of Main.
    let main = MouseSettings::decode(&written(&Profile::main())).unwrap();
    assert!(main.matches(&Profile::default()));
}

/// What a real mouse returned: a macro that was never stored, one without a name
/// stored by an older version of this driver, and one with a name.
fn real_macros() -> [Vec<u8>; 3] {
    let mut empty = vec![0xff; 131];
    empty[..3].copy_from_slice(&[9, 0x85, 3]);
    let mut unnamed = vec![0; 131];
    unnamed[..8].copy_from_slice(&[9, 0x85, 6, 0, 0, 0, 0, 1]);
    unnamed[28..33].copy_from_slice(&[2, 5, 4, 0x85, 4]);
    unnamed[129] = 0x95;
    let mut named = from_hex("098507000000000247 72c3bcc39f652031");
    named.resize(28, 0);
    named.push(50);
    for key in 4..29 {
        named.extend([key + 1, key, (key + 1) | 0x80, key]);
    }
    named.extend([0x76, 0x17]);
    [empty, unnamed, named]
}

fn with_macro_button(index: usize, number: u8) -> Vec<Vec<u8>> {
    let mut reports = mouse_reports();
    let slot = [0, 1, 2, 5, 6, 7][index];
    let buttons = &mut reports[3];
    buttons[3 + slot * 3..6 + slot * 3].copy_from_slice(&[0x12, 0, number]);
    let sum: u16 = buttons[3..57].iter().map(|&byte| u16::from(byte)).sum();
    buttons[57..].copy_from_slice(&sum.to_be_bytes());
    reports
}

#[test]
fn decodes_macros_that_a_real_mouse_returned() {
    let [empty, unnamed, named] = real_macros();
    // The test macro had 50 steps. A profile holds 46, like the Windows app.
    let mut fits = named.clone();
    fits[28] = 46;
    fits[121..129].fill(0);
    let sum: u16 = fits[3..129].iter().map(|&byte| u16::from(byte)).sum();
    fits[129..].copy_from_slice(&sum.to_le_bytes());
    let mut reports = with_macro_button(4, 7);
    assert_eq!(macro_numbers(&reports[3]), [7]);
    assert!(macro_numbers(&mouse_reports()[3]).is_empty());
    reports.push(fits);
    let settings = MouseSettings::decode(&reports).unwrap();
    let profile = settings.profile();
    assert!(!settings.lost_macro());
    assert_eq!(
        profile.macro_bindings[4].as_deref(),
        Some("Gr\u{fc}\u{df}e 1")
    );
    assert_eq!(profile.macro_repeats[4], MacroRepeat::Times(2));
    assert_eq!(profile.macros[0].events.len(), 46);
    let mut reports = with_macro_button(4, 7);
    reports.push(named.clone());
    assert!(MouseSettings::decode(&reports).unwrap().lost_macro());

    let mut reports = with_macro_button(3, 6);
    reports.push(unnamed);
    let settings = MouseSettings::decode(&reports).unwrap();
    let name = settings.profile().macro_bindings[3].clone().unwrap();
    assert_eq!(name, "DPI button macro");
    let key = |pressed| MacroEvent {
        code: 4,
        pressed,
        delay_ms: 50,
    };
    assert_eq!(settings.profile().macros[0].events, [key(true), key(false)]);

    // Missing, never stored or damaged: the button has no macro chosen.
    let mut damaged = named;
    damaged[40] ^= 1;
    damaged[2] = 3;
    for lost in [None, Some(empty), Some(damaged)] {
        let mut reports = with_macro_button(2, 3);
        reports.extend(lost);
        let settings = MouseSettings::decode(&reports).unwrap();
        assert!(settings.lost_macro());
        assert_eq!(settings.profile().other_actions[2], Some(MACRO));
        // Sending it would replace the macro with nothing, so it must be chosen first.
        assert!(PreparedProfile::new(settings.profile()).is_err());
    }
}

fn macro_profile() -> Profile {
    let mut profile = Profile::main();
    let entry = |name: &str, delay_ms| Macro {
        name: name.into(),
        events: [true, false]
            .map(|pressed| MacroEvent {
                code: 0x06,
                pressed,
                delay_ms,
            })
            .to_vec(),
    };
    profile.macros = vec![entry("Copy", 10), entry("Slow", 1500), entry("Unused", 10)];
    profile.forward_action = Some(MACRO);
    profile.macro_bindings[4] = Some("Copy".into());
    profile.macro_repeats[4] = MacroRepeat::WhileHeld;
    profile.back_action = Some(MACRO);
    profile.macro_bindings[5] = Some("Slow".into());
    profile
}

fn all_written(profile: &Profile) -> Vec<Vec<u8>> {
    let prepared = PreparedProfile::new(profile).unwrap();
    let reports = prepared.reports().iter();
    reports.map(|report| report.bytes().to_vec()).collect()
}

#[test]
fn macros_survive_a_round_trip() {
    let mut profile = macro_profile();
    let settings = MouseSettings::decode(&all_written(&profile)).unwrap();
    assert!(settings.matches(&profile));
    profile.macros.pop();
    assert_eq!(settings.profile(), &profile);

    // Names do not count, because long ones are cut.
    profile.macros[0].name = "A name that is too long for the mouse".into();
    profile.macro_bindings[4] = Some(profile.macros[0].name.clone());
    assert!(settings.matches(&profile));
    let mut other = profile.clone();
    other.macros[0].events[0].delay_ms = 100;
    assert!(!settings.matches(&other));
    let mut other = profile.clone();
    other.macro_repeats[4] = MacroRepeat::Times(1);
    assert!(!settings.matches(&other));
    assert!(
        !MouseSettings::decode(&written(&profile))
            .unwrap()
            .matches(&profile)
    );
}

#[test]
fn one_macro_on_two_buttons_stays_one_macro() {
    let mut profile = macro_profile();
    profile.macro_bindings[5] = Some("Copy".into());
    let settings = MouseSettings::decode(&all_written(&profile)).unwrap();
    assert_eq!(settings.profile().macros.len(), 1);
    assert_eq!(settings.profile().macro_bindings, profile.macro_bindings);

    // Different macros whose names are cut to the same text.
    let mut profile = macro_profile();
    for (index, end) in [(0, "one"), (1, "two")] {
        let name = format!("The same first letters {end}");
        profile.macro_bindings[4 + index] = Some(name.clone());
        profile.macros[index].name = name;
    }
    let settings = MouseSettings::decode(&all_written(&profile)).unwrap();
    let names: Vec<_> = settings
        .profile()
        .macros
        .iter()
        .map(|entry| &*entry.name)
        .collect();
    assert_eq!(names, ["The same first lette", "The same first lette 2"]);
    assert!(settings.matches(&profile));
}

#[test]
fn checks_that_a_macro_is_stored() {
    let prepared = PreparedProfile::new(&macro_profile()).unwrap();
    let sent = &prepared.reports()[4];
    let mut read = sent.bytes().to_vec();
    read[1] += 2;
    read[129..].reverse();
    assert!(is_stored(sent, &read));
    assert!(!is_stored(sent, &real_macros()[2]));
    assert!(!is_stored(sent, prepared.reports()[5].bytes()));
}

#[test]
fn compares_what_was_sent_with_what_is_stored() {
    let mut profile = Profile::main();
    profile.active_stage = Some(3);
    profile.advanced.sleep_seconds = Some(1800);
    profile.advanced.hibernation_minutes = Some(60);
    let prepared = PreparedProfile::new(&profile).unwrap();
    for (sent, read) in prepared.reports().iter().zip(mouse_reports()) {
        assert!(is_stored(sent, &read), "{}", sent.name());
    }
    // The DPI button may have switched the stage in the meantime.
    profile.active_stage = Some(1);
    let dpi = PreparedProfile::new(&profile).unwrap().reports()[0];
    assert!(is_stored(&dpi, &mouse_reports()[0]));
    profile.stages[0].dpi = Some(850);
    let dpi = PreparedProfile::new(&profile).unwrap().reports()[0];
    assert!(!is_stored(&dpi, &mouse_reports()[0]));
    assert!(!is_stored(&dpi, &mouse_reports()[1]));
}

#[test]
fn asks_only_for_the_settings_reports() {
    assert_eq!(access_request(0x04), Some([0xa0, 4, 0x38, 0, 1, 0, 0, 0]));
    let allowed: Vec<_> = (0..=255)
        .filter(|id| access_request(*id).is_some())
        .collect();
    assert_eq!(allowed, [0x04, 0x05, 0x06, 0x08]);
    let request = macro_access_request(7);
    assert_eq!(request, [0xa0, 9, 0x83, 0, 7, 0, 0, 0]);
    assert!(is_reply(&request, &real_macros()[2]));
    assert!(!is_reply(&request, &real_macros()[1]));
    assert!(access_granted(&[0xa0, 1, 0, 0, 0, 0, 0, 0]));
    assert!(!access_granted(&[0xa0, 0]));
    assert!(!access_granted(&[]));
}
