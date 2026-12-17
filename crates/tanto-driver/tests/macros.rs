use tanto_driver::profile::{MACRO, Macro, MacroEvent, MacroRepeat, Profile};
use tanto_driver::protocol::{PreparedProfile, Report, prepare_block};

const A: u8 = 0x04;
const B: u8 = 0x05;

fn event(code: u8, pressed: bool, delay_ms: u16) -> MacroEvent {
    MacroEvent {
        code,
        pressed,
        delay_ms,
    }
}

/// Main, with the back button playing this macro.
fn profile(events: Vec<MacroEvent>, repeat: MacroRepeat) -> Profile {
    let mut profile = Profile::main();
    profile.macros.push(Macro {
        name: "Test".into(),
        events,
    });
    profile.back_action = Some(MACRO);
    profile.macro_bindings[5] = Some("Test".into());
    profile.macro_repeats[5] = repeat;
    profile
}

fn steps(events: Vec<MacroEvent>) -> Result<Vec<[u8; 2]>, String> {
    let reports = prepare_block(&profile(events, MacroRepeat::default()), 0x08)?;
    let bytes = reports[1].bytes();
    let used = &bytes[29..29 + usize::from(bytes[28]) * 2];
    Ok(used
        .chunks_exact(2)
        .map(|step| [step[0], step[1]])
        .collect())
}

/// This macro was accepted and played by a mouse over the receiver.
#[test]
fn encodes_the_macro_report_and_its_button() {
    let events = vec![
        event(A, true, 110),
        event(A, false, 310),
        event(B, true, 510),
        event(B, false, 710),
    ];
    let prepared = PreparedProfile::new(&profile(events, MacroRepeat::Times(2))).unwrap();
    let reports = prepared.reports();
    assert_eq!(reports.len(), 5);
    assert_eq!(reports[3].bytes()[24..27], [0x12, 0, 8]);
    assert_eq!(reports[4].bytes().len(), 131);

    let mut first = [0; 64];
    first[..9].copy_from_slice(&[9, 0x40, 8, 0, 0, 0, 0, 0, 2]);
    first[9..13].copy_from_slice(b"Test");
    first[29..38].copy_from_slice(&[4, 0x0b, A, 0x9f, A, 0x33, B, 0xc7, B]);
    let mut second = [0; 64];
    second[..4].copy_from_slice(&[9, 0x40, 8, 1]);
    let mut last = [0; 64];
    last[..12].copy_from_slice(&[9, 0x0c, 8, 2, 0, 0, 0, 0, 0, 0, 0x03, 0x5c]);
    assert_eq!(reports[4].macro_parts(true), Some([first, second, last]));
    last[1] = 0x40;
    assert_eq!(reports[4].macro_parts(false), Some([first, second, last]));
    assert!(
        reports[..4]
            .iter()
            .all(|report| report.macro_parts(true).is_none())
    );
}

#[test]
fn cuts_a_long_name_at_a_whole_letter() {
    let mut profile = profile(
        vec![event(A, true, 10), event(A, false, 10)],
        MacroRepeat::default(),
    );
    profile.macros[0].name = "Nineteen letters ab\u{fc} and more".into();
    profile.macro_bindings[5] = Some(profile.macros[0].name.clone());
    let reports = prepare_block(&profile, 0x08).unwrap();
    assert_eq!(&reports[1].bytes()[8..28], b"Nineteen letters ab\0");
}

#[test]
fn encodes_how_often_a_macro_runs() {
    let events = vec![event(A, true, 10), event(A, false, 10)];
    for (repeat, mode, count) in [
        (MacroRepeat::Times(1), 0, 1),
        (MacroRepeat::Times(255), 0, 255),
        (MacroRepeat::UntilPressed, 1, 1),
        (MacroRepeat::WhileHeld, 2, 1),
    ] {
        let reports = prepare_block(&profile(events.clone(), repeat), 0x08).unwrap();
        let bytes = reports[1].bytes();
        assert_eq!((bytes[3], bytes[7]), (mode, count));
    }
    assert!(prepare_block(&profile(events, MacroRepeat::Times(0)), 0x08).is_err());
}

#[test]
fn encodes_short_and_long_delays() {
    let release = |delay| event(A, false, delay);
    assert_eq!(
        steps(vec![event(A, true, 0), release(1270)]).unwrap(),
        [[1, A], [0xff, A]]
    );
    // Three seconds were measured on a mouse as 15 waits of 200 ms.
    assert_eq!(
        steps(vec![event(A, true, 3000), release(1290)]).unwrap(),
        [[1, A], [15, 3], [0x80 | 9, A], [6, 3]]
    );
    assert_eq!(
        steps(vec![event(A, true, 65535), release(20)]).unwrap(),
        [[14, A], [127, 3], [127, 3], [73, 3], [0x82, A]]
    );
}

#[test]
fn rejects_macros_that_the_mouse_cannot_play() {
    let error = |events| steps(events).unwrap_err();
    assert!(error(vec![]).contains("no steps"));
    assert!(error(vec![event(A, true, 10)]).contains("not released"));
    assert!(error(vec![event(0x03, false, 10)]).contains("not supported"));
    let long = (0..46).map(|step| event(A, step % 2 == 0, 5000)).collect();
    assert!(error(long).contains("too long"));
    // Left to middle click, back and forward.
    let clicks = (0xf1..=0xf5).flat_map(|code| [event(code, true, 10), event(code, false, 10)]);
    assert_eq!(steps(clicks.collect()).unwrap().len(), 10);

    let mut unset = profile(vec![event(A, true, 10)], MacroRepeat::default());
    unset.macro_bindings[5] = None;
    assert!(
        prepare_block(&unset, 0x08)
            .unwrap_err()
            .contains("choose the macro")
    );
}

#[test]
fn sends_only_macros_that_a_button_uses() {
    let events = vec![event(A, true, 10), event(A, false, 10)];
    let mut profile = profile(events, MacroRepeat::WhileHeld);
    profile.forward_action = Some(MACRO);
    profile.macro_bindings[4] = Some("Test".into());
    let slots = |profile: &Profile| -> Vec<u8> {
        let reports = prepare_block(profile, 0x08).unwrap();
        let macros = reports
            .iter()
            .filter(|report| matches!(report, Report::Macro(_)));
        macros.map(|report| report.bytes()[2]).collect()
    };
    assert_eq!(slots(&profile), [7, 8]);
    profile.back_action = Some(0);
    profile.macro_bindings[5] = None;
    assert_eq!(slots(&profile), [7]);

    let stored = Profile::from_json(profile.to_json().unwrap().as_bytes()).unwrap();
    assert_eq!(stored, profile);
    // Profiles from earlier versions have no repeat settings.
    let mut old: serde_json::Value = serde_json::from_str(&profile.to_json().unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("macro_repeats");
    let old = Profile::from_json(old.to_string().as_bytes()).unwrap();
    assert_eq!(old.macro_repeats, [MacroRepeat::Times(1); 6]);
}

#[test]
fn every_key_can_be_recorded_once() {
    use tanto_driver::{LINUX_KEYS, MACRO_EXTRA_KEYS, SHORTCUT_KEYS};
    let keys = SHORTCUT_KEYS.iter().chain(MACRO_EXTRA_KEYS);
    let mut named: Vec<u8> = keys.map(|key| key.0).filter(|code| *code < 0xf1).collect();
    let mut recorded: Vec<u8> = LINUX_KEYS.iter().map(|key| key.1).collect();
    named.sort_unstable();
    recorded.sort_unstable();
    assert_eq!(recorded, named);
    // KEY_A, KEY_Q, KEY_LEFTSHIFT, KEY_F24 from linux/input-event-codes.h.
    for pair in [(30, 0x04), (16, 0x14), (42, 0xe1), (194, 0x73)] {
        assert!(LINUX_KEYS.contains(&pair));
    }
}
