//! Linux discovery and writes. The normal kernel HID driver still handles pointer input.
mod bluez;
mod hid;

pub use bluez::{BluetoothDevice, discover_bluetooth};
pub use hid::{
    ApplyError, DpiMonitor, UsbDevice, UsbMode, apply, apply_report, discover_usb, set_polling,
    watch_dpi,
};
