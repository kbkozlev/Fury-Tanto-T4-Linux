use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;
use tanto_driver::linux::{Device, UsbMode, discover_bluetooth, discover_usb};
use tanto_driver::profile::{Profile, export_windows_profile};
use tanto_driver::protocol::{PreparedProfile, dpi_stage_report, polling_report};

const USAGE: &str = "tantoctl --version
tantoctl info
tantoctl profile main [FILE.json]
tantoctl profile import FILE.pro FILE.json
tantoctl profile export FILE.json FILE.pro
tantoctl profile preview FILE.json
tantoctl profile read FILE.json --device DEVICE
tantoctl profile apply FILE.json --device DEVICE --apply
tantoctl polling RATE --dry-run
tantoctl polling RATE --device DEVICE --apply
tantoctl dpi-stage STAGE FILE.json --dry-run
tantoctl dpi-stage STAGE FILE.json --device DEVICE --apply
tantoctl watch-dpi --device DEVICE [SECONDS]

DEVICE is the /dev/hidrawN node shown by tantoctl info, or bluetooth.
The polling rate cannot be set over Bluetooth, and settings cannot be read.
Changing the DPI stage sends all DPI settings of FILE.json, because the mouse
takes them only together. Use the profile that is on the mouse.";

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
    stage
        .parse()
        .map_err(|_| format!("The DPI stage must be a number from 1 to 7, not {stage}."))
}

fn run(args: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    match args {
        [] | ["-h" | "--help"] => println!("{USAGE}"),
        ["-V" | "--version"] => println!("tantoctl {}", env!("CARGO_PKG_VERSION")),
        ["info"] => info(),
        ["profile", "main"] => print!("{}", Profile::main().to_json()?),
        ["profile", "main", path] => Profile::main().save(Path::new(path))?,
        ["profile", "import", source, path] => {
            Profile::load(Path::new(source))?.save(Path::new(path))?
        }
        ["profile", "export", source, path] => {
            let profile = Profile::load(Path::new(source))?;
            for lost in export_windows_profile(&profile, Path::new(path))? {
                println!("{lost}");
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
            settings.profile().save(Path::new(path))?;
            println!("Saved the settings of the mouse to {path}.");
            if settings.plays_macro() {
                println!("A button plays a macro. The steps of macros are not read.");
            }
        }
        ["profile", "apply", path, "--device", node, "--apply"] => {
            let profile = prepare_file(path)?;
            let device = select(node)?;
            device.apply(&profile)?;
            match device {
                Device::Bluetooth(_) => {
                    println!(
                        "Mouse acknowledged the DPI, power and button reports. Stored settings were not read back."
                    );
                    println!("The polling rate was not sent. It cannot be set over Bluetooth.");
                }
                Device::Usb(device) if device.mode == UsbMode::Wired => {
                    println!("Mouse acknowledged all reports. Stored settings were not read back.");
                }
                Device::Usb(device) if device.supports_full_profile() => {
                    println!(
                        "Receiver acknowledged all reports. Stored settings were not read back."
                    );
                }
                Device::Usb(_) => {
                    println!(
                        "Receiver acknowledged the DPI, polling and button reports. Stored settings were not read back."
                    );
                    println!(
                        "Power and debounce were not sent. The DPI report used Main’s sensor settings."
                    );
                }
            }
        }
        ["polling", rate, "--dry-run"] => print_report(&polling_report(rate.parse()?)?),
        ["polling", rate, "--device", node, "--apply"] => {
            select(node)?.set_polling(rate.parse()?)?;
            println!("Mouse acknowledged the polling report. Stored settings were not read back.");
        }
        ["dpi-stage", stage, path, "--dry-run"] => {
            let profile = Profile::load(Path::new(path))?;
            print_report(&dpi_stage_report(&profile, parse_stage(stage)?)?);
        }
        ["dpi-stage", stage, path, "--device", node, "--apply"] => {
            let profile = Profile::load(Path::new(path))?;
            select(node)?.set_dpi_stage(&profile, parse_stage(stage)?)?;
            println!("Mouse acknowledged DPI stage {stage} and the DPI settings of the profile.");
        }
        ["watch-dpi", "--device", node, tail @ ..] if tail.len() <= 1 => {
            let seconds = tail.first().unwrap_or(&"30").parse::<u64>()?;
            if seconds == 0 {
                return Err("The watch duration must be positive.".into());
            }
            select(node)?.watch_dpi(Duration::from_secs(seconds), |stage| {
                println!("Active DPI stage: {stage}")
            })?;
        }
        _ => return Err(format!("Invalid arguments.\n\n{USAGE}").into()),
    }
    Ok(())
}

fn prepare_file(path: &str) -> Result<PreparedProfile, String> {
    let profile = Profile::load(Path::new(path))?;
    let prepared = PreparedProfile::new(&profile)?;
    if let Some(distance) = profile.advanced.lift_off_mm {
        eprintln!(
            "Warning: this mouse has no adjustable lift-off distance. The {distance} mm setting is left out."
        );
    }
    Ok(prepared)
}

fn print_report(report: &tanto_driver::protocol::Report) {
    let hex = report
        .bytes()
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ");
    println!("{:<8} {hex}", report.name());
}

fn select(node: &str) -> Result<Device, Box<dyn std::error::Error>> {
    if node == "bluetooth" {
        let mut devices: Vec<_> = discover_bluetooth()?
            .into_iter()
            .filter(|device| device.supports_configuration())
            .collect();
        return match devices.len() {
            0 => Err("No Tanto T4 that can be configured is connected over Bluetooth.".into()),
            1 => Ok(Device::Bluetooth(devices.remove(0))),
            _ => Err(
                "Several Tanto T4 mice are connected over Bluetooth. Disconnect the others first."
                    .into(),
            ),
        };
    }
    discover_usb()?
        .into_iter()
        .find(|device| {
            device.supports_configuration() && device.configuration_node() == Some(Path::new(node))
        })
        .map(Device::Usb)
        .ok_or_else(|| {
            "No matching USB configuration interface. Run tantoctl info to find it.".into()
        })
}

fn info() {
    let mut found = false;
    match discover_usb() {
        Ok(devices) => {
            found = !devices.is_empty();
            for device in devices {
                print!("{} · USB port {}", device.mode, device.port);
                if let Some(node) = device.configuration_node() {
                    print!(" · {}", node.display());
                }
                if !device.supports_configuration() {
                    print!(" · discovery only");
                } else if !device.supports_full_profile() {
                    print!(" · DPI, polling and buttons only");
                }
                println!();
            }
        }
        Err(error) => eprintln!("USB discovery unavailable: {error}"),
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
                print!("Bluetooth · {state}");
                if device.supports_configuration() {
                    print!(" · --device bluetooth · DPI, power and buttons only");
                } else if device.connected {
                    print!(" · discovery only");
                }
                if let Some(percent) = device.battery_percent {
                    print!(" · battery {percent}%");
                }
                println!();
            }
        }
        Err(error) => eprintln!("{error}"),
    }
    if !found {
        println!("No Fury Tanto T4 detected.");
    }
}
