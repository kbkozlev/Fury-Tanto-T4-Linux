//! Runs `tantoctl` without a mouse, and compares its help with the documents about it.
#![cfg(all(feature = "linux", target_os = "linux"))]
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tanto_driver::ACTIONS;
use tanto_driver::profile::Profile;
use tanto_driver::protocol::PreparedProfile;

const TANTOCTL: &str = env!("CARGO_BIN_EXE_tantoctl");
const GUIDE: &str = include_str!("../../../docs/tantoctl.md");
const MANUAL: &str = include_str!("../../../docs/tantoctl.1");

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tantoctl-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(folder: &Folder, args: &[&str]) -> Output {
    Command::new(TANTOCTL)
        .args(args)
        .current_dir(&folder.0)
        .output()
        .unwrap()
}

fn error(folder: &Folder, args: &[&str]) -> String {
    let output = run(folder, args);
    assert_eq!(output.status.code(), Some(1), "{args:?}");
    assert!(output.stdout.is_empty(), "{args:?}");
    String::from_utf8(output.stderr).unwrap().trim_end().into()
}

/// The calls that `--help` lists.
fn calls() -> Vec<String> {
    let help = run(&Folder::new("help"), &["--help"]);
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    let calls = help
        .lines()
        .filter_map(|line| line.strip_prefix("  tantoctl "));
    calls.map(|call| format!("tantoctl {call}")).collect()
}

/// The blocks of this kind in the guide.
fn blocks(kind: &str) -> Vec<&'static str> {
    GUIDE
        .split("\n```")
        .skip(1)
        .step_by(2)
        .filter_map(|block| block.split_once('\n'))
        .filter(|(name, _)| *name == kind)
        .map(|(_, text)| text)
        .collect()
}

#[test]
fn every_call_is_documented() {
    let calls = calls();
    assert_eq!(calls.len(), 14);
    let synopsis = MANUAL.split(".SH DESCRIPTION").next().unwrap();
    let synopsis = synopsis.split(".SH SYNOPSIS").nth(1).unwrap();
    // Leave out the requests of the format, such as `.B`.
    let words = synopsis
        .split_whitespace()
        .filter(|word| !word.starts_with('.'));
    let synopsis = words.collect::<String>().replace("\\-", "-");
    for call in &calls {
        let compact: String = call.split_whitespace().collect();
        assert!(synopsis.contains(&compact), "{call} is not in the manual");
        if call.contains(" --help") || call.contains(" --version") {
            assert!(GUIDE.contains(&format!("`{call}`")), "{call}");
        } else {
            let listed = blocks("text")
                .iter()
                .any(|block| block.lines().any(|line| line == call));
            assert!(listed, "{call} is not in the guide");
        }
    }
}

/// Runs the examples that need no mouse, in order and in one folder.
#[test]
fn examples_in_the_guide_work() {
    let folder = Folder::new("guide");
    let binaries = Path::new(TANTOCTL).parent().unwrap().to_str().unwrap();
    let path = format!("{binaries}:{}", std::env::var("PATH").unwrap());
    let mut count = 0;
    for block in blocks("console") {
        let mut lines = block.lines().peekable();
        while let Some(line) = lines.next() {
            let command = line.strip_prefix("$ ").unwrap();
            let output = Command::new("sh")
                .args(["-c", &format!("{command} 2>&1")])
                .env("PATH", &path)
                .current_dir(&folder.0)
                .output()
                .unwrap();
            let output = String::from_utf8(output.stdout).unwrap();
            let mut printed = output.lines();
            while let Some(expected) = lines.next_if(|line| !line.starts_with("$ ")) {
                let printed = printed.next().unwrap_or_default();
                match expected.strip_suffix('…') {
                    Some(start) => assert!(printed.starts_with(start), "{command}: {printed}"),
                    None => assert_eq!(printed, expected, "{command}"),
                }
            }
            assert_eq!(printed.next(), None, "{command}");
            count += 1;
        }
    }
    assert_eq!(count, 9);
}

#[test]
fn guide_describes_every_field_of_a_profile() {
    let example = blocks("json").remove(0);
    let profile = Profile::from_json(example.as_bytes()).unwrap();
    assert_eq!(PreparedProfile::new(&profile).unwrap().reports().len(), 5);

    fn check(value: &serde_json::Value, path: &str) {
        if !path.is_empty() && !path.ends_with("[]") {
            assert!(GUIDE.contains(&format!("| `{path}` |")), "{path}");
        }
        match value {
            // This one is explained together with its list.
            _ if path == "macro_repeats" => {}
            serde_json::Value::Object(fields) => {
                for (name, value) in fields {
                    let separator = if path.is_empty() { "" } else { "." };
                    // The table lists the settings inside this one only.
                    if name == "advanced" {
                        for (name, value) in value.as_object().unwrap() {
                            check(value, &format!("advanced.{name}"));
                        }
                    } else {
                        check(value, &format!("{path}{separator}{name}"));
                    }
                }
            }
            serde_json::Value::Array(entries) => {
                for entry in entries.iter().filter(|entry| entry.is_object()) {
                    check(entry, &format!("{path}[]"));
                }
            }
            _ => {}
        }
    }
    let saved = profile.to_json().unwrap();
    let value: serde_json::Value = serde_json::from_str(&saved).unwrap();
    check(&value, "");
}

#[test]
fn guide_lists_every_action() {
    let section = GUIDE.split("\n### Actions\n").nth(1).unwrap();
    let section = section.split("\n### ").next().unwrap();
    let mut listed = Vec::new();
    for row in section.lines().filter(|line| line.starts_with("| ")) {
        let cells: Vec<_> = row.trim_matches('|').split('|').map(str::trim).collect();
        for pair in cells.chunks(2) {
            if let Ok(number) = pair[0].parse::<u8>() {
                listed.push((number, pair[1]));
            }
        }
    }
    listed.sort_unstable();
    assert_eq!(listed.len(), ACTIONS.len());
    for ((number, text), (action, name, _)) in listed.iter().zip(ACTIONS) {
        assert_eq!(number, action);
        assert!(text.starts_with(name.trim_end_matches('…')), "{text}");
    }
}

#[test]
fn errors_name_what_is_wrong() {
    let folder = Folder::new("errors");
    for (args, expected) in [
        (
            vec!["polling", "abc", "--dry-run"],
            "The polling rate must be 125, 250, 500 or 1000, not abc.",
        ),
        (
            vec!["profile", "main", "main.txt"],
            "main.txt: Save the profile as .json.",
        ),
        (
            vec!["polling", "500"],
            "Invalid arguments. Run tantoctl --help.",
        ),
    ] {
        assert_eq!(error(&folder, &args), expected);
    }
    assert!(
        run(&folder, &["profile", "main", "main.json"])
            .status
            .success()
    );
    for stage in ["0", "8", "x"] {
        assert_eq!(
            error(&folder, &["dpi-stage", stage, "main.json", "--dry-run"]),
            format!("The DPI stage must be a number from 1 to 7, not {stage}.")
        );
    }
    for seconds in ["0", "x"] {
        let args = ["watch-dpi", "--device", "/dev/null", seconds];
        assert_eq!(
            error(&folder, &args),
            format!("The seconds must be a whole number above 0, not {seconds}.")
        );
    }
    let missing = error(&folder, &["profile", "preview", "missing.json"]);
    assert!(missing.starts_with("missing.json: "));
}

/// `tantoctl … | head` closes the output before everything is written.
#[test]
fn stops_quietly_when_the_output_is_closed() {
    let (reader, writer) = UnixStream::pair().unwrap();
    drop(reader);
    let output = Command::new(TANTOCTL)
        .arg("--help")
        .stdout(OwnedFd::from(writer))
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");

    // A full disk is worth a message.
    let full = std::fs::OpenOptions::new().write(true).open("/dev/full");
    let output = Command::new(TANTOCTL)
        .arg("--help")
        .stdout(full.unwrap())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(!output.stderr.is_empty());
}
