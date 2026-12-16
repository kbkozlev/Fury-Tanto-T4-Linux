use serde_json::{Value, json};
use std::path::Path;
use tanto_driver::profile::{
    Advanced, CUSTOM_SHORTCUT, MACRO, MACRO_EVENT_LIMIT, Macro, MacroEvent, MacroRepeat, Profile,
    Shortcut, TEMPORARY_DPI, export_windows_macro, export_windows_profile, import_windows_macro,
};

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
    data[base + 0x10..base + 0x18].copy_from_slice(b"T\0e\0s\0t\0");
    data[base + 0x44] = 1;
    data[base + 0x40] = 3;
    data[base + 0x440..base + 0x444].copy_from_slice(&[4, 1, 5, 0]);
    let profile = Profile::from_windows(&data).unwrap();
    assert_eq!(profile.stages[0].dpi, Some(10100));
    assert_eq!(profile.active_stage, Some(1));
    assert_eq!(profile.advanced.sleep_seconds, Some(30));
    assert_eq!(profile.macro_bindings[4].as_deref(), Some("Test"));
    assert_eq!(profile.macro_repeats[4], MacroRepeat::Times(3));
    data[base + 0xc] = 2;
    let held = Profile::from_windows(&data).unwrap();
    assert_eq!(held.macro_repeats[4], MacroRepeat::WhileHeld);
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

#[test]
fn keeps_custom_shortcuts_in_json_and_windows_imports() {
    let mut profile = Profile::main();
    profile.back_action = Some(CUSTOM_SHORTCUT);
    profile.shortcuts[5] = Some(Shortcut {
        modifiers: 3,
        key: 0x17,
    });
    let json = profile.to_json().unwrap();
    assert_eq!(Profile::from_json(json.as_bytes()).unwrap(), profile);

    // Profiles saved before shortcuts were supported have no such field.
    let mut older: Value = serde_json::from_str(&Profile::main().to_json().unwrap()).unwrap();
    older.as_object_mut().unwrap().remove("shortcuts");
    assert_eq!(
        Profile::from_json(older.to_string().as_bytes()).unwrap(),
        Profile::main()
    );

    let mut windows = vec![0; 0x80e0];
    let base = 0x9a0 + 7 * 0x4f8;
    windows[base + 1] = CUSTOM_SHORTCUT;
    windows[base + 3] = 0x17;
    windows[base + 7] = 3;
    let imported = Profile::from_windows(&windows).unwrap();
    assert_eq!(imported.shortcuts[5], profile.shortcuts[5]);
    windows[base + 3] = 0xff;
    let imported = Profile::from_windows(&windows).unwrap();
    assert_eq!(imported.back_action, Some(CUSTOM_SHORTCUT));
    assert_eq!(imported.shortcuts[5], None);
}

/// The "Copy text" macro as it was entered in the Windows app.
fn copy_text() -> Macro {
    let event = |code, pressed, delay_ms| MacroEvent {
        code,
        pressed,
        delay_ms,
    };
    let mut events = vec![
        event(0xe0, true, 10), // Left Ctrl
        event(0x06, true, 10), // C
        event(0x06, false, 10),
        event(0xe0, false, 10),
        event(0x04, true, 10), // A
        event(0x04, false, 10),
    ];
    // Left, right, middle, forward and back.
    for code in [0xf1, 0xf2, 0xf3, 0xf5, 0xf4] {
        events.extend([event(code, true, 250), event(code, false, 250)]);
    }
    Macro {
        name: "Copy text".into(),
        events,
    }
}

#[test]
fn imports_a_macro_file_of_the_windows_app() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/windows.macro");
    assert_eq!(import_windows_macro(&path).unwrap(), copy_text());
}

#[test]
fn exports_a_macro_file_for_the_windows_app() {
    let folder = std::env::temp_dir().join(format!("tanto-export-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("export.macro");
    let mut entry = copy_text();
    export_windows_macro(&entry, &path).unwrap();
    // Exactly the file that the Windows app wrote for the same macro.
    assert_eq!(
        std::fs::read(&path).unwrap(),
        include_bytes!("data/windows.macro")
    );

    // The longest macro, with a name that is cut before a character of two units.
    entry.events = [true, false]
        .repeat(MACRO_EVENT_LIMIT / 2)
        .into_iter()
        .map(|pressed| MacroEvent {
            code: 0x04,
            pressed,
            delay_ms: 60_000,
        })
        .collect();
    entry.name = format!("{}🖱 and more", "a".repeat(19));
    export_windows_macro(&entry, &path).unwrap();
    let read = import_windows_macro(&path).unwrap();
    assert_eq!(read.name, "a".repeat(19));
    assert_eq!(read.events, entry.events);

    assert!(export_windows_macro(&entry, &folder.join("export.json")).is_err());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn imports_a_profile_file_of_the_windows_app() {
    let mut data = include_bytes!("data/windows.pro").to_vec();
    let profile = Profile::from_windows(&data).unwrap();
    assert_eq!(
        profile.stages.map(|stage| (stage.dpi, stage.enabled)),
        [850, 1600, 2400, 3200, 4800, 7200, 12000].map(|dpi| (Some(dpi), true))
    );
    assert_eq!(profile.active_stage, Some(3));
    assert_eq!(profile.polling_hz, Some(250));
    assert_eq!(
        profile.advanced,
        Advanced {
            hibernation_minutes: Some(30),
            debounce_ms: Some(22),
            lift_off_mm: Some(1),
            ripple_control: Some(false),
            angle_snapping: Some(true),
            sleep_seconds: Some(540),
        }
    );

    // Left click, right click, shortcut, then macros on DPI, forward and back.
    assert_eq!(
        profile.other_actions,
        [Some(1), Some(2), Some(CUSTOM_SHORTCUT), Some(MACRO)]
    );
    assert_eq!(profile.forward_action, Some(MACRO));
    assert_eq!(profile.back_action, Some(MACRO));
    let ctrl_shift_f5 = Shortcut {
        modifiers: 3,
        key: 0x3e,
    };
    assert_eq!(
        profile.shortcuts,
        [None, None, Some(ctrl_shift_f5), None, None, None]
    );
    let long_name = "Żółty macro 20 chars";
    assert_eq!(profile.macros.len(), 2);
    assert_eq!(profile.macros[0], copy_text());
    assert_eq!(profile.macros[1].name, long_name);
    assert_eq!(profile.macros[1].events.len(), 4);
    assert_eq!(
        profile.macro_bindings.each_ref().map(Option::as_deref),
        [
            None,
            None,
            None,
            Some("Copy text"),
            Some("Copy text"),
            Some(long_name)
        ]
    );
    assert_eq!(
        profile.macro_repeats[3..],
        [
            MacroRepeat::UntilPressed,
            MacroRepeat::Times(3),
            MacroRepeat::WhileHeld
        ]
    );

    for (value, rate) in [(0, 125), (1, 250), (2, 500), (3, 1000)] {
        data[0x938] = value;
        assert_eq!(Profile::from_windows(&data).unwrap().polling_hz, Some(rate));
    }
    data[0x938] = 4;
    assert!(Profile::from_windows(&data).is_err());
}

#[test]
fn exports_a_profile_file_for_the_windows_app() {
    let folder = std::env::temp_dir().join(format!("tanto-profile-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Profil1.pro");
    let mut original = include_bytes!("data/windows.pro").to_vec();
    let mut profile = Profile::from_windows(&original).unwrap();
    assert!(export_windows_profile(&profile, &path).unwrap().is_empty());
    // The same bytes, apart from where the Windows app had each macro in its own list.
    for slot in [3, 6, 7] {
        let start = 0x9a0 + slot * 0x4f8 + 0x430;
        original[start..start + 4].fill(0xff);
    }
    assert!(std::fs::read(&path).unwrap() == original);

    // Unset values become those of Main.
    let mut main = Profile::main();
    main.advanced.lift_off_mm = Some(1);
    for exported in [Profile::default(), Profile::main()] {
        assert!(export_windows_profile(&exported, &path).unwrap().is_empty());
        assert_eq!(Profile::load(&path).unwrap(), main);
    }

    profile.macros[1].name = "A name with more than 20 characters".into();
    profile.macro_bindings = [const { None }; 6];
    profile.macro_bindings[3] = Some(profile.macros[1].name.clone());
    profile.forward_action = Some(TEMPORARY_DPI);
    profile.temporary_dpi[4] = Some(400);
    let lost = export_windows_profile(&profile, &path).unwrap();
    assert_eq!(lost.len(), 3, "{lost:?}");
    let read = Profile::load(&path).unwrap();
    assert_eq!(read.forward_action, Some(TEMPORARY_DPI));
    assert_eq!(read.macros.len(), 1);
    assert_eq!(read.macros[0].name, "A name with more tha");

    assert!(export_windows_profile(&profile, &folder.join("a.json")).is_err());
    std::fs::remove_dir_all(folder).unwrap();
}
