//! Compares the tables and examples of docs/protocol.md with the driver. The notes must
//! be enough to write another driver, so they may not differ from this one.
use std::collections::{BTreeMap, HashSet};
use tanto_driver::profile::{
    CUSTOM_SHORTCUT, MACRO, Macro, MacroEvent, MacroRepeat, Profile, Shortcut, TEMPORARY_DPI,
    export_windows_profile,
};
use tanto_driver::protocol::{
    Battery, PreparedProfile, Report, decode_battery, decode_wired_dpi_stage, decode_write_receipt,
    polling_report,
};
use tanto_driver::readback::{MouseSettings, access_request, macro_access_request};
use tanto_driver::{ACTIONS, MACRO_EXTRA_KEYS, SHORTCUT_KEYS};

const NOTES: &str = include_str!("../../../docs/protocol.md");
const RULES: &str = include_str!("../../../packaging/71-tanto-t4.rules");

/// Every heading with its level and the text below it, without the parts of other headings.
fn headings() -> Vec<(usize, &'static str, String)> {
    let mut found: Vec<(usize, &str, String)> = Vec::new();
    let mut code = false;
    for line in NOTES.lines() {
        code ^= line.starts_with("```");
        let level = line.bytes().take_while(|&byte| byte == b'#').count();
        if !code && level > 0 {
            found.push((level, line[level..].trim(), String::new()));
        } else if let Some((_, _, text)) = found.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    found
}

/// The text below the only heading with this name, up to the next heading.
fn section(name: &str) -> String {
    let mut found = headings().into_iter().filter(|heading| heading.1 == name);
    let (_, _, text) = found.next().unwrap_or_else(|| panic!("no heading {name}"));
    assert!(found.next().is_none(), "several headings {name}");
    text
}

/// The tables of a text, without their titles and without the marks for code.
fn tables(text: &str) -> Vec<Vec<Vec<String>>> {
    let mut tables = vec![Vec::new()];
    for line in text.lines().map(str::trim) {
        if let Some(row) = line
            .strip_prefix('|')
            .and_then(|line| line.strip_suffix('|'))
        {
            let cells: Vec<_> = row.split('|').map(|cell| plain(cell.trim())).collect();
            tables.last_mut().unwrap().push(cells);
        } else if !tables.last().unwrap().is_empty() {
            tables.push(Vec::new());
        }
    }
    tables.retain(|table| !table.is_empty());
    for table in &mut tables {
        assert!(
            table[1].iter().all(|cell| cell == "---"),
            "table without a title"
        );
        table.drain(..2);
    }
    tables
}

/// Remove the marks for code, and the backslash in front of a character with a meaning.
fn plain(cell: &str) -> String {
    let mut text = String::new();
    let mut characters = cell.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => text.extend(characters.next()),
            '`' => {}
            _ => text.push(character),
        }
    }
    text
}

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|byte| u8::from_str_radix(byte, 16).unwrap_or_else(|_| panic!("not hex: {byte}")))
        .collect()
}

/// The numbers of `8` or `8–14`.
fn range(text: &str) -> std::ops::RangeInclusive<usize> {
    let (first, last) = text.split_once('–').unwrap_or((text, text));
    first.parse().unwrap()..=last.parse().unwrap()
}

/// The blocks of bytes below a heading.
fn blocks(name: &str) -> Vec<Vec<u8>> {
    section(name)
        .split("```")
        .skip(1)
        .step_by(2)
        .map(|block| hex(block.strip_prefix("text").unwrap()))
        .collect()
}

fn reports(profile: &Profile) -> Vec<Report> {
    PreparedProfile::new(profile).unwrap().reports().to_vec()
}

#[test]
fn default_bytes_are_those_of_main() {
    let main = reports(&Profile::main());
    for (heading, report) in [
        "5.1 DPI report, `0x04`",
        "5.2 Power report, `0x05`",
        "5.3 Polling report, `0x06`",
        "5.4 Button report, `0x08`",
    ]
    .into_iter()
    .zip(&main)
    {
        let mut bytes = Vec::new();
        for row in &tables(&section(heading))[0] {
            assert_eq!(*range(&row[0]).start(), bytes.len(), "{heading}: {row:?}");
            bytes.extend(hex(&row[1]));
            assert_eq!(*range(&row[0]).end() + 1, bytes.len(), "{heading}: {row:?}");
        }
        assert_eq!(bytes, report.bytes(), "{heading}");
    }

    let overview = tables(&section("1. How it works")).remove(0);
    assert_eq!(overview.len(), 5);
    for (row, length) in overview.iter().zip([52, 13, 9, 59, 131]) {
        assert_eq!(row[1], length.to_string());
    }
}

fn changed(change: impl FnOnce(&mut Profile)) -> Vec<Report> {
    let mut profile = Profile::main();
    change(&mut profile);
    reports(&profile)
}

/// The rows of a table explain bytes of the example above it.
fn check_explanation(heading: &str, report: &[u8]) {
    for row in &tables(&section(heading))[0] {
        assert_eq!(hex(&row[1]), report[range(&row[0])], "{heading}: {row:?}");
    }
}

#[test]
fn examples_are_what_the_driver_sends() {
    let dpi = changed(|profile| {
        profile.stages[0].dpi = Some(400);
        profile.stages[6].enabled = false;
        profile.active_stage = Some(1);
    });
    assert_eq!(blocks("Example: DPI"), [dpi[0].bytes()]);
    check_explanation("Example: DPI", dpi[0].bytes());

    let power = changed(|profile| {
        profile.advanced.sleep_seconds = Some(600);
        profile.advanced.hibernation_minutes = Some(30);
        profile.advanced.debounce_ms = Some(8);
    });
    assert_eq!(blocks("Example: power"), [power[1].bytes()]);
    check_explanation("Example: power", power[1].bytes());

    // The same report is the first change over every connection.
    assert_eq!(blocks("2. A first change"), [power[1].bytes()]);
    let bytes = power[1].bytes().iter();
    let row: Vec<_> = bytes.clone().map(|byte| format!("{byte:02x}")).collect();
    assert!(section("Over USB").contains(&format!("fromhex(\"{}\")", row.join(" "))));
    let row: Vec<_> = bytes.map(|byte| format!("{byte:#04x}")).collect();
    assert!(NOTES.contains(&format!("write \"{}\" 0 request", row.join(" "))));

    let polling = polling_report(500).unwrap();
    assert_eq!(blocks("Example: polling"), [polling.bytes()]);

    let buttons = changed(|profile| {
        profile.forward_action = Some(4);
        profile.back_action = Some(CUSTOM_SHORTCUT);
        profile.shortcuts[5] = Some(Shortcut {
            modifiers: 3,
            key: 0x17,
        });
    });
    assert_eq!(blocks("Example: buttons"), [buttons[3].bytes()]);
    check_explanation("Example: buttons", buttons[3].bytes());
}

#[test]
fn macro_example_is_what_the_driver_sends() {
    let event = |code, pressed, delay_ms| MacroEvent {
        code,
        pressed,
        delay_ms,
    };
    let reports = changed(|profile| {
        profile.macros.push(Macro {
            name: "Copy".into(),
            events: vec![
                event(0xe0, true, 10),
                event(0x06, true, 10),
                event(0x06, false, 10),
                event(0xe0, false, 1500),
            ],
        });
        profile.back_action = Some(MACRO);
        profile.macro_bindings[5] = Some("Copy".into());
        profile.macro_repeats[5] = MacroRepeat::Times(2);
    });
    assert_eq!(reports[3].bytes()[24..27], hex("12 00 08"));
    let bytes = reports[4].bytes();
    assert_eq!(blocks("Example: macro"), [bytes]);
    let steps = tables(&section("Example: macro")).remove(0);
    let steps: Vec<u8> = steps.iter().flat_map(|row| hex(&row[1])).collect();
    assert_eq!(steps, bytes[29..29 + 2 * usize::from(bytes[28])]);
    assert_eq!(
        blocks("Sending a macro"),
        reports[4].macro_parts(true).unwrap()
    );
}

#[test]
fn every_dpi_code_is_listed() {
    let mut listed = 0;
    for (high, (table, step)) in tables(&section("10.1 DPI codes"))
        .into_iter()
        .zip([50, 100])
        .enumerate()
    {
        for row in table {
            let first: u16 = row[0].parse().unwrap();
            for (column, code) in row[1..].iter().enumerate() {
                let dpi = first + column as u16 * step;
                let reports = changed(|profile| profile.stages[1].dpi = Some(dpi));
                let bytes = reports[0].bytes();
                assert_eq!(hex(code), [bytes[9]], "{dpi} DPI");
                assert_eq!(usize::from(bytes[17]), high, "{dpi} DPI");
                listed += 1;
            }
        }
    }
    assert_eq!(listed, 220);
}

#[test]
fn every_button_action_is_listed() {
    let listed = tables(&section("10.2 Button actions")).remove(0);
    assert_eq!(listed.len(), ACTIONS.len());
    for (row, (action, name, bytes)) in listed.iter().zip(ACTIONS) {
        assert_eq!(hex(&row[2]), [*action], "{name}");
        assert_eq!(row[1], name.trim_end_matches('…'));
        match (*action, bytes) {
            (_, Some(bytes)) => assert_eq!(hex(&row[0]), bytes, "{name}"),
            (CUSTOM_SHORTCUT, None) => assert_eq!(row[0], "11 modifiers key"),
            (MACRO, None) => assert_eq!(row[0], "12 00 number"),
            (TEMPORARY_DPI, None) => assert_eq!(row[0], "10 00 code"),
            _ => panic!("{name} has no bytes"),
        }
    }
    let reports = changed(|profile| {
        profile.back_action = Some(TEMPORARY_DPI);
        profile.temporary_dpi[5] = Some(150);
    });
    assert_eq!(reports[3].bytes()[24..27], hex("10 00 03"));
}

#[test]
fn every_key_is_listed() {
    let tables = tables(&section("10.3 Keys"));
    for (table, keys) in tables.iter().zip([SHORTCUT_KEYS, MACRO_EXTRA_KEYS]) {
        let cells = table.iter().flat_map(|row| row.chunks(2));
        let listed: Vec<_> = cells
            .filter(|cells| !cells[0].is_empty())
            .map(|cells| (hex(&cells[0])[0], cells[1].as_str()))
            .collect();
        assert_eq!(listed.len(), keys.len());
        assert_eq!(
            BTreeMap::from_iter(listed),
            keys.iter().copied().collect::<BTreeMap<_, _>>()
        );
    }
}

#[test]
fn reading_uses_the_listed_requests() {
    let requests = tables(&section("6. Reading settings")).remove(0);
    let expected = [4, 5, 6, 8].map(|id| access_request(id).unwrap());
    let expected = expected.into_iter().chain([macro_access_request(8)]);
    let listed: Vec<_> = requests.iter().map(|row| hex(&row[1])).collect();
    assert_eq!(listed, expected.map(Vec::from).collect::<Vec<_>>());

    let example = section("Example: reading");
    let lines: Vec<_> = example.lines().collect();
    let line = |start: &str| lines.iter().rev().find_map(|line| line.strip_prefix(start));
    assert_eq!(hex(line("write").unwrap()), access_request(5).unwrap());
    let read = hex(line("read").unwrap());
    check_explanation("Example: reading", &read);
    let mut reports: Vec<_> = reports(&Profile::main())
        .iter()
        .map(|report| report.bytes().to_vec())
        .collect();
    reports[1] = read;
    let settings = MouseSettings::decode(&reports).unwrap();
    let advanced = &settings.profile().advanced;
    assert_eq!(advanced.hibernation_minutes, Some(60));
    assert_eq!(advanced.sleep_seconds, Some(1800));
    assert_eq!(advanced.debounce_ms, Some(8));
}

#[test]
fn message_examples_have_the_described_meaning() {
    let messages: Vec<_> = tables(&section("Example: messages"))[0]
        .iter()
        .map(|row| hex(&row[0]))
        .collect();
    assert_eq!(decode_wired_dpi_stage(&messages[0]), Some(4));
    let battery = Battery {
        percent: 89,
        charging: true,
    };
    assert_eq!(decode_battery(&messages[1]), Some(battery));
    assert_eq!(decode_write_receipt(&messages[2]), Some((8, 0)));
    assert_eq!(decode_write_receipt(&messages[3]), Some((9, 1)));
    assert_eq!(messages.len(), 4);
}

#[test]
fn windows_profile_has_the_listed_values() {
    let folder = std::env::temp_dir().join(format!("tanto-notes-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Main.pro");
    export_windows_profile(&Profile::main(), &path).unwrap();
    let data = std::fs::read(&path).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(data.len(), 0x80e0);

    let number = |text: &str| match text.trim().strip_prefix("0x") {
        Some(digits) => u32::from_str_radix(digits, 16).unwrap(),
        None => text.trim().parse().unwrap(),
    };
    let word = |offset: usize| u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
    let found = tables(&section("`.pro` file"));
    let [settings, records, _] = found.as_slice() else {
        panic!("expected three tables");
    };
    let mut listed = HashSet::new();
    for row in settings {
        let first = number(row[0].split('–').next().unwrap()) as usize;
        let values: Vec<_> = row[1].split(',').map(number).collect();
        for (index, value) in values.iter().enumerate() {
            assert_eq!(word(first + 4 * index), *value, "{row:?}");
            listed.insert(first + 4 * index);
        }
        if let Some((_, last)) = row[0].split_once('–') {
            assert_eq!(number(last) as usize, first + 4 * (values.len() - 1));
        }
    }
    for offset in (0x40..0x9a0).step_by(4) {
        assert!(
            word(offset) == 0 || listed.contains(&offset),
            "{offset:#x} is missing"
        );
    }

    let mut count = 0;
    for row in records {
        for record in range(&row[0]) {
            let start = 0x9a0 + record * 0x4f8;
            assert_eq!(data[start], record as u8);
            // Main turns the side buttons off. A new profile of the Windows app does not.
            let action = match record {
                6 | 7 => 0,
                _ => hex(&row[1])[0],
            };
            assert_eq!(data[start + 1], action, "record {record}");
            assert_eq!(data[start + 8..start + 10], hex("32 02"));
            count += 1;
        }
    }
    assert_eq!(count, 18);
}

#[test]
fn access_rule_is_the_packaged_one() {
    let rules = RULES.lines().filter(|line| !line.starts_with('#'));
    let rules = rules.collect::<Vec<_>>().join("\n");
    assert!(section("Access").contains(rules.trim()));
}

#[test]
fn links_inside_the_notes_lead_somewhere() {
    let mut anchors = HashSet::new();
    for (_, name, _) in headings() {
        let kept = name.to_lowercase();
        let kept = kept
            .chars()
            .filter(|letter| letter.is_alphanumeric() || " -_".contains(*letter));
        let anchor: String = kept
            .map(|letter| if letter == ' ' { '-' } else { letter })
            .collect();
        let mut unique = anchor.clone();
        let mut number = 1;
        while !anchors.insert(unique.clone()) {
            unique = format!("{anchor}-{number}");
            number += 1;
        }
    }
    let links = NOTES
        .split("](#")
        .skip(1)
        .map(|rest| rest.split(')').next().unwrap());
    for link in links {
        assert!(anchors.contains(link), "no heading for #{link}");
    }
}
