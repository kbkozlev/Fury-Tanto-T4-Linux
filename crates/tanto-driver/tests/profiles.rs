use serde_json::{Value, json};
use tanto_driver::profile::{Macro, MacroEvent, Profile};

#[test]
fn round_trips_original_profile_format_and_reads_old_hibernation_key() {
    let mut profile = Profile::main();
    profile.forward_action = Some(0x11);
    profile.macros.push(Macro {
        name: "Quick test".into(),
        events: vec![MacroEvent {
            code: 4,
            pressed: true,
            delay_ms: 23,
        }],
    });
    profile.macro_bindings[4] = Some("Quick test".into());
    let json = profile.to_json().unwrap();
    assert_eq!(Profile::from_json(json.as_bytes()).unwrap(), profile);
    let mut original: Value = serde_json::from_str(&json).unwrap();
    original["advanced"]["sleep_minutes"] = json!(33);
    assert_eq!(
        Profile::from_json(original.to_string().as_bytes()).unwrap(),
        profile
    );
    original["advanced"]
        .as_object_mut()
        .unwrap()
        .remove("hibernation_minutes");
    assert_eq!(
        Profile::from_json(original.to_string().as_bytes())
            .unwrap()
            .advanced
            .hibernation_minutes,
        Some(33)
    );
}

#[test]
fn imports_windows_profile_with_a_macro_without_treating_it_as_wire_data() {
    let mut data = vec![0; 0x80e0];
    for (offset, value) in [
        (0x8c4, 201_u32),
        (0x904, 1),
        (0x92c, 10),
        (0x930, 1),
        (0x958, 4),
    ] {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    let base = 0x9a0 + 6 * 0x4f8;
    data[base + 1] = 0x11;
    data[base + 0x10..base + 0x14].copy_from_slice(b"Test");
    data[base + 0x44] = 1;
    data[base + 0x440..base + 0x444].copy_from_slice(&[4, 1, 5, 0]);
    let profile = Profile::from_windows(&data).unwrap();
    assert_eq!(profile.stages[0].dpi, Some(10100));
    assert_eq!(profile.active_stage, Some(1));
    assert_eq!(profile.advanced.sleep_seconds, Some(30));
    assert_eq!(profile.macro_bindings[4].as_deref(), Some("Test"));
    assert_eq!(
        profile.macros[0].events[0],
        MacroEvent {
            code: 4,
            pressed: true,
            delay_ms: 5
        }
    );
    assert!(Profile::from_windows(&data[..data.len() - 1]).is_err());
    data[base + 0x44] = 47;
    assert!(Profile::from_windows(&data).is_err());
}

#[test]
fn legacy_profiles_drop_the_extra_stage_and_keep_a_supported_selection() {
    let mut profile = Profile::main();
    profile.stages[0].enabled = false;
    let mut legacy: Value = serde_json::from_str(&profile.to_json().unwrap()).unwrap();
    legacy["stages"]
        .as_array_mut()
        .unwrap()
        .push(json!({"dpi": 1000, "enabled": true}));
    legacy["active_stage"] = json!(8);
    let imported = Profile::from_json(legacy.to_string().as_bytes()).unwrap();
    assert_eq!(imported, profile);
    assert_eq!(imported.stages.len(), 7);

    let mut windows = vec![0; 0x80e0];
    windows[0x8c4 + 4] = 32; // 1,600 DPI in the second supported stage.
    windows[0x904 + 4] = 1;
    windows[0x8c4 + 7 * 4] = 40;
    windows[0x904 + 7 * 4] = 1;
    windows[0x934] = 7; // Legacy zero-based stage eight.
    let imported = Profile::from_windows(&windows).unwrap();
    assert_eq!(imported.stages.len(), 7);
    assert_eq!(imported.stages[1].dpi, Some(1600));
    assert_eq!(imported.active_stage, Some(2));
}
