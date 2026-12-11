use serde_json::{Value, json};
use tanto_driver::protocol::{PreparedProfile, Report};

#[cfg(all(feature = "hardware", target_os = "linux"))]
use tanto_driver::linux;
#[cfg(all(feature = "hardware", target_os = "linux"))]
pub use linux::DpiMonitor;

#[cfg(not(all(feature = "hardware", target_os = "linux")))]
pub enum DpiMonitor {}

#[cfg(not(all(feature = "hardware", target_os = "linux")))]
impl DpiMonitor {
    pub fn latest_stage(&mut self) -> std::io::Result<Option<u8>> {
        match *self {}
    }
}

#[derive(Clone)]
pub enum Target {
    Demo,
    #[cfg(all(feature = "hardware", target_os = "linux"))]
    Hardware(linux::UsbDevice),
}

impl Target {
    pub fn monitor_dpi(&self) -> Option<DpiMonitor> {
        match self {
            Self::Demo => None,
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => DpiMonitor::open(device).ok(),
        }
    }

    fn is_receiver(&self) -> bool {
        match self {
            Self::Demo => false,
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => device.mode == linux::UsbMode::Receiver,
        }
    }

    pub fn limited_write(&self) -> bool {
        match self {
            Self::Demo => false,
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => !device.supports_full_profile(),
        }
    }

    pub fn write(&self, prepared: &PreparedProfile) -> Result<String, String> {
        match self {
            Self::Demo => Ok(format!(
                "Demo: {} reports validated. No hardware was contacted.",
                prepared.reports().len()
            )),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => {
                linux::apply(device, prepared).map_err(|error| error.to_string())?;
                let reports = if device.supports_full_profile() {
                    "DPI, Power, Polling, Buttons"
                } else {
                    "DPI, Polling, Buttons"
                };
                Ok(format!("Device acknowledged: {reports}. Stored settings were not read back."))
            }
        }
    }

    pub fn write_report(&self, report: &Report) -> Result<String, String> {
        let name = report.name();
        match self {
            Self::Demo => Ok(format!("Demo: {name} report validated. No hardware was contacted.")),
            #[cfg(all(feature = "hardware", target_os = "linux"))]
            Self::Hardware(device) => {
                linux::apply_report(device, report).map_err(|error| error.to_string())?;
                Ok(format!("Device acknowledged: {name}. Stored settings were not read back."))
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
            "receiver_write": target.as_ref().is_some_and(Target::is_receiver),
            "limited_write": target.as_ref().is_some_and(Target::limited_write),
            "battery_percent": battery_percent,
            "write_hint": write_hint,
        }));
        self.targets.push(target);
    }
}

pub fn discover(demo: bool) -> Inventory {
    let mut result = Inventory::default();
    if demo {
        result.push("Demo · simulated USB".into(), Some(Target::Demo), None, None);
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
                    let write_hint = match device.mode {
                        linux::UsbMode::Receiver if device.supports_full_profile() => None,
                        linux::UsbMode::Receiver if writable => Some(
                            "Receiver writes DPI, polling and buttons. Use Wired USB for power and sensor settings.",
                        ),
                        linux::UsbMode::Receiver => Some(
                            "The 2.4 GHz configuration interface was not found. Reconnect the receiver, then refresh.",
                        ),
                        linux::UsbMode::Wired if !writable => Some(
                            "The wired configuration interface was not found. Reconnect the mouse with a USB data cable, then refresh.",
                        ),
                        linux::UsbMode::Wired => None,
                    };
                    result.push(
                        label,
                        writable.then_some(Target::Hardware(device)),
                        None,
                        write_hint,
                    );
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
                    result.push(
                        format!("Bluetooth · {state} · discovery only"),
                        None,
                        device.battery_percent,
                        Some("This app can’t save over Bluetooth. Connect the mouse with a USB data cable, refresh, then select Wired USB."),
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
