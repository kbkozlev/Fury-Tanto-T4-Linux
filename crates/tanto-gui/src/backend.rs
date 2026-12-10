use serde_json::{Value, json};
use tanto_driver::protocol::PreparedProfile;

#[cfg(all(feature = "hardware", target_os = "linux"))]
use tanto_driver::linux;

#[derive(Clone)]
pub enum Target {
    Demo,
    #[cfg(all(feature = "hardware", target_os = "linux"))]
    Hardware(linux::UsbDevice),
}

impl Target {
    pub fn write(&self, prepared: &PreparedProfile) -> Result<String, String> {
        match self {
            Self::Demo => Ok(format!(
                "Demo: {} reports validated. No hardware was contacted.",
                prepared.reports().len()
            )),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => {
                linux::apply(device, prepared).map_err(|error| error.to_string())?;
                Ok(
                    "Mouse acknowledged all four reports. Stored settings were not read back."
                        .into(),
                )
            }
        }
    }
}

#[derive(Default)]
pub struct Inventory {
    pub entries: Vec<Value>,
    pub targets: Vec<Option<Target>>,
    pub notes: Vec<String>,
}

impl Inventory {
    fn push(&mut self, label: String, target: Option<Target>) {
        self.entries
            .push(json!({"label": label, "writable": target.is_some()}));
        self.targets.push(target);
    }
}

pub fn discover(demo: bool) -> Inventory {
    let mut result = Inventory::default();
    if demo {
        result.push(
            "Demo device · simulated wired USB".into(),
            Some(Target::Demo),
        );
        return result;
    }

    #[cfg(all(feature = "hardware", target_os = "linux"))]
    {
        match linux::discover_usb() {
            Ok(devices) => {
                for device in devices {
                    let writable = device.supports_configuration();
                    let suffix = if writable { "" } else { " · discovery only" };
                    let label = format!("{} · port {}{suffix}", device.mode, device.port);
                    result.push(label, writable.then_some(Target::Hardware(device)));
                }
            }
            Err(error) => result
                .notes
                .push(format!("USB discovery unavailable: {error}")),
        }
        match linux::discover_bluetooth() {
            Ok(devices) => {
                for device in devices {
                    let state = if device.connected {
                        "connected"
                    } else {
                        "paired, disconnected"
                    };
                    let battery = device
                        .battery_percent
                        .map_or_else(String::new, |percent| format!(" · battery {percent}%"));
                    result.push(
                        format!("Bluetooth · {state}{battery} · discovery only"),
                        None,
                    );
                }
            }
            Err(error) => result.notes.push(error),
        }
    }

    #[cfg(not(all(feature = "hardware", target_os = "linux")))]
    result
        .notes
        .push("This build is offline. Use --mock to try the device workflow.".into());

    result
}
