use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;
use tanto_driver::linux::{
    UsbDevice, UsbMode, apply, discover_bluetooth, discover_usb, set_polling, watch_dpi,
};
use tanto_driver::profile::Profile;
use tanto_driver::protocol::{PreparedProfile, polling_report};

const USAGE: &str = "tantoctl --version
tantoctl info
tantoctl profile main [FILE.json]
tantoctl profile import FILE.pro FILE.json
tantoctl profile preview FILE.json
tantoctl profile apply FILE.json --device /dev/hidrawN --apply
tantoctl polling RATE --dry-run
tantoctl polling RATE --device /dev/hidrawN --apply
tantoctl watch-dpi --device /dev/hidrawN [SECONDS]";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if let Err(error) = run(&args) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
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
        ["profile", "preview", path] => {
            let profile = prepare_file(path)?;
            for report in profile.reports() {
                print_report(report);
            }
        }
        ["profile", "apply", path, "--device", node, "--apply"] => {
            let profile = prepare_file(path)?;
            let device = select(node)?;
            apply(&device, &profile)?;
            match device.mode {
                UsbMode::Wired => {
                    println!("Mouse acknowledged four reports. Stored settings were not read back.");
                }
                UsbMode::Receiver if device.supports_full_profile() => {
                    println!("Receiver acknowledged four reports. Stored settings were not read back.");
                }
                UsbMode::Receiver => {
                    println!("Receiver acknowledged the DPI, polling and button reports. Stored settings were not read back.");
                    println!("Power and debounce were not sent. The DPI report used Main’s sensor settings.");
                }
            }
        }
        ["polling", rate, "--dry-run"] => print_report(&polling_report(rate.parse()?)?),
        ["polling", rate, "--device", node, "--apply"] => {
            set_polling(&select(node)?, rate.parse()?)?;
            println!("Mouse acknowledged the polling report. Stored settings were not read back.");
        }
        ["watch-dpi", "--device", node, tail @ ..] if tail.len() <= 1 => {
            let seconds = tail.first().unwrap_or(&"30").parse::<u64>()?;
            if seconds == 0 {
                return Err("The watch duration must be positive.".into());
            }
            watch_dpi(&select(node)?, Duration::from_secs(seconds), |stage| {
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

fn select(node: &str) -> Result<UsbDevice, Box<dyn std::error::Error>> {
    discover_usb()?
        .into_iter()
        .find(|device| {
            device.supports_configuration() && device.configuration_node() == Some(Path::new(node))
        })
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
                print!("Bluetooth · {state} · discovery only");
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
