//! Discovery, settings writes and notifications over Bluetooth, through BlueZ.
//!
//! The mouse takes the same reports as over USB, on a vendor GATT characteristic.
//! It also has a firmware update service (`f000ffc0-…`); nothing here may use it.
use super::{ApplyError, ReportFailure, no_receipt, send_reports};
use crate::protocol::{Report, Updates, decode_wired_dpi_stage, decode_write_receipt};
use std::collections::HashMap;
use std::io;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, MessageIterator, connection};
use zbus::message::Type;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, Message};

const BLUEZ: &str = "org.bluez";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";
const SERVICE: &str = "org.bluez.GattService1";
const CHARACTERISTIC: &str = "org.bluez.GattCharacteristic1";

const SETTINGS_SERVICE: &str = "0000fee0-0000-1000-8000-00805f9b34fb";
const SETTINGS_WRITE: &str = "0000fee3-0000-1000-8000-00805f9b34fb";
const SETTINGS_NOTIFY: &str = "0000fee4-0000-1000-8000-00805f9b34fb";

const CALL_TIMEOUT: Duration = Duration::from_secs(5);

type Properties = HashMap<String, OwnedValue>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub connected: bool,
    pub battery_percent: Option<u8>,
    target: Option<Target>,
}

/// The mouse and its two settings characteristics.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    device: OwnedObjectPath,
    write: OwnedObjectPath,
    notify: OwnedObjectPath,
}

impl BluetoothDevice {
    pub fn supports_configuration(&self) -> bool {
        self.target.is_some()
    }

    /// Tells paired mice apart. Contains the Bluetooth address, so do not show it.
    pub fn id(&self) -> Option<&str> {
        self.target.as_ref().map(|target| target.device.as_str())
    }
}

/// Read only BlueZ's existing inventory. Never scan or connect.
pub fn discover_bluetooth() -> Result<Vec<BluetoothDevice>, String> {
    // D-Bus error text and object paths may contain Bluetooth addresses.
    connect()
        .and_then(|connection| inventory(&connection))
        .map(|objects| find_devices(&objects))
        .map_err(|_| "Bluetooth devices are unavailable: BlueZ did not answer.".into())
}

fn connect() -> zbus::Result<Connection> {
    connection::Builder::system()?
        .method_timeout(CALL_TIMEOUT)
        .build()
}

fn inventory(connection: &Connection) -> zbus::Result<Objects> {
    connection
        .call_method(
            Some(BLUEZ),
            "/",
            Some("org.freedesktop.DBus.ObjectManager"),
            "GetManagedObjects",
            &(),
        )?
        .body()
        .deserialize()
}

fn find_devices(objects: &Objects) -> Vec<BluetoothDevice> {
    let mut paths: Vec<_> = objects.keys().collect();
    paths.sort_unstable_by_key(|path| path.as_str());
    paths
        .into_iter()
        .filter_map(|path| {
            let interfaces = &objects[path];
            let device = interfaces.get(DEVICE)?;
            if !flag(device, "Paired") {
                return None;
            }
            let named = matches_name(text(device, "Name"));
            let modalias = text(device, "Modalias").to_ascii_lowercase();
            if !named && !matches_modalias(&modalias, &USB_IDS) {
                return None;
            }
            let connected = flag(device, "Connected");
            let battery_percent = interfaces
                .get(BATTERY)
                .and_then(|battery| u8::try_from(battery.get("Percentage")?).ok())
                .filter(|&value| connected && value <= 100);
            // The mouse reports another vendor's ID over Bluetooth, so the ID alone
            // is not enough to allow writes.
            let target = (connected && named && matches_modalias(&modalias, &[BLUETOOTH_ID]))
                .then(|| find_target(objects, path))
                .flatten();
            Some(BluetoothDevice {
                connected,
                battery_percent,
                target,
            })
        })
        .collect()
}

fn find_target(objects: &Objects, device: &OwnedObjectPath) -> Option<Target> {
    let service = only(objects.iter().filter(|(_, interfaces)| {
        interfaces.get(SERVICE).is_some_and(|service| {
            text(service, "UUID") == SETTINGS_SERVICE
                && object(service, "Device") == device.as_str()
        })
    }))?;
    let find = |uuid: &str, needed: &str| {
        only(objects.iter().filter(|(_, interfaces)| {
            interfaces.get(CHARACTERISTIC).is_some_and(|entry| {
                text(entry, "UUID") == uuid
                    && object(entry, "Service") == service.as_str()
                    && has_flag(entry, needed)
            })
        }))
    };
    Some(Target {
        device: device.clone(),
        write: find(SETTINGS_WRITE, "write")?,
        notify: find(SETTINGS_NOTIFY, "notify")?,
    })
}

/// The path of the only match. Several matches are ambiguous, so none is used.
fn only<'a, T>(
    mut found: impl Iterator<Item = (&'a OwnedObjectPath, T)>,
) -> Option<OwnedObjectPath> {
    let (path, _) = found.next()?;
    found.next().is_none().then(|| path.clone())
}

fn flag(properties: &Properties, key: &str) -> bool {
    properties
        .get(key)
        .is_some_and(|value| matches!(**value, Value::Bool(true)))
}

fn text<'a>(properties: &'a Properties, key: &str) -> &'a str {
    properties
        .get(key)
        .and_then(|value| <&str>::try_from(value).ok())
        .unwrap_or("")
}

fn object<'a>(properties: &'a Properties, key: &str) -> &'a str {
    match properties.get(key).map(|value| &**value) {
        Some(Value::ObjectPath(path)) => path.as_str(),
        _ => "",
    }
}

fn has_flag(characteristic: &Properties, needed: &str) -> bool {
    match characteristic.get("Flags").map(|value| &**value) {
        Some(Value::Array(flags)) => flags
            .iter()
            .any(|flag| matches!(flag, Value::Str(flag) if flag.as_str() == needed)),
        _ => false,
    }
}

const USB_IDS: [&str; 2] = ["v1d57p3005d", "v1d57p3006d"];
const BLUETOOTH_ID: &str = "v045ep0040d";

fn matches_modalias(value: &str, ids: &[&str]) -> bool {
    let Some((bus, id)) = value.split_once(':') else {
        return false;
    };
    matches!(bus, "usb" | "bluetooth")
        && ids.iter().any(|prefix| {
            id.strip_prefix(prefix).is_some_and(|version| {
                version.len() == 4 && version.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
        })
}

fn matches_name(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let words: Vec<_> = value
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.contains(&"tantot4") || words.windows(2).any(|pair| pair == ["tanto", "t4"])
}

#[derive(Debug, PartialEq, Eq)]
enum Event {
    /// A message from the mouse, in the layout it has over USB.
    Message(Vec<u8>),
    Disconnected,
}

/// Listens for messages from the mouse until dropped.
pub(super) struct Session {
    connection: Connection,
    target: Target,
    events: Receiver<Event>,
}

impl Session {
    pub(super) fn open(device: &BluetoothDevice) -> io::Result<Self> {
        let target = device.target.clone().ok_or_else(|| {
            io::Error::other("The Bluetooth settings service was not found on this mouse.")
        })?;
        let connection = connect().map_err(unavailable)?;
        // Object paths are reused after a reconnect, so check what is there now.
        let current = find_devices(&inventory(&connection).map_err(unavailable)?);
        if !current
            .iter()
            .any(|found| found.target.as_ref() == Some(&target))
        {
            return Err(io::Error::other(
                "The selected mouse changed or disconnected. Refresh and select it again.",
            ));
        }
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface("org.freedesktop.DBus.Properties")
            .and_then(|rule| rule.member("PropertiesChanged"))
            .and_then(|rule| rule.sender(BLUEZ))
            .and_then(|rule| rule.path_namespace(target.device.clone()))
            .map_err(unavailable)?
            .build();
        // Subscribe before enabling notifications, so that none is missed.
        let messages =
            MessageIterator::for_match_rule(rule, &connection, Some(64)).map_err(unavailable)?;
        let (sender, events) = channel();
        let paths = target.clone();
        std::thread::Builder::new()
            .name("tanto-bluetooth".into())
            .spawn(move || {
                for message in messages.map_while(Result::ok) {
                    let Some(event) = read_event(&message, &paths) else {
                        continue;
                    };
                    if sender.send(event).is_err() {
                        break;
                    }
                }
            })?;
        let session = Self {
            connection,
            target,
            events,
        };
        session
            .call(&session.target.notify, "StartNotify", &())
            .map_err(unavailable)?;
        Ok(session)
    }

    fn call(
        &self,
        path: &OwnedObjectPath,
        method: &str,
        body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
    ) -> zbus::Result<()> {
        self.connection
            .call_method(Some(BLUEZ), path, Some(CHARACTERISTIC), method, body)
            .map(drop)
    }

    fn write(&self, report: &Report) -> io::Result<()> {
        // Ask for a response, so that a lost link is reported as an error.
        let options = HashMap::from([("type", Value::from("request"))]);
        self.call(&self.target.write, "WriteValue", &(report.bytes(), options))
            .map_err(|_| io::Error::other("The Bluetooth transfer failed."))
    }

    fn discard_queued(&self) -> io::Result<()> {
        while self.try_next()?.is_some() {}
        Ok(())
    }

    fn try_next(&self) -> io::Result<Option<Vec<u8>>> {
        match self.events.try_recv() {
            Ok(Event::Message(message)) => Ok(Some(message)),
            Err(TryRecvError::Empty) => Ok(None),
            Ok(Event::Disconnected) | Err(TryRecvError::Disconnected) => Err(disconnected()),
        }
    }

    /// Wait for the next message, or return `None` at the deadline.
    fn next_before(&self, deadline: Instant) -> io::Result<Option<Vec<u8>>> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match self.events.recv_timeout(remaining) {
            Ok(Event::Message(message)) => Ok(Some(message)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Ok(Event::Disconnected) | Err(RecvTimeoutError::Disconnected) => Err(disconnected()),
        }
    }

    fn wait_for_receipt(&self, report_id: u8, timeout: Duration) -> io::Result<()> {
        let deadline = Instant::now() + timeout;
        let mut heard = false;
        while let Some(message) = self.next_before(deadline)? {
            heard = true;
            match decode_write_receipt(&message) {
                Some((id, 0)) if id == report_id => return Ok(()),
                Some((id, status)) if id == report_id => {
                    return Err(io::Error::other(format!(
                        "Device rejected the report (status {status:#04x})."
                    )));
                }
                _ => {}
            }
        }
        Err(no_receipt(heard))
    }

    /// What the mouse reported since the previous call, without blocking.
    pub(super) fn latest(&self) -> io::Result<Updates> {
        let mut latest = Updates::default();
        while let Some(message) = self.try_next()? {
            latest.read(&message);
        }
        Ok(latest)
    }

    pub(super) fn watch_dpi(
        &self,
        duration: Duration,
        mut stage_changed: impl FnMut(u8),
    ) -> io::Result<()> {
        let deadline = Instant::now() + duration;
        while let Some(message) = self.next_before(deadline)? {
            if let Some(stage) = decode_wired_dpi_stage(&message) {
                stage_changed(stage);
            }
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Ends the listening thread. BlueZ then drops this client's subscription.
        let _ = self.connection.clone().close();
    }
}

/// Call `changed` when any Bluetooth device connects, disconnects or is paired,
/// until it returns false.
pub(super) fn watch_connections(mut changed: impl FnMut() -> bool) -> zbus::Result<()> {
    let connection = connection::Builder::system()?.build()?;
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(BLUEZ)?
        .interface("org.freedesktop.DBus.Properties")?
        .member("PropertiesChanged")?
        .arg(0, DEVICE)?
        .build();
    for message in MessageIterator::for_match_rule(rule, &connection, Some(64))? {
        if changes_connection(&message?) && !changed() {
            break;
        }
    }
    Ok(())
}

/// The settings service can be used only once BlueZ has resolved the services.
fn changes_connection(message: &Message) -> bool {
    let body = message.body();
    let Ok((interface, changed, _)) =
        body.deserialize::<(&str, HashMap<&str, Value<'_>>, Vec<&str>)>()
    else {
        return false;
    };
    interface == DEVICE
        && ["Connected", "ServicesResolved", "Paired"]
            .iter()
            .any(|key| changed.contains_key(key))
}

fn read_event(message: &Message, target: &Target) -> Option<Event> {
    let header = message.header();
    let path = header.path()?.as_str();
    let body = message.body();
    let (interface, changed, _): (&str, HashMap<&str, Value<'_>>, Vec<&str>) =
        body.deserialize().ok()?;
    if path == target.device.as_str() && interface == DEVICE {
        return matches!(changed.get("Connected"), Some(Value::Bool(false)))
            .then_some(Event::Disconnected);
    }
    if path != target.notify.as_str() || interface != CHARACTERISTIC {
        return None;
    }
    let Some(Value::Array(value)) = changed.get("Value") else {
        return None;
    };
    // Over Bluetooth the mouse leaves out the USB input report ID.
    let mut bytes = vec![0x03];
    for byte in value.iter() {
        bytes.push(u8::try_from(byte).ok()?);
    }
    Some(Event::Message(bytes))
}

fn unavailable(_: zbus::Error) -> io::Error {
    // The original text may contain a Bluetooth address.
    io::Error::other("The Bluetooth connection to the mouse is not available.")
}

fn disconnected() -> io::Error {
    io::Error::other("The mouse disconnected from Bluetooth. It may be asleep: move it to wake it.")
}

pub(super) fn apply_reports(
    device: &BluetoothDevice,
    reports: &[Report],
) -> Result<(), ApplyError> {
    let session = Session::open(device).map_err(ApplyError::before_write)?;
    send_reports(reports, |report| {
        session.discard_queued().map_err(ReportFailure::Transfer)?;
        session.write(report).map_err(ReportFailure::Transfer)?;
        session
            .wait_for_receipt(report.bytes()[0], super::RECEIPT_TIMEOUT)
            .map_err(ReportFailure::Receipt)?;
        std::thread::sleep(super::REPORT_INTERVAL);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::ObjectPath;

    const MOUSE: &str = "/org/bluez/hci0/dev_1";

    fn add(objects: &mut Objects, path: &str, interface: &str, values: Vec<(&str, Value<'_>)>) {
        let properties = values
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.try_to_owned().unwrap()))
            .collect();
        objects
            .entry(ObjectPath::try_from(path).unwrap().into())
            .or_default()
            .insert(interface.to_owned(), properties);
    }

    fn mouse(name: &str, modalias: &str, connected: bool) -> Objects {
        let mut objects = Objects::new();
        add(
            &mut objects,
            MOUSE,
            DEVICE,
            vec![
                ("Paired", true.into()),
                ("Connected", connected.into()),
                ("Name", name.into()),
                ("Modalias", modalias.into()),
            ],
        );
        add(
            &mut objects,
            MOUSE,
            BATTERY,
            vec![("Percentage", 90u8.into())],
        );
        add_service(&mut objects, "service0012", SETTINGS_SERVICE);
        add_characteristic(
            &mut objects,
            "service0012/char0016",
            "service0012",
            SETTINGS_WRITE,
            "write",
        );
        add_characteristic(
            &mut objects,
            "service0012/char001a",
            "service0012",
            SETTINGS_NOTIFY,
            "notify",
        );
        objects
    }

    fn child(path: &str) -> String {
        format!("{MOUSE}/{path}")
    }

    fn add_service(objects: &mut Objects, path: &str, uuid: &str) {
        let device = ObjectPath::try_from(MOUSE).unwrap();
        let values = vec![("UUID", uuid.into()), ("Device", device.into())];
        add(objects, &child(path), SERVICE, values);
    }

    fn add_characteristic(
        objects: &mut Objects,
        path: &str,
        service: &str,
        uuid: &str,
        flag: &str,
    ) {
        let service = child(service);
        let service = ObjectPath::try_from(service.as_str()).unwrap();
        let values = vec![
            ("UUID", uuid.into()),
            ("Service", service.into()),
            ("Flags", vec![flag].into()),
        ];
        add(objects, &child(path), CHARACTERISTIC, values);
    }

    const MODALIAS: &str = "usb:v045Ep0040d0300";

    #[test]
    fn connected_mouse_with_the_settings_service_is_writable() {
        let devices = find_devices(&mouse("Tanto T4 BT1", MODALIAS, true));
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].battery_percent, Some(90));
        let target = devices[0].target.as_ref().unwrap();
        assert!(target.write.as_str().ends_with("char0016"));
        assert!(target.notify.as_str().ends_with("char001a"));
    }

    #[test]
    fn disconnected_mouse_is_listed_without_battery_or_writes() {
        let devices = find_devices(&mouse("Tanto T4 BT1", MODALIAS, false));
        assert_eq!(devices.len(), 1);
        assert!(!devices[0].connected);
        assert_eq!(devices[0].battery_percent, None);
        assert!(!devices[0].supports_configuration());
    }

    #[test]
    fn another_device_is_never_writable() {
        // The Bluetooth ID is not unique to this mouse.
        assert!(find_devices(&mouse("Other mouse", MODALIAS, true)).is_empty());
        let devices = find_devices(&mouse("Tanto T4 BT1", "usb:v1234p0040d0300", true));
        assert!(!devices[0].supports_configuration());
    }

    #[test]
    fn missing_or_ambiguous_characteristics_are_not_writable() {
        let mut objects = mouse("Tanto T4 BT1", MODALIAS, true);
        add_characteristic(
            &mut objects,
            "service0012/char0099",
            "service0012",
            SETTINGS_WRITE,
            "write",
        );
        assert!(!find_devices(&objects)[0].supports_configuration());

        let mut objects = mouse("Tanto T4 BT1", MODALIAS, true);
        add_characteristic(
            &mut objects,
            "service0012/char0016",
            "service0059",
            SETTINGS_WRITE,
            "write",
        );
        assert!(!find_devices(&objects)[0].supports_configuration());

        let mut objects = mouse("Tanto T4 BT1", MODALIAS, true);
        add_characteristic(
            &mut objects,
            "service0012/char0016",
            "service0012",
            SETTINGS_WRITE,
            "read",
        );
        assert!(!find_devices(&objects)[0].supports_configuration());
    }

    #[test]
    fn reads_messages_and_disconnects_for_this_mouse_only() {
        let objects = mouse("Tanto T4 BT1", MODALIAS, true);
        let target = find_devices(&objects).remove(0).target.unwrap();
        let signal = |path: &str, interface: &str, key: &str, value: Value<'_>| {
            let changed = HashMap::from([(key, value)]);
            let message =
                Message::signal(path, "org.freedesktop.DBus.Properties", "PropertiesChanged")
                    .unwrap()
                    .build(&(interface, changed, Vec::<&str>::new()))
                    .unwrap();
            read_event(&message, &target)
        };
        let receipt = || Value::from(vec![0x10u8, 0x50, 0x00, 0x04]);
        let notify = target.notify.as_str();

        let event = signal(notify, CHARACTERISTIC, "Value", receipt());
        let Some(Event::Message(bytes)) = event else {
            panic!("expected a message");
        };
        assert_eq!(decode_write_receipt(&bytes), Some((4, 0)));

        assert_eq!(
            signal(target.write.as_str(), CHARACTERISTIC, "Value", receipt()),
            None
        );
        assert_eq!(signal(MOUSE, DEVICE, "Connected", true.into()), None);
        assert_eq!(
            signal(MOUSE, DEVICE, "Connected", false.into()),
            Some(Event::Disconnected)
        );
    }

    #[test]
    fn only_connection_changes_call_for_a_new_search() {
        let signal = |interface: &str, key: &str, value: Value<'_>| {
            let changed = HashMap::from([(key, value)]);
            Message::signal(
                MOUSE,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
            )
            .unwrap()
            .build(&(interface, changed, Vec::<&str>::new()))
            .unwrap()
        };
        for key in ["Connected", "ServicesResolved", "Paired"] {
            assert!(changes_connection(&signal(DEVICE, key, true.into())));
        }
        assert!(!changes_connection(&signal(
            DEVICE,
            "RSSI",
            (-60i16).into()
        )));
        assert!(!changes_connection(&signal(
            BATTERY,
            "Percentage",
            90u8.into()
        )));
    }
}
