use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;
use tanto_driver::linux::{Device, discover_bluetooth, discover_usb};
use tanto_driver::profile::{Profile, export_windows_profile};
use tanto_driver::protocol::{PreparedProfile, dpi_stage_report, polling_report};

const USAGE: &str = "Configure the Fury Tanto T4 Wireless mouse.

Find and watch the mouse:
  tantoctl info
      List the connected mice, with the DEVICE of each.
  tantoctl watch-dpi --device DEVICE [SECONDS]
      Print the DPI stage whenever a button changes it, for 30 seconds unless given.

Work with profile files, without a mouse:
  tantoctl profile main [FILE.json]
      Print the built-in profile Main, or save it.
  tantoctl profile import FILE.pro FILE.json
      Convert a profile of the Windows app.
  tantoctl profile export FILE.json FILE.pro
      Convert a profile for the Windows app.
  tantoctl profile preview FILE.json
      Check a profile and print the bytes that would be sent.

Read the mouse:
  tantoctl profile read FILE.json --device DEVICE
      Save the settings of the mouse as a profile.

Change the mouse. With --dry-run, only print the bytes:
  tantoctl profile apply FILE.json --device DEVICE --apply
      Send all settings of a profile.
  tantoctl polling RATE --device DEVICE --apply
  tantoctl polling RATE --dry-run
      Set the polling rate: 125, 250, 500 or 1000.
  tantoctl dpi-stage STAGE FILE.json --device DEVICE --apply
  tantoctl dpi-stage STAGE FILE.json --dry-run
      Switch to DPI stage 1 to 7. The mouse takes a stage only together with all
      DPI settings, so give the profile that is on the mouse.

Other:
  tantoctl --help
  tantoctl --version

DEVICE is /dev/hidrawN as shown by tantoctl info, or bluetooth. Over the USB cable
and the 2.4 GHz receiver, every command works. Over Bluetooth, the mouse cannot be
read and its polling rate cannot be set.

See man tantoctl for examples.";

/// Print a line. Stop quietly when nobody reads it, as with `tantoctl … | head`.
macro_rules! say {
    ($($part:tt)*) => { print_line(format_args!($($part)*)) };
}

fn print_line(line: std::fmt::Arguments) {
    if let Err(error) = writeln!(std::io::stdout(), "{line}") {
        if error.kind() != std::io::ErrorKind::BrokenPipe {
            eprintln!("{error}");
        }
        std::process::exit(1);
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if let Err(error) = run(&args) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn parse_stage(stage: &str) -> Result<u8, String> {
    let number = stage.parse().ok().filter(|number| (1..=7).contains(number));
    number.ok_or_else(|| format!("The DPI stage must be a number from 1 to 7, not {stage}."))
}

fn parse_rate(rate: &str) -> Result<u16, String> {
    let number = rate.parse().ok();
    number
        .filter(|rate| polling_report(*rate).is_ok())
        .ok_or_else(|| format!("The polling rate must be 125, 250, 500 or 1000, not {rate}."))
}

fn parse_seconds(seconds: &str) -> Result<Duration, String> {
    let number = seconds.parse().ok().filter(|seconds| *seconds > 0);
    number
        .map(Duration::from_secs)
        .ok_or_else(|| format!("The seconds must be a whole number above 0, not {seconds}."))
}

/// Name the file in every message about it.
fn load(path: &str) -> Result<Profile, String> {
    Profile::load(Path::new(path)).map_err(|error| format!("{path}: {error}"))
}

fn save(profile: &Profile, path: &str) -> Result<(), String> {
    let saved = profile.save(Path::new(path));
    saved.map_err(|error| format!("{path}: {error}"))
}

fn run(args: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    match args {
        [] | ["-h" | "--help"] => say!("{USAGE}"),
        ["-V" | "--version"] => say!("tantoctl {}", env!("CARGO_PKG_VERSION")),
        ["info"] => info(),
        ["profile", "main"] => say!("{}", Profile::main().to_json()?.trim_end()),
        ["profile", "main", path] => save(&Profile::main(), path)?,
        ["profile", "import", source, path] => save(&load(source)?, path)?,
        ["profile", "export", source, path] => {
            let profile = load(source)?;
            let lost = export_windows_profile(&profile, Path::new(path));
            for lost in lost.map_err(|error| format!("{path}: {error}"))? {
                say!("{lost}");
            }
        }
        ["profile", "preview", path] => {
            let profile = prepare_file(path)?;
            for report in profile.reports() {
                print_report(report);
            }
        }
        ["profile", "read", path, "--device", node] => {
            let settings = select(node)?.read_settings()?;
            save(settings.profile(), path)?;
            say!("Saved to {path}.");
            if settings.lost_macro() {
                say!("A macro is missing: it could not be read.");
            }
        }
        ["profile", "apply", path, "--device", node, "--apply"] => {
            let profile = prepare_file(path)?;
            let device = select(node)?;
            device.apply(&profile)?;
            match device {
                Device::Bluetooth(_) => {
                    print_saved();
                    say!("Not sent: the polling rate. It cannot be set over Bluetooth.");
                }
                Device::Usb(device) if device.supports_full_profile() => {
                    print_saved();
                }
                Device::Usb(_) => {
                    print_saved();
                    say!(
                        "Not sent: power and debounce. The sensor settings are those of Main. Use the USB cable to change them."
                    );
                }
            }
        }
        ["polling", rate, "--dry-run"] => print_report(&polling_report(parse_rate(rate)?)?),
        ["polling", rate, "--device", node, "--apply"] => {
            select(node)?.set_polling(parse_rate(rate)?)?;
            print_saved();
        }
        ["dpi-stage", stage, path, "--dry-run"] => {
            let profile = load(path)?;
            print_report(&dpi_stage_report(&profile, parse_stage(stage)?)?);
        }
        ["dpi-stage", stage, path, "--device", node, "--apply"] => {
            let profile = load(path)?;
            select(node)?.set_dpi_stage(&profile, parse_stage(stage)?)?;
            print_saved();
        }
        ["watch-dpi", "--device", node, tail @ ..] if tail.len() <= 1 => {
            let time = parse_seconds(tail.first().unwrap_or(&"30"))?;
            select(node)?.watch_dpi(time, |stage| say!("Active DPI stage: {stage}"))?;
        }
        _ => return Err("Invalid arguments. Run tantoctl --help.".into()),
    }
    Ok(())
}

fn prepare_file(path: &str) -> Result<PreparedProfile, String> {
    let profile = load(path)?;
    let prepared = PreparedProfile::new(&profile).map_err(|error| format!("{path}: {error}"))?;
    if let Some(distance) = profile.advanced.lift_off_mm {
        eprintln!("Not sent: lift-off distance {distance} mm. This mouse cannot change it.");
    }
    Ok(prepared)
}

fn print_saved() {
    say!("Saved to the mouse.");
}

fn print_report(report: &tanto_driver::protocol::Report) {
    let hex = report
        .bytes()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ");
    say!("{:<8} {hex}", report.name());
}

fn select(node: &str) -> Result<Device, Box<dyn std::error::Error>> {
    if node == "bluetooth" {
        let mut devices: Vec<_> = discover_bluetooth()?
            .into_iter()
            .filter(|device| device.supports_configuration())
            .collect();
        return match devices.len() {
            0 => Err("No mouse is connected over Bluetooth.".into()),
            1 => Ok(Device::Bluetooth(devices.remove(0))),
            _ => Err(
                "Several mice are connected over Bluetooth. Disconnect the others first.".into(),
            ),
        };
    }
    discover_usb()?
        .into_iter()
        .find(|device| {
            device.supports_configuration() && device.configuration_node() == Some(Path::new(node))
        })
        .map(Device::Usb)
        .ok_or_else(|| "This mouse was not found. Run tantoctl info to list them.".into())
}

fn info() {
    let mut found = false;
    match discover_usb() {
        Ok(devices) => {
            found = !devices.is_empty();
            for device in devices {
                let mut line = format!("{} · USB port {}", device.mode, device.port);
                if let Some(node) = device.configuration_node() {
                    line.push_str(&format!(" · {}", node.display()));
                }
                if !device.supports_configuration() {
                    line.push_str(" · discovery only");
                } else if !device.has_access() {
                    line.push_str(" · no access, reconnect it");
                } else if !device.supports_full_profile() {
                    line.push_str(" · DPI, polling and buttons only");
                }
                say!("{line}");
            }
        }
        Err(error) => eprintln!("Could not look for USB mice: {error}"),
    }
    match discover_bluetooth() {
        Ok(devices) => {
            found |= !devices.is_empty();
            for device in devices {
                let state = if device.connected {
                    "connected"
                } else {
                    "paired, disconnected"
                };
                let mut line = format!("Bluetooth · {state}");
                if device.supports_configuration() {
                    line.push_str(" · --device bluetooth · DPI, power and buttons only");
                } else if device.connected {
                    line.push_str(" · discovery only");
                }
                if let Some(percent) = device.battery_percent {
                    line.push_str(&format!(" · battery {percent}%"));
                }
                say!("{line}");
            }
        }
        Err(error) => eprintln!("{error}"),
    }
    if !found {
        say!("No mouse found.");
    }
}
