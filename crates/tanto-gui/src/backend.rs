use serde_json::{Value, json};
use tanto_driver::protocol::Report;
#[cfg(not(all(feature = "hardware", target_os = "linux")))]
use tanto_driver::protocol::Updates;
use tanto_driver::readback::MouseSettings;

#[cfg(all(feature = "hardware", target_os = "linux"))]
pub use linux::MouseMonitor;
#[cfg(all(feature = "hardware", target_os = "linux"))]
use tanto_driver::linux;

#[cfg(not(all(feature = "hardware", target_os = "linux")))]
pub enum MouseMonitor {}

#[cfg(not(all(feature = "hardware", target_os = "linux")))]
impl MouseMonitor {
    pub fn latest(&mut self) -> std::io::Result<Updates> {
        match *self {}
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    Demo,
    #[cfg(all(feature = "hardware", target_os = "linux"))]
    Hardware(linux::Device),
}

impl Target {
    pub fn monitor(&self) -> Option<MouseMonitor> {
        match self {
            Self::Demo => None,
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => MouseMonitor::open(device).ok(),
        }
    }

    fn connection(&self) -> String {
        match self {
            Self::Demo => "Demo USB".into(),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(linux::Device::Usb(device)) => device.mode.to_string(),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(linux::Device::Bluetooth(_)) => "Bluetooth".into(),
        }
    }

    /// The same for a mouse that comes back on the same connection.
    fn id(&self) -> String {
        match self {
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(linux::Device::Usb(device)) => {
                format!("{} {}", device.mode, device.port)
            }
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(linux::Device::Bluetooth(device)) => {
                device.id().unwrap_or_default().to_owned()
            }
            Self::Demo => self.connection(),
        }
    }

    fn supports_report(&self, _report_id: u8) -> bool {
        match self {
            Self::Demo => true,
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => device.supports_report(_report_id),
        }
    }

    /// A receiver that takes neither the power block nor the sensor settings.
    pub fn limited_write(&self) -> bool {
        !self.supports_report(0x05)
    }

    pub fn can_set_polling(&self) -> bool {
        self.supports_report(0x06)
    }

    pub fn can_read(&self) -> bool {
        match self {
            Self::Demo => false,
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => device.supports_reading(),
        }
    }

    /// Read the settings stored in the mouse.
    pub fn read_settings(&self) -> Result<MouseSettings, String> {
        match self {
            Self::Demo => Err("The demo has no mouse.".into()),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => device.read_settings().map_err(|error| {
                let reason = if error == linux::NOT_ANSWERING {
                    "Move it and refresh."
                } else {
                    &error
                };
                format!("Could not read the mouse. {reason}")
            }),
        }
    }

    /// Write one settings block.
    #[cfg_attr(
        not(all(feature = "hardware", target_os = "linux")),
        allow(unused_variables)
    )]
    pub fn write_block(&self, reports: &[Report]) -> Result<String, WriteError> {
        match self {
            Self::Demo => Ok("Demo: nothing was sent.".into()),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => match device.apply_reports(reports) {
                Ok(()) => Ok("Saved to the mouse.".into()),
                Err(error) => Err(WriteError {
                    message: error.to_string(),
                    silent: error.silent,
                }),
            },
        }
    }
}

pub struct WriteError {
    pub message: String,
    /// The mouse sent nothing at all, so it may only be asleep.
    pub silent: bool,
}

#[derive(Default)]
pub struct Inventory {
    pub entries: Vec<Value>,
    pub targets: Vec<Option<Target>>,
    pub notes: Vec<String>,
}

impl Inventory {
    fn push(
        &mut self,
        label: String,
        target: Option<Target>,
        battery_percent: Option<u8>,
        write_hint: Option<&str>,
    ) {
        self.entries.push(json!({
            "label": label,
            "writable": target.is_some(),
            "connection": target.as_ref().map(Target::connection),
            "id": target.as_ref().map(Target::id),
            // Without a writable device, the rate can still be edited in the profile.
            "polling_write": target.as_ref().is_none_or(Target::can_set_polling),
            "limited_write": target.as_ref().is_some_and(Target::limited_write),
            "readable": target.as_ref().is_some_and(Target::can_read),
            "battery_percent": battery_percent,
            "write_hint": write_hint,
        }));
        self.targets.push(target);
    }
}

/// Look for mice again after each connection change, until `found` returns false.
pub fn watch(_found: impl FnMut(Inventory) -> bool) {
    #[cfg(all(feature = "hardware", target_os = "linux"))]
    {
        let mut found = _found;
        linux::watch_devices(|| found(discover(false)));
    }
}

pub fn discover(demo: bool) -> Inventory {
    let mut result = Inventory::default();
    if demo {
        result.push(
            "Demo · simulated USB".into(),
            Some(Target::Demo),
            None,
            None,
        );
        return result;
    }

    #[cfg(all(feature = "hardware", target_os = "linux"))]
    {
        let bluetooth = linux::discover_bluetooth().unwrap_or_else(|error| {
            result.notes.push(error);
            Vec::new()
        });
        // The receiver cannot reach a mouse that is connected over Bluetooth, so list
        // that mouse first. A cable still comes before both.
        let (active, inactive): (Vec<_>, Vec<_>) = bluetooth
            .into_iter()
            .partition(linux::BluetoothDevice::supports_configuration);
        let mut active = Some(active);
        match linux::discover_usb() {
            Ok(mut devices) => {
                devices.sort_by_key(|device| device.mode != linux::UsbMode::Wired);
                for device in devices {
                    if device.mode == linux::UsbMode::Receiver {
                        push_bluetooth(&mut result, active.take().unwrap_or_default());
                    }
                    let no_access = device.supports_configuration() && !device.has_access();
                    let writable = device.supports_configuration() && !no_access;
                    let suffix = match (writable, no_access) {
                        (true, _) => "",
                        (_, true) => " · no access",
                        _ => " · discovery only",
                    };
                    let label = format!("{} · port {}{suffix}", device.mode, device.port);
                    let write_hint = match device.mode {
                        _ if no_access => Some(linux::NO_ACCESS),
                        linux::UsbMode::Receiver if device.supports_full_profile() => None,
                        linux::UsbMode::Receiver if writable => {
                            Some("Use the USB cable for power and sensor settings.")
                        }
                        linux::UsbMode::Receiver => {
                            Some("The receiver cannot be configured. Reconnect it.")
                        }
                        linux::UsbMode::Wired if !writable => Some(
                            "The mouse cannot be configured. Reconnect it with a USB data cable.",
                        ),
                        linux::UsbMode::Wired => None,
                    };
                    result.push(
                        label,
                        writable.then_some(Target::Hardware(linux::Device::Usb(device))),
                        None,
                        write_hint,
                    );
                }
            }
            Err(error) => result
                .notes
                .push(format!("Could not look for USB mice: {error}")),
        }
        push_bluetooth(&mut result, active.take().unwrap_or_default());
        push_bluetooth(&mut result, inactive);
    }

    #[cfg(not(all(feature = "hardware", target_os = "linux")))]
    result
        .notes
        .push("This build cannot reach a mouse. Use --mock to try it.".into());

    result
}

#[cfg(all(feature = "hardware", target_os = "linux"))]
fn push_bluetooth(result: &mut Inventory, devices: Vec<linux::BluetoothDevice>) {
    for device in devices {
        let writable = device.supports_configuration();
        let (label, hint) = if writable {
            ("Bluetooth · connected", None)
        } else if device.connected {
            (
                "Bluetooth · connected · discovery only",
                Some("The mouse cannot be configured. Reconnect it."),
            )
        } else {
            (
                "Bluetooth · paired, disconnected",
                Some("Move the mouse to wake it, or switch it to Bluetooth."),
            )
        };
        let battery = device.battery_percent;
        let target = writable.then_some(Target::Hardware(linux::Device::Bluetooth(device)));
        result.push(label.into(), target, battery, hint);
    }
}
