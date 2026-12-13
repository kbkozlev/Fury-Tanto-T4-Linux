use tanto_driver::profile::{DpiStage, Profile};
use tanto_driver::protocol::{PreparedProfile, decode_wired_dpi_stage, polling_report};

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
    profile.forward_action = Some(0x11);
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
