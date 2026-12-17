//! Fury Tanto T4 Wireless profile model, wire encoding and Linux userspace driver.
//! The profile and protocol modules do not access the operating system.
pub mod profile;
pub mod protocol;
pub mod readback;
mod templates;

#[cfg(all(feature = "linux", target_os = "linux"))]
pub mod linux;

pub use templates::{ACTIONS, BUTTON_NAMES, LINUX_KEYS, MACRO_EXTRA_KEYS, SHORTCUT_KEYS};
