//! Linux discovery and writes. The normal kernel HID driver still handles pointer input.
mod bluez;
mod hid;
mod watch;

use crate::protocol::{PreparedProfile, Report, Updates, polling_report};
use std::io;
use std::time::Duration;

pub use bluez::{BluetoothDevice, discover_bluetooth};
pub use hid::{ApplyError, UsbDevice, UsbMode, discover_usb};
use hid::{RECEIPT_TIMEOUT, REPORT_INTERVAL, ReportFailure, UsbMonitor, send_reports};
pub use watch::watch_devices;

const POLLING_REPORT: u8 = 0x06;

/// A mouse on any connection that can take settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Device {
    Usb(UsbDevice),
    Bluetooth(BluetoothDevice),
}

impl Device {
    pub fn supports_configuration(&self) -> bool {
        match self {
            Self::Usb(device) => device.supports_configuration(),
            Self::Bluetooth(device) => device.supports_configuration(),
        }
    }

    /// Whether this connection takes the settings block with this report ID.
    pub fn supports_report(&self, report_id: u8) -> bool {
        match self {
            Self::Usb(device) => device.supports_report(report_id),
            // The mouse confirms it over Bluetooth, but its rate stays at about 133 Hz.
            Self::Bluetooth(device) => {
                device.supports_configuration() && report_id != POLLING_REPORT
            }
        }
    }

    /// Apply the blocks this connection supports. Only macros are sent again after an
    /// error.
    pub fn apply(&self, prepared: &PreparedProfile) -> Result<(), ApplyError> {
        match self {
            Self::Usb(device) => hid::apply(device, prepared),
            Self::Bluetooth(device) => {
                let reports = bluetooth_reports(prepared);
                bluez::apply_reports(device, &reports)
            }
        }
    }

    /// Send reports in order, waiting for the device receipt of each.
    pub fn apply_reports(&self, reports: &[Report]) -> Result<(), ApplyError> {
        for report in reports {
            if !self.supports_report(report.bytes()[0]) {
                return Err(ApplyError::before_write(io::Error::other(format!(
                    "The {} report is not supported on this connection.",
                    report.name()
                ))));
            }
        }
        match self {
            Self::Usb(device) => hid::apply_reports(device, reports),
            Self::Bluetooth(device) => bluez::apply_reports(device, reports),
        }
    }

    /// Update only the polling rate without replacing the other settings blocks.
    pub fn set_polling(&self, rate: u16) -> Result<(), String> {
        let report = polling_report(rate)?;
        self.apply_reports(&[report])
            .map_err(|error| error.to_string())
    }

    /// Listen for stage notifications without writing settings.
    pub fn watch_dpi(&self, duration: Duration, stage_changed: impl FnMut(u8)) -> io::Result<()> {
        match self {
            Self::Usb(device) => hid::watch_dpi(device, duration, stage_changed),
            Self::Bluetooth(device) => {
                bluez::Session::open(device)?.watch_dpi(duration, stage_changed)
            }
        }
    }
}

fn bluetooth_reports(prepared: &PreparedProfile) -> Vec<Report> {
    let reports = prepared.reports().iter().copied();
    reports
        .filter(|report| report.bytes()[0] != POLLING_REPORT)
        .collect()
}

/// Nonblocking listener for the DPI stage and the battery level.
pub struct MouseMonitor(Monitor);

enum Monitor {
    Usb(UsbMonitor),
    Bluetooth(bluez::Session),
}

impl MouseMonitor {
    pub fn open(device: &Device) -> io::Result<Self> {
        Ok(Self(match device {
            Device::Usb(device) => Monitor::Usb(UsbMonitor::open(device)?),
            Device::Bluetooth(device) => Monitor::Bluetooth(bluez::Session::open(device)?),
        }))
    }

    /// Drain queued notifications without blocking. Unrelated input is ignored.
    pub fn latest(&mut self) -> io::Result<Updates> {
        match &mut self.0 {
            Monitor::Usb(monitor) => monitor.latest(),
            Monitor::Bluetooth(session) => session.latest(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Profile;

    #[test]
    fn bluetooth_leaves_out_only_the_polling_report() {
        let prepared = PreparedProfile::new(&Profile::main()).unwrap();
        let ids: Vec<_> = bluetooth_reports(&prepared)
            .iter()
            .map(|report| report.bytes()[0])
            .collect();
        assert_eq!(ids, [0x04, 0x05, 0x08]);
    }
}
