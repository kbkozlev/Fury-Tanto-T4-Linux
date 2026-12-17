//! Linux discovery and writes. The normal kernel HID driver still handles pointer input.
mod bluez;
mod hid;
mod watch;

use crate::profile::Profile;
use crate::protocol::{PreparedProfile, Report, Updates, dpi_stage_report, polling_report};
use crate::readback::MouseSettings;
use std::io;
use std::time::Duration;

pub use bluez::{BluetoothDevice, discover_bluetooth};
pub use hid::{ApplyError, Confirmation, UsbDevice, UsbMode, discover_usb};
use hid::{RECEIPT_TIMEOUT, REPORT_INTERVAL, ReportFailure, UsbMonitor, no_receipt, send_reports};
pub use watch::watch_devices;

const POWER_REPORT: u8 = 0x05;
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

    /// Over Bluetooth, the mouse does not answer any known request for its settings.
    pub fn supports_reading(&self) -> bool {
        match self {
            Self::Usb(device) => device.supports_reading(),
            Self::Bluetooth(_) => false,
        }
    }

    /// Read the settings stored in the mouse.
    pub fn read_settings(&self) -> Result<MouseSettings, String> {
        match self {
            Self::Usb(device) => hid::read_settings(device),
            Self::Bluetooth(_) => {
                Err("The settings of the mouse can’t be read over Bluetooth.".into())
            }
        }
    }

    /// Apply the blocks this connection supports.
    pub fn apply(&self, prepared: &PreparedProfile) -> Result<Confirmation, ApplyError> {
        match self {
            Self::Usb(device) => hid::apply(device, prepared),
            Self::Bluetooth(device) => {
                let reports = bluetooth_reports(prepared);
                bluez::apply_reports(device, &reports).map(|()| Confirmation::Receipt)
            }
        }
    }

    /// Send reports in order, waiting for the device receipt of each.
    pub fn apply_reports(&self, reports: &[Report]) -> Result<Confirmation, ApplyError> {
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
            Self::Bluetooth(device) => {
                bluez::apply_reports(device, reports).map(|()| Confirmation::Receipt)
            }
        }
    }

    /// Update only the polling rate without replacing the other settings blocks.
    pub fn set_polling(&self, rate: u16) -> Result<Confirmation, String> {
        let report = polling_report(rate)?;
        self.apply_reports(&[report])
            .map_err(|error| error.to_string())
    }

    /// Switch to a DPI stage of the profile. This sends its DPI settings again.
    pub fn set_dpi_stage(&self, profile: &Profile, stage: u8) -> Result<Confirmation, String> {
        let mut profile = profile.clone();
        if !self.supports_report(POWER_REPORT) {
            // These receivers do not take the sensor settings.
            profile.advanced.angle_snapping = None;
            profile.advanced.ripple_control = None;
        }
        let report = dpi_stage_report(&profile, stage)?;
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
