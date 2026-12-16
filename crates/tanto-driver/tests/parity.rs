use tanto_driver::profile::{CUSTOM_SHORTCUT, DpiStage, Profile, Shortcut, TEMPORARY_DPI};
use tanto_driver::protocol::{
    Battery, PreparedProfile, decode_battery, decode_wired_dpi_stage, dpi_stage_report,
    polling_report,
};

// Independent fixtures from the existing Python encoder and known wired layout.
const MAIN: [&str; 4] = [
    "04 38 01 00 01 7F 00 00 12 25 38 4B 70 A9 8D 00 00 00 00 00 00 00 01 00 02 FF 00 00 00 FF 00 00 00 FF 00 FF FF FF FF 00 FF 00 FF FF FF FF FF FF FF 01 11 D5",
    "05 0F 01 00 03 A8 00 00 FF 01 04 01 AF",
    "06 09 01 01 FE 00 00 00 00",
    "08 3B 01 02 00 00 03 00 00 04 00 00 0D 00 00 3C 00 00 0D 00 00 01 00 00 01 00 00 3C 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 0A 00 00 09 00 00 00 B7",
];
const EDITED: [&str; 4] = [
    "04 38 01 01 00 7F 00 00 12 25 38 4B 70 A9 76 00 00 00 00 00 00 00 01 00 07 FF 00 00 00 FF 00 00 00 FF 00 FF FF FF FF 00 FF 00 FF FF FF FF FF FF FF 01 11 C3",
    "05 0F 01 00 13 F8 00 00 FF 3C 19 02 5F",
    "06 09 01 04 FB 00 00 00 00",
    "08 3B 01 02 00 00 03 00 00 04 00 00 0D 00 00 3C 00 00 0D 00 00 04 00 00 17 00 00 3C 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 01 00 00 0A 00 00 09 00 00 00 D0",
];

fn report_string(report: &[u8]) -> String {
    report
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn assert_reports(profile: &Profile, expected: [&str; 4]) {
    let prepared = PreparedProfile::new(profile).unwrap();
    for (report, expected) in prepared.reports().iter().zip(expected) {
        assert_eq!(report_string(report.bytes()), expected);
    }
}

#[test]
fn matches_main_and_edited_wire_reports() {
    assert_reports(&Profile::default(), MAIN);
    let mut profile = Profile::main();
    assert_reports(&profile, MAIN);

    let mut hibernation_only = profile.clone();
    hibernation_only.advanced.hibernation_minutes = Some(1);
    let mut expected = MAIN;
    expected[1] = "05 0F 01 00 03 18 00 00 FF 01 04 01 1F";
    assert_reports(&hibernation_only, expected);

    profile.stages[6] = DpiStage {
        dpi: Some(10100),
        enabled: true,
    };
    profile.active_stage = Some(7);
    profile.forward_action = Some(3);
    profile.back_action = Some(0x44);
    profile.polling_hz = Some(250);
    profile.advanced.hibernation_minutes = Some(31);
    profile.advanced.sleep_seconds = Some(1800);
    profile.advanced.debounce_ms = Some(50);
    profile.advanced.angle_snapping = Some(true);
    profile.advanced.ripple_control = Some(false);
    assert_reports(&profile, EDITED);
}

#[test]
fn encodes_disabled_stages_without_removing_their_dpi() {
    let mut profile = Profile::main();
    profile.stages[1].enabled = false;
    profile.active_stage = Some(1);
    let prepared = PreparedProfile::new(&profile).unwrap();
    let dpi = prepared.reports()[0].bytes();
    assert_eq!(dpi[5], 0b0111_1101);
    assert_eq!(dpi[9], 0x25); // Stage 2 retains its 1600 DPI code.
    assert_eq!(dpi[24], 1);

    for stage in &mut profile.stages {
        stage.enabled = false;
    }
    profile.active_stage = None;
    assert!(
        PreparedProfile::new(&profile)
            .unwrap_err()
            .contains("Enable at least one DPI stage")
    );
}

#[test]
fn every_polling_rate_and_stage_notification() {
    for (rate, interval) in [(125, 8), (250, 4), (500, 2), (1000, 1)] {
        assert_eq!(
            polling_report(rate).unwrap().bytes(),
            &[6, 9, 1, interval, !interval, 0, 0, 0, 0]
        );
    }
    assert!(polling_report(0).is_err());
    for stage in 1..=7 {
        assert_eq!(
            decode_wired_dpi_stage(&[3, 0x10, 0x10, stage, 0]),
            Some(stage)
        );
    }
    for invalid in [
        &[][..],
        &[3, 0x10, 0x10, 0, 0],
        &[3, 0x10, 0x10, 8, 0],
        &[3, 0x10, 0x10, 9, 0],
        &[3, 0x10, 0x10, 1, 1],
    ] {
        assert_eq!(decode_wired_dpi_stage(invalid), None);
    }
}

#[test]
fn rejects_local_only_and_invalid_values_before_any_transport() {
    let mut profile = Profile::main();
    profile.active_stage = Some(8);
    assert!(PreparedProfile::new(&profile).unwrap_err().contains("1–7"));

    profile.active_stage = Some(7);
    profile.stages[6].enabled = false;
    assert!(
        PreparedProfile::new(&profile)
            .unwrap_err()
            .contains("enabled")
    );

    profile.active_stage = Some(2);
    profile.forward_action = Some(0x0f);
    assert!(
        PreparedProfile::new(&profile)
            .unwrap_err()
            .contains("cannot be programmed")
    );

    profile.forward_action = None;
    profile.advanced.debounce_ms = Some(7);
    assert!(
        PreparedProfile::new(&profile)
            .unwrap_err()
            .contains("Debounce")
    );
}

#[test]
fn lift_off_distance_does_not_block_or_change_the_reports() {
    let mut profile = Profile::main();
    let without = PreparedProfile::new(&profile).unwrap();
    for distance in [1, 2] {
        profile.advanced.lift_off_mm = Some(distance);
        let with = PreparedProfile::new(&profile).unwrap();
        assert_eq!(with.reports(), without.reports());
    }
}

#[test]
fn encodes_repeated_click_also_from_windows_profiles() {
    let mut profile = Profile::main();
    profile.forward_action = Some(0x0a);
    assert_eq!(button_bytes(&profile, 6), [0x08, 0, 0]);

    let mut windows = vec![0; 0x80e0];
    windows[0x8c4] = 16; // 800 DPI in the first stage.
    windows[0x904] = 1;
    windows[0x9a1] = 0x01; // Left click on the left button.
    windows[0x9a1 + 7 * 0x4f8] = 0x0a;
    let imported = Profile::from_windows(&windows).unwrap();
    assert_eq!(button_bytes(&imported, 7), [0x08, 0, 0]);
}

#[test]
fn encodes_the_temporary_dpi_like_a_stage() {
    let mut profile = Profile::main();
    profile.back_action = Some(TEMPORARY_DPI);
    assert_eq!(button_bytes(&profile, 7), [0x10, 0, 0x03]);
    // The first three were measured on the mouse.
    for (dpi, code) in [(150, 0x03), (800, 0x12), (1600, 0x25), (10_000, 0xeb)] {
        profile.temporary_dpi[5] = Some(dpi);
        assert_eq!(button_bytes(&profile, 7), [0x10, 0, code]);
    }
    for dpi in [0, 25, 10_100] {
        profile.temporary_dpi[5] = Some(dpi);
        let error = PreparedProfile::new(&profile).unwrap_err();
        assert!(error.contains("50–10,000"), "{dpi}");
    }
    profile.temporary_dpi[5] = Some(400);
    profile.back_action = Some(0);
    assert!(PreparedProfile::new(&profile).is_err());
}

#[test]
fn keeps_the_temporary_dpi_in_json() {
    let mut profile = Profile::main();
    profile.forward_action = Some(TEMPORARY_DPI);
    profile.temporary_dpi[4] = Some(400);
    let json = profile.to_json().unwrap();
    assert_eq!(Profile::from_json(json.as_bytes()).unwrap(), profile);

    // Profiles saved before this have no such field.
    let older = json.replace("\"temporary_dpi\"", "\"unknown\"");
    let older = Profile::from_json(older.as_bytes()).unwrap();
    assert_eq!(older.temporary_dpi, [None; 6]);
    assert_eq!(button_bytes(&older, 6), [0x10, 0, 0x03]);
}

fn button_bytes(profile: &Profile, slot: usize) -> [u8; 3] {
    let prepared = PreparedProfile::new(profile).unwrap();
    let bytes = prepared.reports()[3].bytes();
    bytes[3 + slot * 3..6 + slot * 3].try_into().unwrap()
}

#[test]
fn encodes_ready_made_and_custom_shortcuts() {
    let mut profile = Profile::main();
    // Bytes from the button table in the Windows v1.1 app.
    for (action, expected) in [
        (0x21, [0x11, 0x01, 0x06]),
        (0x2a, [0x11, 0x04, 0x3d]),
        (0x2e, [0x11, 0x08, 0x0f]),
        (0x32, [0x11, 0x0a, 0x16]),
        (0x51, [0x11, 0x03, 0x12]),
    ] {
        profile.forward_action = Some(action);
        assert_eq!(button_bytes(&profile, 6), expected);
    }
    // Alt+F2 instead of Meta+R, which does not open a run dialog on Linux.
    profile.forward_action = Some(0x2d);
    assert_eq!(button_bytes(&profile, 6), [0x11, 0x04, 0x3b]);

    profile.forward_action = Some(CUSTOM_SHORTCUT);
    let missing = PreparedProfile::new(&profile).unwrap_err();
    assert!(missing.contains("choose the keys"));
    profile.shortcuts[4] = Some(Shortcut {
        modifiers: 0x05,
        key: 0x0e,
    });
    assert_eq!(button_bytes(&profile, 6), [0x11, 0x05, 0x0e]);
    let prepared = PreparedProfile::new(&profile).unwrap();
    let bytes = prepared.reports()[3].bytes();
    let sum: u16 = bytes[3..57].iter().map(|&byte| u16::from(byte)).sum();
    assert_eq!(bytes[57..], sum.to_be_bytes());

    for (modifiers, key) in [(0, 0), (0x10, 4), (1, 3), (1, 0xe0)] {
        profile.shortcuts[4] = Some(Shortcut { modifiers, key });
        assert!(PreparedProfile::new(&profile).is_err());
    }
    // Keys left behind on a button with another action are rejected.
    profile.shortcuts[4] = Some(Shortcut {
        modifiers: 1,
        key: 4,
    });
    profile.forward_action = Some(0);
    assert!(PreparedProfile::new(&profile).is_err());
}

#[test]
fn requires_a_left_click_on_any_button() {
    let mut profile = Profile::main();
    profile.other_actions[0] = Some(2);
    assert!(
        PreparedProfile::new(&profile)
            .unwrap_err()
            .contains("Left click")
    );
    profile.back_action = Some(1);
    assert!(PreparedProfile::new(&profile).is_ok());
    // An unset left button is written with Main's left click.
    profile.back_action = Some(0);
    profile.other_actions[0] = None;
    assert!(PreparedProfile::new(&profile).is_ok());
}

/// The first two messages were recorded from a mouse, over USB and the receiver.
#[test]
fn decodes_the_battery_level() {
    for (state, percent, charging) in [(3, 89, true), (1, 98, false), (2, 100, false)] {
        assert_eq!(
            decode_battery(&[3, 0x10, 0x40, state, percent]),
            Some(Battery { percent, charging })
        );
    }
    for invalid in [
        &[][..],
        &[3, 0x10, 0x40, 1],
        &[3, 0x10, 0x40, 1, 101],
        &[3, 0x10, 0x50, 0, 6],
        &[3, 0x10, 0x40, 1, 98, 0],
    ] {
        assert_eq!(decode_battery(invalid), None);
    }
}

// Measured on a mouse: the button reads slot 5, not slot 3 like in the Windows app.
#[test]
fn dpi_button_uses_the_slot_the_mouse_reads() {
    let main = Profile::main();
    assert_eq!(button_bytes(&main, 5), [0x0d, 0, 0]);
    let mut profile = main.clone();
    profile.other_actions[3] = Some(0x21);
    assert_eq!(button_bytes(&profile, 5), [0x11, 0x01, 0x06]);
    assert_eq!(button_bytes(&profile, 3), button_bytes(&main, 3));
}

#[test]
fn switching_the_stage_keeps_the_other_dpi_settings() {
    let mut profile = Profile::main();
    profile.stages[4].enabled = false;
    let before = PreparedProfile::new(&profile).unwrap().reports()[0];
    let after = dpi_stage_report(&profile, 6).unwrap();
    assert_eq!(after.bytes()[24], 6);
    assert_eq!(after.bytes()[..24], before.bytes()[..24]);
    assert!(dpi_stage_report(&profile, 5).is_err(), "stage 5 is off");
    assert!(dpi_stage_report(&profile, 0).is_err());
    assert!(dpi_stage_report(&profile, 8).is_err());
}
