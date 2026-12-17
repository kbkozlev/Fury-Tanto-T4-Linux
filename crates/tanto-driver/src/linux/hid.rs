use crate::protocol::{
    LIMITED_RECEIVER_FEATURE_LENGTHS, MACRO_PART_LENGTH, MACRO_REPORT, PreparedProfile, Report,
    Updates, WIRED_FEATURE_LENGTHS, decode_wired_dpi_stage, decode_write_receipt,
};
use crate::readback::{
    ACCESS_LENGTH, ACCESS_REPORT, MACRO_LENGTH, MouseSettings, access_granted, access_request,
    is_reply, is_stored, macro_access_request, macro_numbers,
};
use nix::fcntl::{Flock, FlockArg};
use nix::libc;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::unistd::{AccessFlags, access};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{File, OpenOptions, read_dir, read_to_string};
use std::io::{self, Read};
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const VENDOR_ID: u16 = 0x1d57;
const WIRED_ID: u16 = 0x3005;
const RECEIVER_ID: u16 = 0x3006;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbMode {
    Wired,
    Receiver,
}

impl UsbMode {
    fn product_id(self) -> u16 {
        match self {
            Self::Wired => WIRED_ID,
            Self::Receiver => RECEIVER_ID,
        }
    }
}

impl fmt::Display for UsbMode {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Wired => "Wired USB",
            Self::Receiver => "2.4 GHz receiver",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDevice {
    pub mode: UsbMode,
    pub port: String,
    target: Option<Target>,
    has_access: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    node: PathBuf,
    hid: PathBuf,
    usb: PathBuf,
    device_number: String,
    major_minor: String,
    full_profile: bool,
    macros: bool,
    readable: bool,
}

impl UsbDevice {
    pub fn configuration_node(&self) -> Option<&Path> {
        self.target.as_ref().map(|target| target.node.as_path())
    }

    /// The matching USB configuration interface and report layout are present.
    /// Permissions and device identity are checked again on the opened file.
    pub fn supports_configuration(&self) -> bool {
        self.target.is_some()
    }

    /// The interface advertises all four configuration reports at their expected lengths.
    pub fn supports_full_profile(&self) -> bool {
        self.target
            .as_ref()
            .is_some_and(|target| target.full_profile)
    }

    pub(super) fn supports_report(&self, report_id: u8) -> bool {
        self.target.as_ref().is_some_and(|target| {
            let mut layout = target.feature_layout().iter();
            layout.any(|(id, _)| *id == report_id) || report_id == MACRO_REPORT && target.macros
        })
    }

    pub(super) fn supports_reading(&self) -> bool {
        self.target.as_ref().is_some_and(|target| target.readable)
    }

    /// The system lets this user open the configuration interface. It does not until the
    /// mouse is reconnected after the access rule was installed.
    pub fn has_access(&self) -> bool {
        self.has_access
    }

    fn configuration_target(&self) -> io::Result<&Target> {
        self.target
            .as_ref()
            .ok_or_else(|| io::Error::other("The mouse cannot be configured. Reconnect it."))
    }
}

pub fn discover_usb() -> io::Result<Vec<UsbDevice>> {
    discover_at(Path::new("/sys"), Path::new("/dev"), may_open)
}

/// Only a refused access counts. Other errors show up when the mouse is used.
fn may_open(node: &Path) -> bool {
    access(node, AccessFlags::R_OK | AccessFlags::W_OK) != Err(nix::errno::Errno::EACCES)
}

fn discover_at(
    sys: &Path,
    dev: &Path,
    may_open: impl Fn(&Path) -> bool,
) -> io::Result<Vec<UsbDevice>> {
    let mut devices = BTreeMap::new();
    for entry in read_dir(sys.join("bus/usb/devices"))?.flatten() {
        let path = entry.path();
        let Some(mode) = usb_mode(&path) else {
            continue;
        };
        if let Ok(usb) = path.canonicalize() {
            devices.insert(
                usb,
                UsbDevice {
                    mode,
                    port: entry.file_name().to_string_lossy().into_owned(),
                    target: None,
                    has_access: false,
                },
            );
        }
    }

    let hidraw = sys.join("class/hidraw");
    let entries = match read_dir(&hidraw) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(devices.into_values().collect());
        }
        Err(error) => return Err(error),
    };
    let mut ambiguous = std::collections::BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(hid) = path.join("device").canonicalize() else {
            continue;
        };
        let Some(interface) = hid
            .ancestors()
            .skip(1)
            .find(|parent| parent.join("bInterfaceNumber").is_file())
        else {
            continue;
        };
        if attr(interface, "bInterfaceNumber").as_deref() != Some("02") {
            continue;
        }
        let Some(usb) = interface.parent() else {
            continue;
        };
        let Some(device) = devices.get_mut(usb) else {
            continue;
        };
        let Ok(descriptor) = std::fs::read(hid.join("report_descriptor")) else {
            continue;
        };
        let Ok(lengths) = feature_lengths(&descriptor) else {
            continue;
        };
        let full_profile = matches_lengths(&lengths, &WIRED_FEATURE_LENGTHS);
        if !(full_profile
            || device.mode == UsbMode::Receiver
                && matches_lengths(&lengths, &LIMITED_RECEIVER_FEATURE_LENGTHS))
        {
            continue;
        }
        let (Some(device_number), Some(major_minor)) = (attr(usb, "devnum"), attr(&path, "dev"))
        else {
            continue;
        };
        if device.target.is_some() {
            ambiguous.insert(usb.to_path_buf());
        }
        let node = dev.join(entry.file_name());
        device.has_access = may_open(&node);
        device.target = Some(Target {
            node,
            usb: usb.into(),
            hid,
            device_number,
            major_minor,
            full_profile,
            macros: lengths.get(&MACRO_REPORT) == Some(&MACRO_PART_LENGTH),
            readable: full_profile && lengths.get(&ACCESS_REPORT) == Some(&ACCESS_LENGTH),
        });
    }
    for usb in ambiguous {
        devices.get_mut(&usb).expect("matched USB device").target = None;
    }
    Ok(devices.into_values().collect())
}

fn attr(path: &Path, key: &str) -> Option<String> {
    read_to_string(path.join(key))
        .ok()
        .map(|value| value.trim().to_ascii_lowercase())
}

fn usb_mode(path: &Path) -> Option<UsbMode> {
    if attr(path, "idVendor").as_deref() != Some("1d57") {
        return None;
    }
    match attr(path, "idProduct").as_deref()? {
        "3005" => Some(UsbMode::Wired),
        "3006" => Some(UsbMode::Receiver),
        _ => None,
    }
}

fn matches_lengths(lengths: &BTreeMap<u8, usize>, expected: &[(u8, usize)]) -> bool {
    expected
        .iter()
        .all(|(id, len)| lengths.get(id) == Some(len))
}

/// Parse HID global items and accumulate the full Feature bit width for each ID.
fn feature_lengths(mut descriptor: &[u8]) -> io::Result<BTreeMap<u8, usize>> {
    #[derive(Clone, Copy, Default)]
    struct Global {
        size: u32,
        count: u32,
        id: u8,
    }
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid HID report descriptor");
    let mut state = Global::default();
    let mut stack = Vec::new();
    let mut lengths = BTreeMap::<u8, usize>::new();
    while let Some((&prefix, items)) = descriptor.split_first() {
        if prefix == 0xfe {
            let size = usize::from(*items.first().ok_or_else(invalid)?);
            descriptor = items.get(2 + size..).ok_or_else(invalid)?;
            continue;
        }
        let width = [0, 1, 2, 4][usize::from(prefix & 3)];
        let value_bytes = items.get(..width).ok_or_else(invalid)?;
        descriptor = &items[width..];
        let mut bytes = [0; 4];
        bytes[..width].copy_from_slice(value_bytes);
        let value = u32::from_le_bytes(bytes);
        match prefix & 0xfc {
            0x74 => state.size = value,
            0x94 => state.count = value,
            0x84 => {
                state.id = u8::try_from(value)
                    .ok()
                    .filter(|&id| id != 0)
                    .ok_or_else(invalid)?
            }
            0xa4 => stack.push(state),
            0xb4 => state = stack.pop().ok_or_else(invalid)?,
            0xb0 => {
                let width = (state.size as usize)
                    .checked_mul(state.count as usize)
                    .ok_or_else(invalid)?;
                let sum = lengths.entry(state.id).or_default();
                *sum = sum.checked_add(width).ok_or_else(invalid)?;
            }
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(invalid());
    }
    for width in lengths.values_mut() {
        *width = width.div_ceil(8) + 1; // hidraw includes the report ID prefix.
    }
    Ok(lengths)
}

#[repr(C)]
#[derive(Default)]
struct RawInfo {
    bus: u32,
    vendor: u16,
    product: u16,
}

#[repr(C)]
struct RawDescriptor {
    size: u32,
    bytes: [u8; 4096],
}

nix::ioctl_read!(raw_info, b'H', 0x03, RawInfo);
nix::ioctl_read!(descriptor_size, b'H', 0x01, libc::c_int);
nix::ioctl_read!(raw_descriptor, b'H', 0x02, RawDescriptor);

fn open_error(error: io::Error) -> io::Error {
    match error.kind() {
        io::ErrorKind::PermissionDenied => io::Error::new(error.kind(), NO_ACCESS),
        _ => error,
    }
}

impl Target {
    fn feature_layout(&self) -> &'static [(u8, usize)] {
        if self.full_profile {
            &WIRED_FEATURE_LENGTHS
        } else {
            &LIMITED_RECEIVER_FEATURE_LENGTHS
        }
    }

    fn open(&self, mode: UsbMode, write: bool) -> io::Result<File> {
        let stale = || io::Error::other("The mouse was disconnected. Refresh and select it again.");
        let file = OpenOptions::new()
            .read(true)
            .write(write)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(&self.node)
            .map_err(open_error)?;
        let metadata = file.metadata()?;
        if !metadata.file_type().is_char_device() {
            return Err(stale());
        }
        let (major, minor) = (libc::major(metadata.rdev()), libc::minor(metadata.rdev()));
        let class = Path::new("/sys/class/hidraw").join(self.node.file_name().ok_or_else(stale)?);
        if self.major_minor != format!("{major}:{minor}")
            || attr(&class, "dev").as_ref() != Some(&self.major_minor)
            || class.join("device").canonicalize().ok().as_ref() != Some(&self.hid)
            || attr(&self.usb, "devnum").as_ref() != Some(&self.device_number)
        {
            return Err(stale());
        }
        let mut identity = RawInfo::default();
        let mut size = 0;
        // The ioctl structs are repr(C) and the fd and pointers are valid for these calls.
        unsafe {
            raw_info(file.as_raw_fd(), &mut identity)?;
            descriptor_size(file.as_raw_fd(), &mut size)?;
        }
        if (identity.bus, identity.vendor, identity.product) != (3, VENDOR_ID, mode.product_id()) {
            return Err(stale());
        }
        if !(1..=4096).contains(&size) {
            return Err(io::Error::other("Invalid hidraw descriptor size."));
        }
        let mut descriptor = RawDescriptor {
            size: size as u32,
            bytes: [0; 4096],
        };
        // Same contract as descriptor_size; the array is the full kernel ABI size.
        unsafe { raw_descriptor(file.as_raw_fd(), &mut descriptor)? };
        if descriptor.size != size as u32
            || !matches_lengths(
                &feature_lengths(&descriptor.bytes[..size as usize])?,
                self.feature_layout(),
            )
        {
            return Err(io::Error::other("The mouse has an unknown report layout."));
        }
        Ok(file)
    }
}

#[derive(Debug)]
pub struct ApplyError {
    pub accepted: usize,
    pub failed_report: Option<&'static str>,
    pub sent_without_confirmation: bool,
    /// The mouse sent nothing at all: it hibernates, or is switched off or out of range.
    pub silent: bool,
    pub source: io::Error,
}

pub const NOT_ANSWERING: &str = "The mouse is not answering. Move it to wake it.";

pub const NO_ACCESS: &str = "No access to the mouse. Reconnect it.";

/// Errors of the system have no full stop.
fn sentence(error: &io::Error) -> String {
    format!("{}.", error.to_string().trim_end_matches('.'))
}

impl fmt::Display for ApplyError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(report) = self.failed_report {
            if self.silent {
                return write!(out, "{NOT_ANSWERING}");
            }
            write!(out, "Could not save {report}. {}", sentence(&self.source))?;
            if self.accepted > 0 {
                write!(out, " The settings before it were saved.")?;
            }
            Ok(())
        } else {
            write!(out, "Could not save. {}", sentence(&self.source))
        }
    }
}

impl std::error::Error for ApplyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

impl ApplyError {
    pub(super) fn before_write(source: io::Error) -> Self {
        Self {
            accepted: 0,
            failed_report: None,
            sent_without_confirmation: false,
            silent: false,
            source,
        }
    }
}

/// Apply a validated profile in order.
pub(super) fn apply(device: &UsbDevice, prepared: &PreparedProfile) -> Result<(), ApplyError> {
    with_profile_reports(device, prepared, |reports| apply_reports(device, reports))
}

fn with_profile_reports<T>(
    device: &UsbDevice,
    prepared: &PreparedProfile,
    write: impl FnOnce(&[Report]) -> T,
) -> T {
    if device.supports_full_profile() {
        write(prepared.reports())
    } else {
        write(&prepared.limited_receiver_reports())
    }
}

pub(super) const REPORT_INTERVAL: Duration = Duration::from_millis(500);
pub(super) const RECEIPT_TIMEOUT: Duration = Duration::from_secs(1);

/// Send settings blocks in order. Each one must be confirmed by the mouse and, where
/// that is possible, be the same when it is read back.
pub(super) fn apply_reports(device: &UsbDevice, reports: &[Report]) -> Result<(), ApplyError> {
    let before_write = ApplyError::before_write;
    let target = device.configuration_target().map_err(before_write)?;
    if reports.iter().any(|report| {
        let bytes = report.bytes();
        match report {
            Report::Macro(_) => !target.macros,
            _ => !target.feature_layout().contains(&(bytes[0], bytes.len())),
        }
    }) {
        return Err(before_write(io::Error::other(
            "This connection does not support all of these settings.",
        )));
    }
    let file = target.open(device.mode, true).map_err(before_write)?;
    let mut file = Flock::lock(file, FlockArg::LockExclusiveNonblock)
        .map_err(|_| before_write(io::Error::other("Another program is using the mouse.")))?;
    send_reports(reports, |report| {
        let id = report.bytes()[0];
        if let Some(parts) = report.macro_parts(device.mode == UsbMode::Receiver) {
            send_macro(&mut file, &parts)?;
        } else {
            discard_queued_input(&mut file).map_err(ReportFailure::Transfer)?;
            set_feature(&file, report.bytes()).map_err(ReportFailure::Transfer)?;
        }
        let confirmed = match wait_for_receipt(&mut file, id, RECEIPT_TIMEOUT) {
            Ok(()) => true,
            Err(error) if target.readable && error.kind() == io::ErrorKind::TimedOut => false,
            Err(error) => return Err(ReportFailure::Receipt(error)),
        };
        // Keep the lock through the pause, including for a one-block live write.
        std::thread::sleep(REPORT_INTERVAL);
        if target.readable {
            let request = match report {
                Report::Macro(bytes) => Some(macro_access_request(bytes[2])),
                _ => access_request(id),
            };
            let read = read_report(request, report.bytes().len(), &mut |transfer| {
                make_transfer(&file, transfer)
            });
            check_stored(report, confirmed, read)?;
        }
        Ok(())
    })
}

/// A mouse that stores other settings is sent the report again. One that confirmed
/// the report but cannot be read has most likely taken it. A mouse that is moving
/// often overwrites its receipt with movement data, so a missing one proves nothing.
fn check_stored(
    report: &Report,
    confirmed: bool,
    read: io::Result<Vec<u8>>,
) -> Result<(), ReportFailure> {
    match read {
        Ok(read) if is_stored(report, &read) => Ok(()),
        Ok(_) => Err(ReportFailure::Receipt(io::Error::other(
            "The mouse still has other settings.",
        ))),
        Err(_) if confirmed => Ok(()),
        Err(_) => Err(ReportFailure::Receipt(no_receipt(true))),
    }
}

const MACRO_PART_INTERVAL: Duration = Duration::from_millis(200);
fn send_macro(file: &mut File, parts: &[[u8; MACRO_PART_LENGTH]]) -> Result<(), ReportFailure> {
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            std::thread::sleep(MACRO_PART_INTERVAL);
        }
        discard_queued_input(file).map_err(ReportFailure::Transfer)?;
        set_feature(file, part).map_err(ReportFailure::Transfer)?;
    }
    Ok(())
}

fn set_feature(file: &File, report: &[u8]) -> io::Result<()> {
    let mut buffer = [0; MACRO_PART_LENGTH];
    let len = report.len();
    buffer[..len].copy_from_slice(report);
    let request = nix::request_code_readwrite!(b'H', 0x06, len);
    // HIDIOCSFEATURE takes a writable buffer of exactly the encoded length.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), request as _, buffer.as_mut_ptr()) };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    if result as usize != len {
        return Err(io::Error::new(
            io::ErrorKind::WriteZero,
            "Short HID Feature transfer",
        ));
    }
    Ok(())
}

const READ_ATTEMPTS: usize = 3;
/// Requests that come too fast confuse the receiver. It then returns wrong reports for
/// as long as it is asked, and recovers when it is left alone for three seconds.
const RECOVERY_WAITS: usize = 60;
const OLD_REPLIES: usize = 5;
/// The receiver needs about 0.2 seconds to get a report from the mouse.
const ACCESS_INTERVAL: Duration = Duration::from_millis(50);
const ACCESS_CHECKS: usize = 20;

/// Read the settings stored in the mouse. It answers only after a request for access,
/// and only once for each request. Nothing is changed in the mouse.
pub(super) fn read_settings(device: &UsbDevice) -> Result<MouseSettings, String> {
    if !device.supports_reading() {
        return Err("The mouse cannot be read on this connection.".into());
    }
    let reports = read_reports(device).map_err(|error| match error.raw_os_error() {
        Some(libc::ETIMEDOUT) => NOT_ANSWERING.to_owned(),
        Some(libc::EWOULDBLOCK) => "Another program is using the mouse.".to_owned(),
        _ => error.to_string(),
    })?;
    MouseSettings::decode(&reports)
}

fn read_reports(device: &UsbDevice) -> io::Result<Vec<Vec<u8>>> {
    let file = device.configuration_target()?.open(device.mode, true)?;
    let file = Flock::lock(file, FlockArg::LockExclusiveNonblock).map_err(|(_, error)| error)?;
    read_each(&WIRED_FEATURE_LENGTHS, |transfer| {
        make_transfer(&file, transfer)
    })
}

fn make_transfer(file: &File, transfer: Transfer) -> io::Result<Vec<u8>> {
    match transfer {
        Transfer::Send(bytes) => set_feature(file, bytes).map(|()| Vec::new()),
        Transfer::Get(id, length) => get_feature(file, id, length),
        Transfer::Wait => {
            std::thread::sleep(ACCESS_INTERVAL);
            Ok(Vec::new())
        }
    }
}

enum Transfer<'a> {
    Send(&'a [u8]),
    Get(u8, usize),
    Wait,
}

fn read_each(
    reports: &[(u8, usize)],
    mut transfer: impl FnMut(Transfer) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<Vec<u8>>> {
    let mut read = Vec::new();
    for &(id, length) in reports {
        read.push(read_report(access_request(id), length, &mut transfer)?);
    }
    for number in read
        .last()
        .map(|buttons| macro_numbers(buttons))
        .unwrap_or_default()
    {
        let request = Some(macro_access_request(number));
        read.push(read_report(request, MACRO_LENGTH, &mut transfer)?);
    }
    Ok(read)
}

fn read_report(
    request: Option<[u8; ACCESS_LENGTH]>,
    length: usize,
    transfer: &mut impl FnMut(Transfer) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<u8>> {
    let request = request.ok_or(io::ErrorKind::Unsupported)?;
    let id = request[1];
    let mut answered = false;
    for _ in 0..READ_ATTEMPTS {
        // The receiver keeps replies that nobody read. They can be of another report,
        // or from before the settings changed, so throw them away. Access without a
        // request means that there is one.
        for _ in 0..OLD_REPLIES {
            if !access_granted(&transfer(Transfer::Get(ACCESS_REPORT, ACCESS_LENGTH))?) {
                break;
            }
            transfer(Transfer::Get(id, length))?;
        }
        // Ask only once: every request leads to another reply.
        transfer(Transfer::Send(&request))?;
        let mut granted = false;
        for _ in 0..ACCESS_CHECKS {
            transfer(Transfer::Wait)?;
            granted = access_granted(&transfer(Transfer::Get(ACCESS_REPORT, ACCESS_LENGTH))?);
            if granted {
                break;
            }
        }
        // Without access, reading the report would only time out.
        if granted {
            answered = true;
            let report = transfer(Transfer::Get(id, length))?;
            if is_reply(&request, &report) {
                return Ok(report);
            }
            for _ in 0..RECOVERY_WAITS {
                transfer(Transfer::Wait)?;
            }
        }
    }
    Err(if answered {
        io::Error::other(format!("The mouse returned an invalid report {id:#04x}."))
    } else {
        io::Error::from_raw_os_error(libc::ETIMEDOUT)
    })
}

fn get_feature(file: &File, report_id: u8, length: usize) -> io::Result<Vec<u8>> {
    let mut buffer = vec![0; length];
    buffer[0] = report_id;
    let request = nix::request_code_readwrite!(b'H', 0x07, length);
    // HIDIOCGFEATURE fills a buffer of exactly the encoded length.
    let result = unsafe { libc::ioctl(file.as_raw_fd(), request as _, buffer.as_mut_ptr()) };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    buffer.truncate(result as usize);
    Ok(buffer)
}

fn discard_queued_input(file: &mut File) -> io::Result<()> {
    let mut buffer = [0; 64];
    // A hidraw fd gets its own copy of input; this cannot consume GUI DPI events.
    for _ in 0..64 {
        match file.read(&mut buffer) {
            Ok(0) => return Err(io::Error::other("The mouse was disconnected.")),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(
        "Could not clear previous Tanto input reports.",
    ))
}

fn wait_for_receipt(file: &mut File, report_id: u8, timeout: Duration) -> io::Result<()> {
    let start = Instant::now();
    let mut buffer = [0; 64];
    let mut heard = false;
    loop {
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(no_receipt(heard));
        }
        let mut fds = [PollFd::new(file.as_fd(), PollFlags::POLLIN)];
        let milliseconds = remaining.as_millis().clamp(1, i32::MAX as u128) as u32;
        let timeout = PollTimeout::try_from(milliseconds).expect("bounded poll timeout");
        match poll(&mut fds, timeout) {
            Err(nix::errno::Errno::EINTR) | Ok(0) => continue,
            Err(error) => return Err(error.into()),
            Ok(_) => {}
        }
        let events = fds[0].revents().unwrap_or_else(PollFlags::empty);
        if events.intersects(PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL) {
            return Err(io::Error::other("The mouse was disconnected."));
        }
        match file.read(&mut buffer) {
            Ok(0) => return Err(io::Error::other("The mouse was disconnected.")),
            Ok(len) => {
                heard = true;
                if let Some((_, status)) =
                    decode_write_receipt(&buffer[..len]).filter(|(id, _)| *id == report_id)
                {
                    if status == 0 {
                        return Ok(());
                    }
                    return Err(io::Error::other(format!(
                        "The mouse rejected it (status {status:#04x})."
                    )));
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => return Err(error),
        }
    }
}

/// A mouse that is awake or asleep sends its battery level every two to five
/// seconds. One that hibernates sends nothing.
const SILENT: io::ErrorKind = io::ErrorKind::HostUnreachable;

pub(super) fn no_receipt(heard: bool) -> io::Error {
    if heard {
        io::Error::new(io::ErrorKind::TimedOut, "The mouse did not confirm it.")
    } else {
        io::Error::new(SILENT, NOT_ANSWERING)
    }
}

#[derive(Debug)]
pub(super) enum ReportFailure {
    Transfer(io::Error),
    Receipt(io::Error),
}

const WRITE_ATTEMPTS: usize = 5;

/// The receiver sometimes loses a report, part of a macro or the receipt. Every
/// report sets fixed values, so it is safe to send it again. A transfer that the
/// system could not make is not repeated: the mouse is gone.
fn repeat_unconfirmed(
    mut send: impl FnMut() -> Result<(), ReportFailure>,
) -> Result<(), ReportFailure> {
    let mut heard = None;
    for _ in 0..WRITE_ATTEMPTS {
        match send() {
            Err(ReportFailure::Receipt(error)) if error.kind() != SILENT => heard = Some(error),
            Err(ReportFailure::Receipt(_)) => {}
            result => return result,
        }
    }
    // Silence counts only if it lasted for every attempt.
    Err(ReportFailure::Receipt(
        heard.unwrap_or_else(|| no_receipt(false)),
    ))
}

/// Send each report until the mouse confirms it, and stop at the first failure.
pub(super) fn send_reports(
    reports: &[Report],
    mut send: impl FnMut(&Report) -> Result<(), ReportFailure>,
) -> Result<(), ApplyError> {
    for (accepted, report) in reports.iter().enumerate() {
        repeat_unconfirmed(|| send(report)).map_err(|failure| ApplyError {
            accepted,
            failed_report: Some(report.name()),
            sent_without_confirmation: matches!(failure, ReportFailure::Receipt(_)),
            silent: matches!(&failure, ReportFailure::Receipt(error) if error.kind() == SILENT),
            source: match failure {
                ReportFailure::Transfer(error) | ReportFailure::Receipt(error) => error,
            },
        })?;
    }
    Ok(())
}

/// A separate nonblocking, read-only handle for messages from the mouse.
pub(super) struct UsbMonitor(File);

impl UsbMonitor {
    pub(super) fn open(device: &UsbDevice) -> io::Result<Self> {
        let file = device.configuration_target()?.open(device.mode, false)?;
        Ok(Self(file))
    }

    fn read_message<'a>(&mut self, buffer: &'a mut [u8; 64]) -> io::Result<&'a [u8]> {
        let len = self.0.read(buffer)?;
        if len == 0 {
            return Err(io::Error::other("The mouse was disconnected."));
        }
        Ok(&buffer[..len])
    }

    /// Drain queued notifications without blocking. Unrelated input is ignored.
    pub(super) fn latest(&mut self) -> io::Result<Updates> {
        let mut latest = Updates::default();
        let mut buffer = [0; 64];
        // Bound each pass so an active input stream cannot starve the GUI.
        for _ in 0..64 {
            match self.read_message(&mut buffer) {
                Ok(message) => latest.read(message),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(latest)
    }
}

/// Listen for existing stage notifications without sending GET/SET_REPORT.
pub(super) fn watch_dpi(
    device: &UsbDevice,
    duration: Duration,
    mut stage_changed: impl FnMut(u8),
) -> io::Result<()> {
    let mut monitor = UsbMonitor::open(device)?;
    let mut buffer = [0; 64];
    let start = Instant::now();
    loop {
        let remaining = duration.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Ok(());
        }
        let mut fds = [PollFd::new(monitor.0.as_fd(), PollFlags::POLLIN)];
        let milliseconds = remaining.as_millis().clamp(1, i32::MAX as u128) as u32;
        let timeout = PollTimeout::try_from(milliseconds).expect("bounded poll timeout");
        match poll(&mut fds, timeout) {
            Err(nix::errno::Errno::EINTR) | Ok(0) => continue,
            Err(error) => return Err(error.into()),
            Ok(_) => {}
        }
        let events = fds[0].revents().unwrap_or_else(PollFlags::empty);
        if events.intersects(PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL) {
            return Err(io::Error::other("The mouse was disconnected."));
        }
        match monitor.read_message(&mut buffer) {
            Ok(message) => {
                if let Some(stage) = decode_wired_dpi_stage(message) {
                    stage_changed(stage);
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Profile;
    use crate::protocol::Battery;

    #[test]
    fn selects_only_the_matching_configuration_interface() {
        use std::fs::{create_dir_all, write};
        use std::os::unix::fs::symlink;

        struct TestTree(PathBuf);
        impl Drop for TestTree {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let tree =
            TestTree(std::env::temp_dir().join(format!("tanto-sysfs-test-{}", std::process::id())));
        let inventory = tree.0.join("bus/usb/devices");
        let class = tree.0.join("class/hidraw");
        let dev = tree.0.join("dev");
        create_dir_all(&inventory).unwrap();
        create_dir_all(&class).unwrap();
        let limited_descriptor = [
            0x75, 8, 0x85, 4, 0x95, 51, 0xb1, 0, 0x85, 6, 0x95, 8, 0xb1, 0, 0x85, 8, 0x95, 58,
            0xb1, 0,
        ];
        let mut full_descriptor = limited_descriptor.to_vec();
        full_descriptor.extend([0x85, 5, 0x95, 12, 0xb1, 0]);
        full_descriptor.extend([0x85, 9, 0x95, 63, 0xb1, 0]);
        full_descriptor.extend([0x85, 0xa0, 0x95, 7, 0xb1, 0]);
        let rate_only = [0x75, 8, 0x85, 6, 0x95, 8, 0xb1, 0];

        for (port, product, descriptor) in [
            ("1-5", "3005", full_descriptor.as_slice()),
            ("1-6", "3006", full_descriptor.as_slice()),
            ("1-7", "3006", limited_descriptor.as_slice()),
            ("1-8", "3006", rate_only.as_slice()),
        ] {
            let usb = inventory.join(port);
            create_dir_all(&usb).unwrap();
            write(usb.join("idVendor"), "1d57").unwrap();
            write(usb.join("idProduct"), product).unwrap();
            write(usb.join("devnum"), "3").unwrap();

            for interface in ["01", "02"] {
                let interface_path = usb.join(interface);
                let hid = interface_path.join("hid-device");
                create_dir_all(&hid).unwrap();
                write(interface_path.join("bInterfaceNumber"), interface).unwrap();
                write(hid.join("report_descriptor"), descriptor).unwrap();
                let node = class.join(format!("hidraw{port}-{interface}"));
                create_dir_all(&node).unwrap();
                write(node.join("dev"), "240:0").unwrap();
                symlink(&hid, node.join("device")).unwrap();
            }
        }

        let refused = dev.join("hidraw1-6-02");
        let devices = discover_at(&tree.0, &dev, |node| node != refused).unwrap();
        // Without access the mouse is still listed, with its node.
        let access: Vec<_> = devices.iter().map(UsbDevice::has_access).collect();
        assert_eq!(access, [true, false, true, false]);
        assert_eq!(devices.len(), 4);
        assert!(devices[0].supports_full_profile());
        assert_eq!(
            devices[0].configuration_node(),
            Some(dev.join("hidraw1-5-02").as_path())
        );
        assert_eq!(devices[1].mode, UsbMode::Receiver);
        assert!(devices[1].supports_full_profile());
        assert_eq!(
            devices[1].configuration_node(),
            Some(dev.join("hidraw1-6-02").as_path())
        );
        assert!(devices[2].supports_configuration());
        assert!(!devices[2].supports_full_profile());
        assert!(devices[1].supports_report(MACRO_REPORT));
        assert!(!devices[2].supports_report(MACRO_REPORT));
        assert!(devices[0].supports_reading() && devices[1].supports_reading());
        assert!(!devices[2].supports_reading());
        assert!(!devices[3].supports_configuration());
        assert!(devices[3].configuration_target().is_err());

        let mut profile = Profile::main();
        profile.advanced.angle_snapping = Some(true);
        profile.advanced.ripple_control = Some(false);
        profile.advanced.sleep_seconds = Some(60);
        profile.advanced.hibernation_minutes = Some(11);
        profile.advanced.debounce_ms = Some(10);
        let prepared = PreparedProfile::new(&profile).unwrap();
        with_profile_reports(&devices[1], &prepared, |reports| {
            assert_eq!(reports, prepared.reports());
            assert_eq!(&reports[0].bytes()[3..5], &[1, 0]);
            assert_eq!(
                reports[1].bytes(),
                &[5, 15, 1, 0, 3, 0xb8, 0, 0, 0xff, 2, 5, 0x01, 0xc1]
            );
        });
        with_profile_reports(&devices[2], &prepared, |reports| {
            assert_eq!(reports, &prepared.limited_receiver_reports());
        });
    }

    #[test]
    fn says_how_to_get_access() {
        let denied = open_error(io::Error::from_raw_os_error(libc::EACCES));
        assert_eq!(
            ApplyError::before_write(denied).to_string(),
            "Could not save. No access to the mouse. Reconnect it."
        );
        let gone = open_error(io::Error::from_raw_os_error(libc::ENODEV));
        assert_eq!(gone.raw_os_error(), Some(libc::ENODEV));
        assert!(may_open(Path::new("/dev/null")));
        assert!(may_open(Path::new("/dev/no-such-node")));
    }

    /// A receiver that keeps the replies nobody read, like the real one.
    #[derive(Default)]
    struct FakeReceiver {
        replies: std::collections::VecDeque<Vec<u8>>,
        /// Comes from the mouse after some checks for access.
        coming: Option<(usize, Vec<u8>)>,
        asleep: bool,
        /// What the mouse stores, or Main.
        profile: Option<Profile>,
        /// Returns the second set of settings until it is left alone for this long.
        confused: usize,
        requests: Vec<u8>,
    }

    impl FakeReceiver {
        fn transfer(&mut self, transfer: Transfer) -> io::Result<Vec<u8>> {
            match transfer {
                Transfer::Wait => {
                    self.confused = self.confused.saturating_sub(1);
                    if let Some((checks, reply)) = self.coming.take() {
                        if checks == 0 {
                            self.replies.push_back(reply);
                        } else {
                            self.coming = Some((checks - 1, reply));
                        }
                    }
                }
                Transfer::Send(request) => {
                    self.requests.push(request[1]);
                    let profile = self.profile.clone().unwrap_or_else(Profile::main);
                    let prepared = PreparedProfile::new(&profile).unwrap();
                    let mut reports = prepared.reports().iter().map(|report| report.bytes());
                    let is_macro = request[1] == MACRO_REPORT;
                    let reply = reports
                        .find(|report| {
                            report[0] == request[1] && (!is_macro || report[2] == request[4])
                        })
                        .unwrap();
                    let mut reply = reply.to_vec();
                    if self.confused > 0 {
                        self.confused = 60;
                        reply[2] = 2;
                    }
                    if !self.asleep {
                        self.coming = Some((3, reply));
                    }
                }
                Transfer::Get(ACCESS_REPORT, _) => {
                    return Ok(vec![ACCESS_REPORT, u8::from(!self.replies.is_empty())]);
                }
                Transfer::Get(..) => {
                    let reply = self.replies.pop_front();
                    return reply.ok_or(io::Error::from_raw_os_error(libc::ETIMEDOUT));
                }
            }
            Ok(Vec::new())
        }

        fn read(&mut self) -> io::Result<Vec<Vec<u8>>> {
            read_each(&WIRED_FEATURE_LENGTHS, |transfer| self.transfer(transfer))
        }
    }

    #[test]
    fn reads_each_report_once_and_ignores_old_replies() {
        let prepared = PreparedProfile::new(&Profile::main()).unwrap();
        let expected: Vec<_> = prepared
            .reports()
            .iter()
            .map(|report| report.bytes().to_vec())
            .collect();
        let mut receiver = FakeReceiver::default();
        assert_eq!(receiver.read().unwrap(), expected);
        assert_eq!(receiver.requests, [4, 5, 6, 8]);
        assert!(receiver.replies.is_empty() && receiver.coming.is_none());

        // Asking a confused receiver again at once never gives the right settings.
        receiver.confused = 60;
        assert_eq!(receiver.read().unwrap(), expected);

        // One of another report, and one of this report with older settings.
        let mut old = Profile::main();
        old.stages[0].dpi = Some(400);
        let old = PreparedProfile::new(&old).unwrap().reports()[0];
        receiver.replies = [expected[3].clone(), old.bytes().to_vec()].into();
        assert_eq!(receiver.read().unwrap(), expected);

        // An old reply that arrives only after the request is recognised by its ID.
        let mut first = true;
        let late = read_each(&WIRED_FEATURE_LENGTHS, |transfer| {
            if first && matches!(transfer, Transfer::Wait) {
                first = false;
                receiver.replies.push_back(expected[3].clone());
            }
            receiver.transfer(transfer)
        });
        assert_eq!(late.unwrap(), expected);
    }

    #[test]
    fn reads_the_macros_that_buttons_play() {
        use crate::profile::{MACRO, Macro, MacroEvent};
        let mut profile = Profile::main();
        for (index, name) in ["One", "Two"].into_iter().enumerate() {
            profile.macros.push(Macro {
                name: name.into(),
                events: [true, false]
                    .map(|pressed| MacroEvent {
                        code: 4 + index as u8,
                        pressed,
                        delay_ms: 10,
                    })
                    .to_vec(),
            });
            profile.macro_bindings[4 + index] = Some(name.into());
        }
        profile.forward_action = Some(MACRO);
        profile.back_action = Some(MACRO);
        let mut receiver = FakeReceiver {
            profile: Some(profile.clone()),
            ..FakeReceiver::default()
        };
        let reports = receiver.read().unwrap();
        assert_eq!(receiver.requests, [4, 5, 6, 8, 9, 9]);
        let settings = MouseSettings::decode(&reports).unwrap();
        assert_eq!(settings.profile(), &profile);
    }

    #[test]
    fn sends_settings_again_that_were_not_stored() {
        let prepared = PreparedProfile::new(&Profile::main()).unwrap();
        let polling = prepared.reports()[2];
        let mut other = polling.bytes().to_vec();
        (other[3], other[4]) = (2, !2);
        let mut replies = vec![other.clone(), other.clone(), polling.bytes().to_vec()];
        replies.reverse();
        let mut sent = 0;
        send_reports(&[polling], |report| {
            sent += 1;
            check_stored(report, true, Ok(replies.pop().unwrap()))
        })
        .unwrap();
        assert_eq!(sent, 3);

        let error = send_reports(&[polling], |report| {
            check_stored(report, true, Ok(other.clone()))
        })
        .unwrap_err();
        assert!(error.to_string().contains("other settings"), "{error}");
        assert!(!error.silent);

        let unreadable =
            |confirmed| check_stored(&polling, confirmed, Err(io::ErrorKind::TimedOut.into()));
        assert!(unreadable(true).is_ok());
        assert!(unreadable(false).is_err());
    }

    #[test]
    fn settings_that_are_stored_need_no_receipt() {
        let prepared = PreparedProfile::new(&Profile::main()).unwrap();
        for report in prepared.reports() {
            let stored = report.bytes().to_vec();
            assert!(check_stored(report, false, Ok(stored)).is_ok());
            let mut other = report.bytes().to_vec();
            other[3] ^= 1;
            assert!(check_stored(report, false, Ok(other)).is_err());
        }
    }

    #[test]
    fn does_not_read_a_mouse_that_gives_no_access() {
        let mut receiver = FakeReceiver {
            asleep: true,
            ..FakeReceiver::default()
        };
        let error = receiver.read().unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::ETIMEDOUT));
        assert_eq!(receiver.requests, [4; READ_ATTEMPTS]);
    }

    #[test]
    fn monitor_drains_messages_without_blocking_or_guessing() {
        use std::os::fd::OwnedFd;
        use std::os::unix::net::UnixDatagram;

        let (reader, writer) = UnixDatagram::pair().unwrap();
        reader.set_nonblocking(true).unwrap();
        let mut monitor = UsbMonitor(File::from(OwnedFd::from(reader)));
        assert_eq!(monitor.latest().unwrap(), Updates::default());
        for packet in [
            [3, 0x10, 0x10, 2, 0],
            [3, 0x10, 0x10, 4, 0],
            [3, 0x10, 0x10, 8, 0],
            [3, 0x10, 0x11, 6, 0],
            [3, 0x10, 0x40, 3, 89],
            [3, 0x10, 0x40, 1, 98],
        ] {
            writer.send(&packet).unwrap();
        }
        let updates = Updates {
            stage: Some(4),
            battery: Some(Battery {
                percent: 98,
                charging: false,
            }),
        };
        assert_eq!(monitor.latest().unwrap(), updates);
        assert_eq!(monitor.latest().unwrap(), Updates::default());
    }

    #[test]
    fn limited_receiver_plan_sends_only_supported_reports_with_main_sensor_flags() {
        let main = PreparedProfile::new(&Profile::main()).unwrap();
        let mut profile = Profile::main();
        profile.stages[0].dpi = Some(850);
        profile.advanced.angle_snapping = Some(true);
        profile.advanced.ripple_control = Some(false);
        profile.advanced.debounce_ms = Some(18);
        profile.polling_hz = Some(500);
        profile.forward_action = Some(3);

        let prepared = PreparedProfile::new(&profile).unwrap();
        let reports = prepared.limited_receiver_reports();
        let mut transferred = Vec::new();
        send_reports(&reports, |report| {
            let bytes = report.bytes();
            transferred.push((bytes[0], bytes.len()));
            Ok(())
        })
        .unwrap();
        assert_eq!(transferred, LIMITED_RECEIVER_FEATURE_LENGTHS);

        let dpi = reports[0].bytes();
        assert_eq!(&dpi[3..5], &main.reports()[0].bytes()[3..5]);
        assert_eq!(dpi[8], prepared.reports()[0].bytes()[8]);
        let checksum: u16 = dpi[3..50].iter().map(|&byte| u16::from(byte)).sum();
        assert_eq!(&dpi[50..], &checksum.to_be_bytes());
        assert_eq!(reports[1..], prepared.reports()[2..]);
    }

    #[test]
    fn parses_feature_sizes_with_push_pop_and_checks_truncation() {
        let descriptor = [
            0x85, 6, 0x75, 4, 0x95, 4, 0xb1, 0, 0xa4, 0x85, 4, 0x75, 8, 0x95, 51, 0xb1, 0, 0xb4,
            0x95, 12, 0xb1, 0,
        ];
        assert_eq!(
            feature_lengths(&descriptor).unwrap(),
            BTreeMap::from([(4, 52), (6, 9)])
        );
        assert!(feature_lengths(&descriptor[..21]).is_err());
        assert!(feature_lengths(&[0x85, 0]).is_err());
    }

    #[test]
    fn stops_at_the_first_report_that_is_never_confirmed() {
        let profile = PreparedProfile::new(&Profile::main()).unwrap();
        let mut seen = Vec::new();
        let error = send_reports(profile.reports(), |report| {
            seen.push(report.bytes()[0]);
            if report.bytes()[0] == 5 {
                return Err(ReportFailure::Receipt(no_receipt(true)));
            }
            Ok(())
        })
        .unwrap_err();
        assert_eq!(seen, [4, 5, 5, 5, 5, 5]);
        assert_eq!(error.accepted, 1);
        assert_eq!(error.failed_report, Some("Power"));
        assert!(error.sent_without_confirmation);
        assert_eq!(
            error.to_string(),
            "Could not save Power. The mouse did not confirm it. The settings before it were saved."
        );
        let denied = io::Error::from_raw_os_error(libc::EACCES);
        assert_eq!(
            ApplyError::before_write(denied).to_string(),
            "Could not save. Permission denied (os error 13)."
        );

        // One lost receipt does not stop the rest of the profile.
        seen.clear();
        send_reports(profile.reports(), |report| {
            seen.push(report.bytes()[0]);
            if seen == [4, 5] {
                return Err(ReportFailure::Receipt(io::Error::other("lost")));
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(seen, [4, 5, 5, 6, 8]);
    }

    #[test]
    fn says_to_wake_a_mouse_that_sends_nothing_during_every_attempt() {
        let reports = PreparedProfile::new(&Profile::main()).unwrap();
        let fail = |heard_in: Option<usize>| {
            let mut attempt = 0;
            send_reports(&reports.reports()[..1], |_| {
                attempt += 1;
                Err(ReportFailure::Receipt(no_receipt(
                    heard_in == Some(attempt),
                )))
            })
            .unwrap_err()
        };
        let error = fail(None);
        assert!(error.silent);
        assert!(error.to_string().contains("Move it to wake it"));

        // A battery message in one attempt shows that the mouse is there.
        let error = fail(Some(2));
        assert!(!error.silent);
        assert!(error.to_string().contains("did not confirm it"));
    }

    #[test]
    fn repeats_a_report_only_while_it_is_not_confirmed() {
        let run = |results: &mut Vec<Result<(), ReportFailure>>| {
            let before = results.len();
            let result = repeat_unconfirmed(|| results.remove(0));
            (result, before - results.len())
        };
        let lost = || Err(ReportFailure::Receipt(io::Error::other("rejected")));
        let gone = || Err(ReportFailure::Transfer(io::Error::other("disconnected")));

        assert!(matches!(
            run(&mut vec![lost(), Ok(()), lost()]),
            (Ok(()), 2)
        ));
        assert!(matches!(
            run(&mut vec![lost(), gone(), Ok(())]),
            (Err(ReportFailure::Transfer(_)), 2)
        ));
        assert!(matches!(
            run(&mut (0..9).map(|_| lost()).collect()),
            (Err(ReportFailure::Receipt(_)), WRITE_ATTEMPTS)
        ));
    }

    #[test]
    fn waits_for_a_fresh_matching_receipt_and_checks_status() {
        use std::os::fd::OwnedFd;
        use std::os::unix::net::UnixDatagram;

        let (reader, writer) = UnixDatagram::pair().unwrap();
        reader.set_nonblocking(true).unwrap();
        let mut input = File::from(OwnedFd::from(reader));
        writer.send(&[3, 0x10, 0x50, 0, 5]).unwrap();
        discard_queued_input(&mut input).unwrap();
        for packet in [[3, 0x10, 0x10, 4, 0], [3, 0x10, 0x50, 0, 4]] {
            writer.send(&packet).unwrap();
        }
        let timeout = Duration::from_millis(50);
        assert_eq!(
            wait_for_receipt(&mut input, 5, timeout).unwrap_err().kind(),
            io::ErrorKind::TimedOut,
        );
        assert_eq!(
            wait_for_receipt(&mut input, 5, timeout).unwrap_err().kind(),
            SILENT,
        );
        writer.send(&[3, 0x10, 0x50, 2, 5]).unwrap();
        assert!(
            wait_for_receipt(&mut input, 5, timeout)
                .unwrap_err()
                .to_string()
                .contains("rejected")
        );
        writer.send(&[3, 0x10, 0x50, 0, 5]).unwrap();
        wait_for_receipt(&mut input, 5, timeout).unwrap();
    }
}
