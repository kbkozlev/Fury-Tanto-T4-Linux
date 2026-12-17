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
            Self::Demo => Err("The demo has no mouse to read.".into()),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => device.read_settings(),
        }
    }

    /// Write one settings block. Its first report gives it its name.
    pub fn write_block(&self, reports: &[Report]) -> Result<String, WriteError> {
        let name = reports.first().map_or("Nothing", Report::name);
        match self {
            Self::Demo => Ok(format!(
                "Demo: {name} report validated. No hardware was contacted."
            )),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => {
                let confirmation = device.apply_reports(reports).map_err(|error| WriteError {
                    message: if error.silent {
                        format!("{error} The settings are sent when it is back.")
                    } else {
                        error.to_string()
                    },
                    silent: error.silent,
                })?;
                let macros = reports
                    .iter()
                    .any(|report| matches!(report, Report::Macro(_)));
                Ok(match confirmation {
                    linux::Confirmation::ReadBack if macros => {
                        format!("Saved to the mouse: {name}. The steps of macros can’t be checked.")
                    }
                    linux::Confirmation::ReadBack => {
                        format!("Saved to the mouse and checked: {name}.")
                    }
                    linux::Confirmation::Receipt => format!("The mouse confirmed: {name}."),
                })
            }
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
                    let writable = device.supports_configuration();
                    let suffix = if writable { "" } else { " · discovery only" };
                    let label = format!("{} · port {}{suffix}", device.mode, device.port);
                    let write_hint = match device.mode {
                        linux::UsbMode::Receiver if device.supports_full_profile() => None,
                        linux::UsbMode::Receiver if writable => Some(
                            "Receiver writes DPI, polling and buttons. Use Wired USB for power and sensor settings.",
                        ),
                        linux::UsbMode::Receiver => Some(
                            "The 2.4 GHz configuration interface was not found. Reconnect the receiver.",
                        ),
                        linux::UsbMode::Wired if !writable => Some(
                            "The wired configuration interface was not found. Reconnect the mouse with a USB data cable.",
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
                .push(format!("USB discovery unavailable: {error}")),
        }
        push_bluetooth(&mut result, active.take().unwrap_or_default());
        push_bluetooth(&mut result, inactive);
    }

    #[cfg(not(all(feature = "hardware", target_os = "linux")))]
    result
        .notes
        .push("This build is offline. Use --mock to try the device workflow.".into());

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
                Some("The Bluetooth settings service was not found. Reconnect the mouse."),
            )
        } else {
            (
                "Bluetooth · paired, disconnected",
                Some(
                    "The mouse may be asleep. Move it to wake it, or switch it to Bluetooth, and wait until it connects.",
                ),
            )
        };
        let battery = device.battery_percent;
        let target = writable.then_some(Target::Hardware(linux::Device::Bluetooth(device)));
        result.push(label.into(), target, battery, hint);
    }
}
